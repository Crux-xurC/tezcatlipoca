defmodule TzpBus.Client do
  @moduledoc "One connection. What it is sent waits in a writer of its own, so a slow reader holds nobody."
  use GenServer, restart: :temporary
  alias TzpBus.{Error, Hub, Verbs}

  @limit 8 * 1024 * 1024
  @waiting 10_000
  # done at once, in the order they come; the others may take long and run beside
  @inline ~w(subscribe publish activity provide)

  def start_link(sock), do: GenServer.start_link(__MODULE__, sock)

  @impl true
  def init(sock) do
    {:ok, %{sock: sock, buf: "", writer: spawn_link(fn -> write(sock) end)}}
  end

  @doc "a message (a map) to the other end"
  def say(writer, msg) do
    case Process.info(writer, :message_queue_len) do
      {_, n} when n > @waiting -> Process.exit(writer, :slow)
      _ -> send(writer, {:say, msg})
    end
  end

  defp write(sock) do
    receive do
      {:say, msg} ->
        case :gen_tcp.send(sock, [JSON.encode_to_iodata!(msg), ?\n]) do
          :ok -> write(sock)
          _ -> exit(:closed)
        end
    end
  end

  @impl true
  def handle_info(:go, s) do
    :inet.setopts(s.sock, active: :once)
    {:noreply, s}
  end

  def handle_info({:tcp, _, data}, s) do
    parts = :binary.split(s.buf <> data, "\n", [:global])
    {lines, [rest]} = Enum.split(parts, -1)
    Enum.each(lines, &heard(&1, s.writer))

    if byte_size(rest) > @limit do
      {:stop, {:shutdown, :too_long}, s}
    else
      :inet.setopts(s.sock, active: :once)
      {:noreply, %{s | buf: rest}}
    end
  end

  def handle_info({:tcp_closed, _}, s), do: {:stop, :normal, s}
  def handle_info({:tcp_error, _, _}, s), do: {:stop, :normal, s}

  @doc "a line (a message) from a client, answered to its writer: the socket's, or a WebSocket's (TzpBus.Ws)"
  def heard(line, writer) do
    case JSON.decode(line) do
      {:ok, %{"answer" => n} = m} -> Hub.answer(self(), n, m["ok"] == true, if(m["ok"] == true, do: m["result"], else: m["error"]))
      {:ok, %{"verb" => verb} = m} when is_binary(verb) -> asked(m["id"], verb, m["args"] || %{}, writer)
      {:ok, m} -> say(writer, %{id: is_map(m) && m["id"] || nil, ok: false, error: ~s(a request is {"verb": "...", "args": {...}})})
      {:error, _} -> say(writer, %{id: nil, ok: false, error: "not JSON"})
    end
  end

  defp asked(id, _verb, args, writer) when not is_map(args), do: say(writer, %{id: id, ok: false, error: "args must be an object"})

  defp asked(id, verb, args, writer) do
    me = %{pid: self(), writer: writer}
    work = fn -> say(writer, Map.put(outcome(fn -> Verbs.call(verb, args, me) end), :id, id)) end
    if verb in @inline, do: work.(), else: Task.Supervisor.start_child(TzpBus.Tasks, work)
  end

  @doc "what a piece of work came to, as an answer's fields"
  def outcome(work) do
    %{ok: true, result: work.()}
  rescue
    e in Error -> %{ok: false, error: e.message}
    e -> %{ok: false, error: Exception.message(e)}
  catch
    :exit, why -> %{ok: false, error: "it ended: " <> inspect(why, limit: 5)}
  end
end
