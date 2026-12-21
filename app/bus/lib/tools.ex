defmodule TzpBus.Tools do
  @moduledoc """
  Tools: programs of any language the bus runs for its verbs, each declared by a file in your tools directory
  ($XDG_CONFIG_HOME/tezcatlipoca/tools/NAME.json, or TZP_TOOLS):

      {"tool": "cell", "doc": "...", "mode": "resident", "cmd": ["~/bin/cell"],
       "verbs": [{"id": "cell.of", "doc": "...", "params": [{"name": "x", "type": "number", "required": true}, ...]}]}

  The verbs are the bus's then, asked as any other (a line, tzp, a client of the socket or the WebSocket), and said by
  `verbs`. How a tool is spoken to (mode):

    resident  started at its first verb and kept: a request a line on its stdin, {"id", "verb", "params"}, its answer a
              line on its stdout, {"id", "ok", "value" | "error"}; ended when it is not asked for a while
    oneshot   started for each verb: cmd ++ ["--once", VERB, PARAMS as JSON], its answer the JSON on its stdout
    server    a WebSocket it listens on ("url": "ws://127.0.0.1:PORT/PATH"), the same messages as resident

  A param's type says what a word typed becomes (a line gives text): number, integer, boolean, object, array; path, a
  whole path from where it was asked.
  """
  import TzpBus, only: [fail!: 1]
  alias TzpBus.Tools.{Resident, Server}

  @name ~r/\A[A-Za-z][A-Za-z0-9_-]*\z/

  def dir, do: System.get_env("TZP_TOOLS") || Path.join(System.get_env("XDG_CONFIG_HOME") || Path.expand("~/.config"), "tezcatlipoca/tools")

  @doc "the tools declared: %{name => manifest}, and what could not be read"
  def load do
    Enum.reduce(Enum.sort(Path.wildcard(Path.join(dir(), "*.json"))), {%{}, []}, fn f, {ok, bad} ->
      case read(f) do
        {:ok, m} -> {Map.put(ok, m["tool"], Map.put(m, "file", f)), bad}
        {:error, why} -> {ok, [%{file: f, error: why} | bad]}
      end
    end)
  end

  defp read(f) do
    with {:ok, text} <- File.read(f),
         {:ok, %{} = m} <- JSON.decode(text),
         :ok <- valid(m) do
      {:ok, m}
    else
      {:ok, _} -> {:error, "not an object"}
      {:error, %{} = e} -> {:error, "not JSON: #{inspect(e)}"}
      {:error, why} when is_binary(why) -> {:error, why}
      {:error, why} -> {:error, inspect(why)}
    end
  end

  defp valid(m) do
    cond do
      not (is_binary(m["tool"]) and m["tool"] =~ @name) -> {:error, ~s("tool": a name of letters, digits, _ -)}
      m["mode"] not in ~w(resident oneshot server) -> {:error, ~s("mode": resident, oneshot or server)}
      m["mode"] == "server" and not (is_binary(m["url"]) and m["url"] =~ ~r{\Aws://}) -> {:error, ~s("url": ws://...)}
      m["mode"] != "server" and not (is_list(m["cmd"]) and m["cmd"] != [] and Enum.all?(m["cmd"], &is_binary/1)) -> {:error, ~s("cmd": the program and its words)}
      not (is_list(m["verbs"]) and Enum.all?(m["verbs"], &(is_map(&1) and is_binary(&1["id"]) and &1["id"] != ""))) -> {:error, ~s("verbs": [{"id": ...}, ...])}
      true -> :ok
    end
  end

  @doc "verb -> {manifest, its declaration}"
  def verbs do
    {tools, _} = load()
    for {_, m} <- tools, v <- m["verbs"], into: %{}, do: {v["id"], {m, v}}
  end

  def docs, do: Map.new(verbs(), fn {id, {m, v}} -> {id, "#{v["doc"] || ""} (tool #{m["tool"]})"} end)

  @doc "what the tools verb says: each tool, its verbs and whether it runs; the files that could not be read"
  def said do
    {tools, bad} = load()
    each = Map.new(tools, fn {n, m} -> {n, %{mode: m["mode"], file: m["file"], verbs: Enum.map(m["verbs"], & &1["id"]), running: running?(n)}} end)
    %{tools: each, dir: dir(), unread: Enum.reverse(bad)}
  end

  defp running?(name), do: Registry.lookup(TzpBus.ToolNames, name) != []

  @doc "a verb of a tool, if it is one -> {:ok, value} | :none"
  def call(verb, args) do
    case Map.fetch(verbs(), verb) do
      :error -> :none
      {:ok, {m, v}} -> {:ok, ask(m, verb, params(v["params"] || [], Map.delete(args, "cwd"), args["cwd"] || File.cwd!()))}
    end
  end

  defp ask(%{"mode" => "resident"} = m, verb, p), do: Resident.ask(m, verb, p) |> got(m)
  defp ask(%{"mode" => "server"} = m, verb, p), do: Server.ask(m, verb, p) |> got(m)

  defp ask(%{"mode" => "oneshot"} = m, verb, p) do
    [exe | rest] = cmd(m)

    case System.cmd(exe, rest ++ ["--once", verb, JSON.encode!(p)], stderr_to_stdout: false) do
      {out, 0} ->
        case JSON.decode(out) do
          {:ok, v} -> v
          _ -> fail!("#{m["tool"]}: not JSON: #{String.slice(out, 0, 200)}")
        end

      {_, code} -> fail!("#{m["tool"]}: #{verb} failed (#{code}; what it said is in the bus's log)")
    end
  end

  defp got({:ok, v}, _), do: v
  defp got({:error, why}, m), do: fail!("#{m["tool"]}: #{why}")

  @doc "the program to run: ~ is your home, a name without / is looked for on PATH"
  def cmd(m) do
    [exe | rest] = m["cmd"]
    exe = Path.expand(exe)
    found = if String.contains?(m["cmd"] |> hd(), "/"), do: exe, else: System.find_executable(hd(m["cmd"]))
    if found && File.exists?(found), do: [found | rest], else: fail!("#{m["tool"]}: no program #{hd(m["cmd"])}")
  end

  # the words typed made what the declaration says; what it does not name goes as it is
  defp params(decl, args, cwd) do
    for d <- decl, is_map(d), is_binary(d["name"]), reduce: args do
      a ->
        n = d["name"]

        case Map.fetch(a, n) do
          :error -> if d["required"] == true, do: fail!("#{n} is needed"), else: a
          {:ok, v} when is_binary(v) and is_map_key(d, "type") and :erlang.map_get("type", d) == "path" -> Map.put(a, n, Path.expand(v, cwd))
          {:ok, v} -> Map.put(a, n, as(d["type"], v, n))
        end
    end
  end

  defp as("number", v, n) when is_binary(v) do
    case Float.parse(v) do
      {f, ""} -> if f == trunc(f) and not String.contains?(v, "."), do: trunc(f), else: f
      _ -> fail!("#{n}: a number, not #{v}")
    end
  end

  defp as("integer", v, n) when is_binary(v) do
    case Integer.parse(v) do
      {i, ""} -> i
      _ -> fail!("#{n}: a whole number, not #{v}")
    end
  end

  defp as("boolean", v, n) when is_binary(v), do: (v in ~w(true false) || fail!("#{n}: true or false")) && v == "true"
  defp as(t, v, n) when t in ~w(object array) and is_binary(v), do: (case JSON.decode(v), do: ({:ok, j} -> j; _ -> fail!("#{n}: JSON, not #{v}")))
  defp as(_, v, _), do: v
end

defmodule TzpBus.Tools.Resident do
  @moduledoc "a resident tool: one program kept running, requests and answers a line each, matched by id"
  use GenServer, restart: :temporary
  @wait 30_000
  @idle 600_000

  def ask(m, verb, params) do
    with {:ok, pid} <- started(m) do
      try do
        GenServer.call(pid, {:ask, verb, params}, @wait + 1000)
      catch
        :exit, {:timeout, _} -> {:error, "no answer in #{div(@wait, 1000)} s"}
        :exit, _ -> {:error, "it ended"}
      end
    end
  end

  defp started(m, tries \\ 5) do
    name = {:via, Registry, {TzpBus.ToolNames, m["tool"]}}

    case DynamicSupervisor.start_child(TzpBus.ToolProcs, %{id: m["tool"], start: {GenServer, :start_link, [__MODULE__, m, [name: name]]}, restart: :temporary}) do
      {:ok, pid} -> {:ok, pid}
      {:error, {:already_started, pid}} ->
        try do
          if GenServer.call(pid, :cmd) == m["cmd"], do: {:ok, pid}, else: again(pid, m)
        catch
          # ending (its program ended): the next one, when it is gone
          :exit, _ when tries > 0 -> Process.sleep(20) && started(m, tries - 1)
        end

      {:error, {%TzpBus.Error{message: why}, _}} -> {:error, why}
      {:error, why} -> {:error, "not started: #{inspect(why)}"}
    end
  end

  # its declaration changed: the old one ends, the new one starts
  defp again(pid, m) do
    GenServer.stop(pid)
    started(m, 0)
  end

  @impl true
  def init(m) do
    [exe | rest] = TzpBus.Tools.cmd(m)
    port = Port.open({:spawn_executable, exe}, [:binary, :exit_status, :use_stdio, {:line, 16 * 1024 * 1024}, args: rest])
    {:ok, %{m: m, port: port, n: 0, waiting: %{}, part: "", idle: nil} |> idle()}
  end

  @impl true
  def handle_call(:cmd, _, s), do: {:reply, s.m["cmd"], s}

  def handle_call({:ask, verb, params}, from, s) do
    n = s.n + 1
    Port.command(s.port, [JSON.encode_to_iodata!(%{id: n, verb: verb, params: params}), ?\n])
    Process.send_after(self(), {:late, n}, @wait)
    {:noreply, %{s | n: n, waiting: Map.put(s.waiting, n, from)}}
  end

  @impl true
  def handle_info({port, {:data, {:noeol, part}}}, %{port: port} = s), do: {:noreply, %{s | part: s.part <> part}}

  def handle_info({port, {:data, {:eol, line}}}, %{port: port} = s) do
    s = %{s | part: ""}

    case JSON.decode(s.part <> line) do
      {:ok, %{"id" => n} = a} when is_map_key(s.waiting, n) ->
        GenServer.reply(s.waiting[n], if(a["ok"] == true, do: {:ok, a["value"]}, else: {:error, a["error"] || "failed"}))
        {:noreply, %{s | waiting: Map.delete(s.waiting, n)} |> idle()}

      _ -> {:noreply, s}       # a line of its own (said to stdout by mistake): not an answer
    end
  end

  def handle_info({port, {:exit_status, code}}, %{port: port} = s) do
    for {_, from} <- s.waiting, do: GenServer.reply(from, {:error, "it ended (#{code})"})
    {:stop, :normal, s}
  end

  def handle_info({:late, n}, s) do
    case Map.pop(s.waiting, n) do
      {nil, _} -> {:noreply, s}
      {from, rest} -> GenServer.reply(from, {:error, "no answer in #{div(@wait, 1000)} s"}) && {:noreply, %{s | waiting: rest}}
    end
  end

  def handle_info({:idle, t}, %{idle: t, waiting: w} = s) when map_size(w) == 0, do: {:stop, :normal, s}
  def handle_info(_, s), do: {:noreply, s}

  @impl true
  def terminate(_, s) do
    if Port.info(s.port), do: Port.close(s.port)
  end

  defp idle(s) do
    t = make_ref()
    Process.send_after(self(), {:idle, t}, @idle)
    %{s | idle: t}
  end
end

defmodule TzpBus.Tools.Server do
  @moduledoc "a tool that is a WebSocket server: one connection kept (gun), requests and answers matched by id"
  use GenServer, restart: :temporary
  @wait 30_000

  def ask(m, verb, params) do
    unless Code.ensure_loaded?(:gun), do: throw(:no_gun)
    {:ok, _} = Application.ensure_all_started(:gun)
    name = {:via, Registry, {TzpBus.ToolNames, m["tool"]}}

    pid =
      case DynamicSupervisor.start_child(TzpBus.ToolProcs, %{id: m["tool"], start: {GenServer, :start_link, [__MODULE__, m, [name: name]]}, restart: :temporary}) do
        {:ok, pid} -> pid
        {:error, {:already_started, pid}} -> pid
      end

    try do
      GenServer.call(pid, {:ask, verb, params}, @wait + 1000)
    catch
      :exit, {:timeout, _} -> {:error, "no answer in #{div(@wait, 1000)} s"}
      :exit, why -> {:error, "its connection ended: #{inspect(why) |> String.slice(0, 200)}"}
    end
  catch
    :no_gun -> {:error, "no WebSocket client here (gun is not on ERL_LIBS)"}
  end

  @impl true
  def init(m), do: {:ok, %{m: m, gun: nil, stream: nil, n: 0, waiting: %{}}}

  @impl true
  def handle_call({:ask, verb, params}, from, s) do
    case connect(s) do
      {:ok, s} ->
        n = s.n + 1
        :gun.ws_send(s.gun, s.stream, {:text, JSON.encode!(%{id: n, verb: verb, params: params})})
        Process.send_after(self(), {:late, n}, @wait)
        {:noreply, %{s | n: n, waiting: Map.put(s.waiting, n, from)}}

      {:error, why} -> {:reply, {:error, why}, s}
    end
  end

  defp connect(%{gun: g} = s) when g != nil, do: {:ok, s}

  defp connect(s) do
    u = URI.parse(s.m["url"])

    with {:ok, g} <- :gun.open(String.to_charlist(u.host || "127.0.0.1"), u.port || 80, %{protocols: [:http], retry: 0}),
         {:ok, _} <- :gun.await_up(g, 5000) do
      stream = :gun.ws_upgrade(g, (u.path || "/") <> if(u.query, do: "?" <> u.query, else: ""))

      receive do
        {:gun_upgrade, ^g, ^stream, ["websocket"], _} -> {:ok, %{s | gun: g, stream: stream}}
        {:gun_response, ^g, ^stream, _, status, _} -> :gun.close(g) && {:error, "#{s.m["url"]}: refused (#{status})"}
      after
        5000 -> :gun.close(g) && {:error, "#{s.m["url"]}: no WebSocket"}
      end
    else
      {:error, why} -> {:error, "#{s.m["url"]}: #{inspect(why)}"}
    end
  end

  @impl true
  def handle_info({:gun_ws, g, _, {:text, data}}, %{gun: g} = s) do
    case JSON.decode(data) do
      {:ok, %{"id" => n} = a} when is_map_key(s.waiting, n) ->
        GenServer.reply(s.waiting[n], if(a["ok"] == true, do: {:ok, a["value"]}, else: {:error, a["error"] || "failed"}))
        {:noreply, %{s | waiting: Map.delete(s.waiting, n)}}

      _ -> {:noreply, s}
    end
  end

  def handle_info({:gun_down, g, _, _, _}, %{gun: g} = s), do: {:noreply, dropped(s, "the connection ended")}
  def handle_info({:gun_ws, g, _, {:close, _, _}}, %{gun: g} = s), do: {:noreply, dropped(s, "the connection ended")}

  def handle_info({:late, n}, s) do
    case Map.pop(s.waiting, n) do
      {nil, _} -> {:noreply, s}
      {from, rest} -> GenServer.reply(from, {:error, "no answer in #{div(@wait, 1000)} s"}) && {:noreply, %{s | waiting: rest}}
    end
  end

  def handle_info(_, s), do: {:noreply, s}

  defp dropped(s, why) do
    if s.gun, do: :gun.close(s.gun)
    for {_, from} <- s.waiting, do: GenServer.reply(from, {:error, why})
    %{s | gun: nil, stream: nil, waiting: %{}}
  end
end
