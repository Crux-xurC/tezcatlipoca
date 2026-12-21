defmodule TzpBus.Ws do
  @moduledoc """
  The bus on a WebSocket too, for what cannot open its Unix socket (a page in a browser, a program of another kind):
  127.0.0.1 only, on the port of your settings ("ws_port" in $XDG_CONFIG_HOME/tezcatlipoca/config.json; 0 or none: no
  WebSocket), and only with the token the bus writes beside its socket (ws.token, yours alone): ws://127.0.0.1:PORT/?token=...
  The messages are the socket's, a JSON text a frame: {"id", "verb", "args"} -> {"id", "ok", "result" | "error"}; topics
  heard after subscribe come as {"topic", "data"}.
  """

  @doc "-> {:ok, port} | {:off, why}"
  def start(port, _) when port in [nil, 0], do: {:off, "no ws_port"}
  def start(port, token) when is_integer(port) and port > 0 and port < 65536, do: start_at(port, token)
  def start(port, _), do: {:off, "ws_port: a port, not #{inspect(port)}"}

  @doc "on that port (0: any free one); the token, or what makes it"
  def start_at(port, token) do
    cond do
      not Code.ensure_loaded?(:cowboy) -> {:off, "cowboy is not on ERL_LIBS"}
      true ->
        {:ok, _} = Application.ensure_all_started(:cowboy)
        token = if is_function(token), do: token.(), else: token
        dispatch = :cowboy_router.compile([{:_, [{"/", TzpBus.Ws.Handler, %{token: token}}]}])

        case :cowboy.start_clear(:tzp_ws, %{socket_opts: [ip: {127, 0, 0, 1}, port: port]}, %{env: %{dispatch: dispatch}}) do
          {:ok, _} -> {:ok, :ranch.get_port(:tzp_ws)}
          {:error, why} -> {:off, "port #{port}: #{inspect(why)}"}
        end
    end
  end

  @doc "a new token, written beside the socket for its owner alone"
  def token(dir) do
    t = Base.url_encode64(:crypto.strong_rand_bytes(24), padding: false)
    path = Path.join(dir, "ws.token")
    File.write!(path, t)
    File.chmod!(path, 0o600)
    t
  end
end

defmodule TzpBus.Ws.Handler do
  @moduledoc "one WebSocket: a client of the bus as one on the socket is (TzpBus.Client.heard)"

  def init(req, %{token: t}) do
    given = :cowboy_req.parse_qs(req) |> List.keyfind("token", 0)

    case given do
      {"token", g} when byte_size(g) == byte_size(t) ->
        if :crypto.hash_equals(g, t), do: {:cowboy_websocket, req, %{}, %{idle_timeout: :infinity, max_frame_size: 8 * 1024 * 1024}}, else: refuse(req)

      _ -> refuse(req)
    end
  end

  defp refuse(req), do: {:ok, :cowboy_req.reply(403, %{"content-type" => "text/plain"}, "no token, or not the bus's\n", req), nil}

  def websocket_init(_) do
    me = self()
    {[], %{writer: spawn_link(fn -> relay(me) end)}}
  end

  # what the bus says to this client, as frames of this process
  defp relay(to) do
    receive do
      {:say, msg} ->
        send(to, {:out, JSON.encode!(msg)})
        relay(to)
    end
  end

  def websocket_handle({:text, data}, s) do
    TzpBus.Client.heard(data, s.writer)
    {[], s}
  end

  def websocket_handle(_, s), do: {[], s}
  def websocket_info({:out, json}, s), do: {[{:text, json}], s}
  def websocket_info(_, s), do: {[], s}
end
