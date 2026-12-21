# elixir bus/test/bus_test.exs -- the bus without a window, an Emacs or a Xipe Totec
unless Code.ensure_loaded?(TzpBus), do: Kernel.ParallelCompiler.compile(Path.wildcard(Path.join(__DIR__, "../lib/*.ex")))
ExUnit.start()

defmodule Fake do
  @moduledoc "the other end of the socket: a line out, a line in"
  def connect(path) do
    {:ok, s} = :gen_tcp.connect({:local, path}, 0, [:binary, active: false, packet: :line, buffer: 1_000_000])
    s
  end

  def say(s, m), do: :ok = :gen_tcp.send(s, [if(is_binary(m), do: m, else: JSON.encode!(m)), "\n"])
  def hear(s, t \\ 2000), do: with({:ok, l} <- :gen_tcp.recv(s, 0, t), do: JSON.decode!(l))
  def ask(s, verb, args \\ %{}), do: say(s, %{id: 1, verb: verb, args: args}) && hear(s)

  @doc "a window that answers with the given functions"
  def window(path, verbs) do
    me = self()
    spawn_link(fn ->
      s = connect(path)
      %{"ok" => true} = ask(s, "provide", %{verbs: Map.new(verbs, fn {k, _} -> {k, ""} end), info: %{cwd: "/"}})
      send(me, :ready)
      serve(s, verbs)
    end)
    receive do: (:ready -> :ok)
  end

  defp serve(s, verbs) do
    case hear(s, :infinity) do
      %{"call" => n, "verb" => v, "args" => a} ->
        case verbs[v].(a) do
          {:error, e} -> say(s, %{answer: n, ok: false, error: e})
          :die -> exit(:normal)
          r -> say(s, %{answer: n, ok: true, result: r})
        end
        serve(s, verbs)
      _ -> :ok
    end
  end
end

defmodule BusTest do
  use ExUnit.Case
  alias TzpBus.{Book, Error, Intents, Lines}

  setup_all do
    dir = Path.join(System.tmp_dir!(), "tzpbus-#{System.pid()}")
    path = Path.join(dir, "run/bus.sock")
    listener = TzpBus.listen(path)
    {:ok, _} = TzpBus.start()
    spawn_link(fn -> TzpBus.accept(listener) end)
    on_exit(fn -> File.rm_rf!(dir) end)
    %{path: path, dir: dir}
  end

  defp gone do      # the window of the test before
    if TzpBus.Hub.window(), do: Process.sleep(10) && gone()
  end

  test "answers, errors and topics", %{path: p} do
    gone()
    [a, b] = [Fake.connect(p), Fake.connect(p)]
    assert %{"ok" => false, "error" => "not JSON"} = Fake.say(a, "nope") && Fake.hear(a)
    assert %{"ok" => false} = Fake.say(a, "[1]") && Fake.hear(a)
    assert %{"error" => "no window is running" <> _} = Fake.ask(a, "send", %{to: "x"})
    assert %{"result" => ["t"]} = Fake.ask(a, "subscribe", %{topics: ["t"]})
    assert %{"result" => 1} = Fake.ask(b, "publish", %{topic: "t", data: %{x: "é"}})
    assert %{"topic" => "t", "data" => %{"x" => "é"}} = Fake.hear(a)
    assert %{"result" => 0} = Fake.ask(b, "publish", %{topic: "other"})
    # two requests in one write, and one in two
    :gen_tcp.send(b, ~s({"id":1,"verb":"publish","args":{"topic":"t"}}\n{"id":2,"verb":"pub))
    assert %{"id" => 1} = Fake.hear(b)
    :gen_tcp.send(b, ~s(lish","args":{"topic":"t"}}\n))
    assert %{"id" => 2} = Fake.hear(b)
  end

  test "the socket is private and single", %{path: p} do
    assert Bitwise.band(File.stat!(p).mode, 0o777) == 0o600
    assert_raise Error, ~r/already running/, fn -> TzpBus.listen(p) end
    d = Path.dirname(p) <> "2"
    File.mkdir_p!(d)
    File.chmod!(d, 0o755)
    assert_raise Error, ~r/yours alone/, fn -> TzpBus.listen(d <> "/s") end
  end

  test "a window takes verbs on, one window only, and its end is said", %{path: p} do
    gone()
    Fake.window(p, %{"focus" => fn a -> a["panel"] end, "send" => fn _ -> {:error, "no"} end, "read" => fn _ -> :die end})
    a = Fake.connect(p)
    assert %{"error" => "a window is already running"} = Fake.ask(a, "provide", %{verbs: %{}})
    assert %{"error" => "run is the bus's own"} = Fake.ask(Fake.connect(p), "provide", %{verbs: %{run: ""}})
    assert %{"result" => "shell"} = Fake.ask(a, "line", %{text: "focus shell", cwd: "/"})
    assert %{"error" => "no"} = Fake.ask(a, "send", %{})
    assert %{"error" => "no verb" <> _} = Fake.ask(a, "nope")
    assert %{"error" => "the window closed before it answered"} = Fake.ask(a, "read")
    assert %{"error" => "no window" <> _} = Fake.ask(a, "read")
  end

  test "lines" do
    assert Lines.parse(~s(intent magit.stage-file path="/a b/c=d")) == {"intent", %{"id" => "magit.stage-file", "params" => %{"path" => "/a b/c=d"}}}
    assert Lines.parse("open lib/x.ex:12") == {"open", %{"place" => "lib/x.ex:12"}}
    assert {_, %{"confirm" => true}} = Lines.parse("intent! x.y")
    assert Lines.parse("activity address=record:x/y") == {"activity", %{"address" => "record:x/y"}}
    assert Lines.parse("skin! del shell") == {"skin", %{"words" => ["del", "shell"], "force" => true}}
    assert Lines.parse(~s(xipe do row/add 'args=["a b"]')) == {"xipe", %{"text" => ~s(do row/add 'args=["a b"]')}}
    assert Lines.split(~S(a 'b "c' "d\"e\\f\g" h\ i '' x"y"z)) == ["a", ~s(b "c), ~S(d"e\f\g), "h i", "", "xyz"]
    for bad <- ["a 'b", "a \"b", "a\\"], do: assert_raise(Error, fn -> Lines.split(bad) end)
    assert_raise Error, ~r/what is/, fn -> Lines.parse("focus a b") end
    assert Lines.typed("echo a;;b;e") == "echo a;b\r"
  end

  test "-k: paths kept behind the text copied, in the order kept", %{dir: dir} do
    assert Lines.parse("skin save -k mine") == {"skin", %{"words" => ["save", "mine"], "force" => false, "keep" => true}}
    assert Lines.parse("shot -k /tmp/a.png") == {"shot", %{"path" => "/tmp/a.png", "keep" => true}}
    ring = Path.join(dir, "ring")
    System.put_env("KILLRING_DIR", ring)
    killring = Path.expand("../../tools/killring", __DIR__)
    list = fn -> elem(System.cmd(killring, ["list"]), 0) |> String.split("\n", trim: true) |> Enum.map(&String.trim/1) end
    {_, 0} = System.cmd(killring, ["add", "copied"])
    [a, b, c] = for n <- 1..3, do: Path.join(dir, "f#{n}") |> tap(&File.write!(&1, ""))
    assert TzpBus.Keep.keep(a) == 2
    assert TzpBus.Keep.keep(b) == 3
    assert list.() == ["1  copied", "2  #{a}", "3  #{b}"]
    {_, 0} = System.cmd(killring, ["add", "again"])
    assert TzpBus.Keep.keep(c) == 2
    assert hd(list.()) == "1  again" and Enum.at(list.(), 1) == "2  #{c}"
    assert_raise Error, ~r/no file/, fn -> TzpBus.Keep.keep(Path.join(dir, "none")) end
    assert TzpBus.Keep.path_of(%{"path" => a}) == a
  after
    System.delete_env("KILLRING_DIR")
  end

  defp book(dir, text) do
    File.mkdir_p!(dir)
    f = Path.join(dir, "b#{System.unique_integer([:positive])}.json")
    File.write!(f, text)
    f
  end

  test "a book: order, skip, expand, and the file kept as it was", %{dir: dir} do
    f = book(dir, ~s({"doc": "é", "columns": ["id","input","line","wait","auto","status","note","p"], "zz": {"b": 1, "a": null}, "defaults": {"auto": "T"},
      "rows": [["10","t","b {p} {q}","","","","","X"], ["2","t","a","","F"], ["1","t","a","","","err"]]}))
    d = Book.load(f)
    assert {%{"id" => "2"}, "1"} = Book.next(d)
    d = Book.put(d, "2", %{"status" => "skip"})
    assert {%{"id" => "10"} = row, nil} = Book.next(d)
    assert Book.expand(d, row) == "b X {q}"
    assert Book.wait(d, row) == 3.0
    assert Book.match(%{"err" => ["! "]}, ["ok", "! no"]) == {"err", "! no"}
    Book.save(d, f)
    assert Book.load(f).rows == d.rows
    text = File.read!(f)
    assert ["doc", "columns", "zz", "defaults", "rows"] |> Enum.map(&(:binary.match(text, ~s("#{&1}")) |> elem(0))) |> then(&(&1 == Enum.sort(&1)))
    assert text =~ ~s("zz": {"b": 1, "a": null}) and text =~ "é"
    for bad <- ["{", "[]", ~s({"columns": ["id"]})], do: assert_raise(Error, fn -> Book.load(book(dir, bad)) end)
  end

  test "a book runs on without a window; a terminal's row waits for one; stop", %{path: p, dir: dir} do
    gone()
    head = ~s("columns": ["id","input","line","wait","auto","status","note"])
    f = book(dir, ~s({#{head}, "rows": [["1","t","publish x"],["2","shell","a"],["3","t","publish y"]]}))
    a = Fake.connect(p)
    assert %{"error" => "no window" <> _} = Fake.ask(a, "run", %{book: f})
    assert Enum.map(Book.load(f).rows, & &1["status"]) == ["done", "", ""]
    me = self()
    Fake.window(p, %{"row" => fn _ -> 0 end, "send" => fn m -> send(me, m["text"]) && nil end, "read" => fn _ -> "x\nBAD it\n" end})
    f2 = book(dir, ~s({#{head}, "keys": {"bad": "BAD"}, "rows": [["1","shell","ls;e"],["2","t","publish y","","F"],["3","t","focus q"]]}))
    assert %{"result" => %{"bad" => 1, "skip" => 1, "err" => 1}} = Fake.ask(a, "run", %{book: f2})
    assert_received "ls\r"
    f3 = book(dir, ~s({#{head}, "rows": [["1","shell","sleep","30"],["2","t","publish y"]]}))
    Fake.say(a, %{id: 1, verb: "run", args: %{book: f3}})
    receive do: ("sleep" -> :ok)
    b = Fake.connect(p)
    assert %{"error" => "a book is running" <> _} = Fake.ask(b, "run", %{book: f})
    assert %{"result" => 1} = Fake.ask(b, "stop")
    assert Enum.at(Book.load(f3).rows, 1)["status"] in ["", "stop"]
  end

  @tezcatl (try do
              Intents.home()
            rescue
              _ -> nil
            end)

  if @tezcatl do
    test "tezcatl's template and its intents" do
      d = Book.load(Path.join(Intents.home(), "tasks/run/magit_stage.json"))
      d = Book.add_answer(d, Intents.get("magit.changed-files")["result"]["book"], [%{"section" => "unstaged", "path" => "/r/a b"}])
      assert Book.expand(d, hd(d.rows)) == ~s(intent magit.stage-file path="/r/a b")

      filled =
        for {_, it} <- Intents.load(), it["emacs"]["kind"] == "eval" do
          args = Map.new(it["params"] || [], &{&1["name"], %{"int" => "1", "enum" => hd(&1["values"] || [""])}[&1["type"]] || "x"})
          try do
            refute Intents.form(it, args, "/tmp") =~ "{{"
            1
          rescue
            e in Error -> assert(e.message =~ "only the browser knows") && 0
          end
        end
      assert Enum.sum(filled) > 20
      assert_raise Error, ~r/confirm/, fn -> Intents.run("magit.discard-file", %{}, "/", false) end
      stage = Intents.get("magit.stage-file")
      assert_raise Error, ~r/missing/, fn -> Intents.fill(stage, %{}) end
      assert_raise Error, ~r/no param/, fn -> Intents.fill(stage, %{"pth" => "x"}) end
    end
  end

  test "quoting for Emacs", do: assert(Intents.elisp("a\"\\\n\x01é") == ~S("a\"\\\n\001é"))

  test "Xipe Totec's wire: a ping, an answer in two pieces, a long one" do
    {:ok, l} = :gen_tcp.listen(0, [:binary, active: false, ip: {127, 0, 0, 1}])
    {:ok, port} = :inet.port(l)
    big = String.duplicate("é", 70_000)
    me = self()

    spawn_link(fn ->
      {:ok, s} = :gen_tcp.accept(l)
      {:ok, head} = :gen_tcp.recv(s, 0)
      send(me, {:head, head})
      :gen_tcp.send(s, "HTTP/1.1 101 Switching Protocols\r\n\r\n")
      read = fn -> {:ok, <<_, 1::1, n::7>>} = :gen_tcp.recv(s, 2)
        n = case n do
          126 -> {:ok, <<n::16>>} = :gen_tcp.recv(s, 2); n
          127 -> {:ok, <<n::64>>} = :gen_tcp.recv(s, 8); n
          n -> n
        end
        {:ok, mask} = :gen_tcp.recv(s, 4)
        {:ok, d} = :gen_tcp.recv(s, n)
        :crypto.exor(d, binary_part(:binary.copy(mask, div(n, 4) + 1), 0, n)) end
      frame = fn first, d ->
        n = byte_size(d)
        :gen_tcp.send(s, [first, if(n < 126, do: <<n>>, else: if(n < 65_536, do: <<126, n::16>>, else: <<127, n::64>>)), d]) end
      %{"method" => "initialize", "id" => i} = JSON.decode!(read.())
      frame.(0x89, "hi")
      frame.(0x81, JSON.encode!(%{id: i, result: %{}}))
      send(me, {:pong, read.()})
      %{"method" => "input", "params" => %{"text" => ^big}, "id" => i} = JSON.decode!(read.())
      frame.(0x81, JSON.encode!(%{method: "notify/x"}))
      <<a::binary-size(9), b::binary>> = JSON.encode!(%{id: i, dialogue: %{text: "said " <> big}, result: %{outcomes: [%{ok: true}]}})
      frame.(0x01, a)
      frame.(0x80, b)
    end)

    assert TzpBus.Xipe.line(big, "ws://127.0.0.1:#{port}/") == "said " <> big
    assert_received {:head, head}
    refute String.downcase(head) =~ "origin"
    assert_received {:pong, "hi"}
    assert_raise Error, ~r/this machine/, fn -> TzpBus.Xipe.line("x", "ws://example.com/") end
  end
end
