defmodule TzpBus.Error do
  @moduledoc "said to the asker as it is"
  defexception [:message, kind: nil]
end

defmodule TzpBus do
  @moduledoc """
  The bus: JSON lines over a Unix socket only its owner can open. One request a line, one answer a line.

      {"id": 1, "verb": "send", "args": {...}}  ->  {"id": 1, "ok": true, "result": ...} | {"id": 1, "ok": false, "error": "..."}
      {"verb": "subscribe", "args": {"topics": ["activity"]}}  -> from then on also {"topic": "...", "data": ...}

  It goes on when the window closes. What only a window can do (terminals, pictures, the skin) the window takes on itself:

      {"id": 1, "verb": "provide", "args": {"verbs": {"send": "to, text"}, "info": {"cwd": "..."}}}
      bus -> window  {"call": 7, "verb": "send", "args": {...}}
      window -> bus  {"answer": 7, "ok": true, "result": ...}

  so a window in any language needs no more than this. The bus carries; it reads no meaning into what it carries.
  """
  alias TzpBus.Error

  def fail!(message, kind \\ nil), do: raise(Error, message: message, kind: kind)

  def need(args, key) do
    case args[key] do
      v when v in [nil, ""] -> fail!(~s("#{key}" is needed))
      v -> v
    end
  end

  def socket_path do
    cond do
      p = System.get_env("TZP_SOCKET") -> p
      d = System.get_env("XDG_RUNTIME_DIR") -> Path.join(d, "tezcatlipoca/bus.sock")
      true -> fail!("no XDG_RUNTIME_DIR (and no TZP_SOCKET): no private place for the socket")
    end
  end

  def main do
    path = socket_path()
    listener = listen(path)
    {:ok, _} = start()
    IO.puts("bus #{System.pid()} at #{path}")
    ws(Path.dirname(path))
    accept(listener)
  rescue
    e in Error ->
      IO.puts(:stderr, "! " <> e.message)
      System.halt(1)
  end

  def start do
    Supervisor.start_link([TzpBus.Hub, TzpBus.Keep, TzpBus.Grid, {Task.Supervisor, name: TzpBus.Tasks}, {DynamicSupervisor, name: TzpBus.Clients},
                           {Registry, keys: :unique, name: TzpBus.ToolNames}, {DynamicSupervisor, name: TzpBus.ToolProcs}], strategy: :one_for_one)
  end

  @doc "the WebSocket, if your settings give it a port: its port, or why there is none (said by the verb bus)"
  def ws(dir) do
    said =
      case TzpBus.Ws.start(setting("ws_port"), fn -> TzpBus.Ws.token(dir) end) do
        {:ok, port} -> IO.puts("WebSocket at ws://127.0.0.1:#{port}/ (the token: #{Path.join(dir, "ws.token")})") && %{port: port}
        {:off, why} -> %{off: why}
      end

    :persistent_term.put({__MODULE__, :ws}, said)
  end

  @doc "a key of the settings: yours ($XDG_CONFIG_HOME/tezcatlipoca/config.json) over the ones shipped"
  def setting(key) do
    app = System.get_env("TZP_APP") || Path.expand("../..", __DIR__)
    mine = Path.join(System.get_env("XDG_CONFIG_HOME") || Path.expand("~/.config"), "tezcatlipoca/config.json")
    read = fn f -> with {:ok, t} <- File.read(f), {:ok, %{} = m} <- JSON.decode(t), do: m, else: (_ -> %{}) end
    Map.get(read.(mine), key, Map.get(read.(Path.join(app, "layouts/config.json")), key))
  end

  @doc "the listening socket, its owner's only; a second bus is refused, a dead socket replaced"
  def listen(path) do
    dir = Path.dirname(path)

    unless File.dir?(dir) do
      File.mkdir_p!(dir)
      File.chmod!(dir, 0o700)
    end

    st = File.stat!(dir)
    if st.uid != File.stat!("/proc/self").uid or Bitwise.band(st.mode, 0o077) != 0, do: fail!("#{dir} must be yours alone (chmod 700)")

    case File.lstat(path) do
      {:ok, %{type: :other}} ->
        case :gen_tcp.connect({:local, path}, 0, [:binary, active: false]) do
          {:ok, _} -> fail!("a bus is already running (#{path})")
          {:error, :econnrefused} -> File.rm!(path)
          {:error, why} -> fail!("#{path}: #{why}")
        end

      {:ok, _} -> fail!("#{path} is there and is not a socket")
      _ -> :ok
    end

    case :gen_tcp.listen(0, [:binary, ifaddr: {:local, path}, packet: :raw, active: false, backlog: 64]) do
      {:ok, s} ->
        File.chmod!(path, 0o600)
        s

      {:error, why} -> fail!("#{path}: #{why}")
    end
  end

  def accept(listener) do
    case :gen_tcp.accept(listener) do
      {:ok, sock} ->
        {:ok, pid} = DynamicSupervisor.start_child(TzpBus.Clients, {TzpBus.Client, sock})
        :ok = :gen_tcp.controlling_process(sock, pid)
        send(pid, :go)
        accept(listener)

      # the listening socket closed: the bus is ending
      {:error, :closed} -> :ok
    end
  end
end
