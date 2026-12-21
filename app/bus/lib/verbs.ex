defmodule TzpBus.Verbs do
  @moduledoc "What can be asked of the bus. A verb not here is the window's, if one is running."
  import TzpBus, only: [fail!: 1, need: 2]
  alias TzpBus.{Book, Grid, Hub, Intents, Keep, Lines, Runner, Tools, Xipe}

  @own %{
    "subscribe" => "topics=[...]: hear these topics from now on",
    "publish" => "topic, data: tell the subscribers",
    "activity" => "address, row: an event for the pictures and the subscribers",
    "provide" => "verbs={name: doc}, info: take these verbs on (a window)",
    "verbs" => "what can be asked",
    "bus" => "the bus itself: its pid, its files, the window",
    "quit" => "the bus ends (tzp bus stop)",
    "line" => "text, cwd: a line as it is typed (-k in it: the path its answer names kept in the kill ring, second)",
    "tools" => "the tools declared (their files: $XDG_CONFIG_HOME/tezcatlipoca/tools/*.json), their verbs, which run",
    "group" => "objects, col, row, cols, rows [name, text, canvas, panel]: a rectangle of a grid's cells, an object appended to the file of objects (said on grid/objects)",
    "ungroup" => "objects, id: the object taken out of the file of objects",
    "keep" => "path: kept in the kill ring behind the text copied last (second; the next ones third, fourth ...)",
    "intents" => "tezcatl's declarations, by id",
    "intent" => "id, params, confirm: in the Emacs without a window",
    "table" => "id, params: an intent's answer, or xipe:functions, xipe:rows, xipe:classes, xipe:<method>, tzp:panels, tzp:verbs, in VisiData (the panel table)",
    "book" => "id, out: an intent's answer as a run book (its result.book)",
    "run" => "book=<path>: its rows one by one",
    "stop" => "the running book: stop in every empty status",
    "open" => "place=<path>[:line[:col]]: in the Kakoune of the window",
    "xipe" => "text: a line to Xipe Totec as it is (typed in the panel xipe, if there is one)"
  }

  @doc "a line typed, in a directory"
  def line(text, cwd, me \\ nil) do
    {verb, args} = Lines.parse(text)
    if verb in ["line", "subscribe", "provide"], do: fail!("#{verb} is not for a line")
    {keep, args} = Map.pop(args, "keep")
    got = call(verb, if(cwd, do: Map.put_new(args, "cwd", cwd), else: args), me)
    if keep, do: Keep.keep(Path.expand(Keep.path_of(got), cwd || System.user_home!()))
    got
  end

  def call("line", a, me), do: line(need(a, "text"), a["cwd"], me)

  def call("subscribe", a, me) do
    t = a["topics"]
    unless is_list(t) and Enum.all?(t, &is_binary/1), do: fail!("topics must be a list of names")
    Hub.subscribe(me, t)
  end

  def call("provide", a, me) do
    verbs = a["verbs"]
    unless is_map(verbs), do: fail!("verbs must be an object")
    for v <- Map.keys(verbs), is_map_key(@own, v), do: fail!("#{v} is the bus's own")
    Hub.provide(me, verbs, a["info"] || %{})
  end

  def call("publish", a, _), do: Hub.publish(need(a, "topic"), a["data"])
  def call("activity", a, _), do: Hub.publish("activity", %{address: need(a, "address"), row: a["row"]})
  def call("verbs", _, _), do: Tools.docs() |> Map.merge((Hub.window() || %{verbs: %{}}).verbs) |> Map.merge(@own)
  def call("tools", _, _), do: Tools.said()
  def call("bus", _, _), do: %{pid: String.to_integer(System.pid()), app: Path.expand("../..", __DIR__) |> app(), window: (w = Hub.window()) && w.info, running: Process.whereis(Runner) != nil, ws: :persistent_term.get({TzpBus, :ws}, %{off: "not started"})}

  def call("quit", _, _) do
    spawn(fn ->
      Process.sleep(50)
      File.rm(TzpBus.socket_path())
      System.halt(0)
    end)

    nil
  end

  def call("intents", _, _), do: Intents.load()
  def call("intent", a, _), do: Intents.run(need(a, "id"), a["params"] || %{}, cwd(a), a["confirm"] in [true, "true", "True"])

  def call("book", a, _) do
    it = Intents.get(need(a, "id"))
    spec = get_in(it, ["result", "book"]) || fail!("#{it["id"]} declares no book")
    out = path(a, "out")
    if File.exists?(out), do: fail!("#{out} is there already")
    doc = Book.load(Path.join(Intents.home(), "tasks/run/#{spec["template"]}.json"))
    rows = Intents.run(it["id"], %{}, cwd(a), false)
    Book.save(Book.add_answer(doc, spec, rows), out)
    "#{length(rows)} rows in #{out}"
  end

  def call("group", a, _), do: Grid.group(path(a, "objects"), Map.update(a, "canvas", nil, &(&1 && Path.expand(&1, cwd(a)))))
  def call("ungroup", a, _), do: Grid.ungroup(path(a, "objects"), need(a, "id"))

  def call("keep", a, _) do
    p = path(a, "path")
    %{path: p, at: Keep.keep(p)}
  end
  def call("run", a, _), do: Runner.run(path(a, "book"), cwd(a))
  def call("stop", _, _), do: Runner.stop()

  def call("table", a, _) do
    cmd = ["tzp", "table", need(a, "id")] ++ Enum.map(a["params"] || %{}, fn {k, v} -> "#{k}=#{v}" end)
    Hub.ask("spawn", %{"panel" => "table", "cmd" => cmd, "cwd" => cwd(a)})
    Hub.ask("focus", %{"panel" => "table"})
  end

  def call("xipe", a, _) do
    text = need(a, "text")

    if Hub.window() && Hub.ask("panels", %{})["xipe"]["pid"],
      do: Hub.ask("send", %{"to" => "xipe", "text" => text}),
      else: Xipe.line(text)
  end

  def call("open", a, _) do
    {file, at} = place(need(a, "place"), cwd(a), [])
    unless File.regular?(file), do: fail!("no file #{file}")
    ed = Enum.find(Hub.ask("panels", %{}), fn {_, p} -> p["editor"] == "kakoune" && p["pid"] end)
    {id, _} = ed || fail!(~s(no running panel with "editor": "kakoune"))
    q = &("'" <> String.replace(&1, "'", "''") <> "'")
    cmd = "evaluate-commands -client tzp " <> q.("edit -existing -- #{q.(file)} #{Enum.join(at, " ")}")

    case System.cmd("/bin/sh", ["-c", ~S(printf %s "$1" | kak -p "$2"), "sh", cmd, Hub.window().info["session"]], stderr_to_stdout: true) do
      {_, 0} -> Hub.ask("focus", %{"panel" => id}) || %{path: file, at: at}
      {said, code} -> fail!("kak: " <> if(String.trim(said) == "", do: "exited #{code}", else: String.trim(said)))
    end
  end

  # the window's: what it is given as a path is whole, for it has another directory
  def call(verb, a, me) do
    case Tools.call(verb, a) do
      {:ok, value} -> value
      :none -> window(verb, a, me)
    end
  end

  defp window(verb, a, _) do
    if not String.match?(verb, ~r/\A[a-z]+\z/) or ((w = Hub.window()) && not is_map_key(w.verbs, verb)), do: fail!(~s|no verb "#{verb}" (tzp verbs)|)

    a = if verb == "shot", do: Map.put(a, "path", path(a, "path")), else: a
    a = if verb == "show" and File.exists?(path(a, "scene")), do: Map.put(a, "scene", path(a, "scene")), else: a
    Hub.ask(verb, if(verb == "spawn", do: a, else: Map.delete(a, "cwd")))
  end

  # "a.ex:12:3": the numbers at the end, unless a file of that very name is there
  defp place(text, cwd, at) do
    whole = Path.expand(text, cwd)

    case length(at) < 2 and not File.exists?(whole) and Regex.run(~r/\A(.+):(\d+)\z/s, text) do
      [_, rest, n] -> place(rest, cwd, [n | at])
      _ -> {whole, at}
    end
  end

  defp cwd(a), do: a["cwd"] || (Hub.window() || %{info: %{}}).info["cwd"] || System.user_home!()
  defp path(a, key), do: Path.expand(need(a, key), cwd(a))
  # where the files are: TZP_APP, said by whoever started it (a compiled module remembers where it was built)
  defp app(here), do: System.get_env("TZP_APP") || here
end
