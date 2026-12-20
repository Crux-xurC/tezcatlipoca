defmodule TzpBus.Xipe do
  @moduledoc """
  Xipe Totec, asked directly: JSON-RPC over its WebSocket on the loopback (`xipe start`). A line goes as its `input`
  method, unread: what a line means is Xipe Totec's.
  """
  import TzpBus, only: [fail!: 1]

  @max 64 * 1024 * 1024

  @doc "TZP_XIPE_URL, else the port of the session running, else XIPE_TOTEC_PORT, else 4200"
  def url do
    System.get_env("TZP_XIPE_URL") ||
      (
        state = System.get_env("XIPE_TOTEC_STATE_DIR") || Path.join(System.get_env("XDG_STATE_HOME") || Path.expand("~/.local/state"), "xipe_totec")

        port =
          with {:ok, text} <- File.read(Path.join(state, "session.json")), {:ok, %{"port" => p}} <- JSON.decode(text) do
            p
          else
            _ -> System.get_env("XIPE_TOTEC_PORT") || "4200"
          end

        "ws://127.0.0.1:#{port}/"
      )
  end

  @doc "one line as it is -> what Xipe Totec says of it"
  def line(text, address \\ url()) do
    sock = connect(address)

    try do
      _ = ask(sock, 1, "initialize", %{})
      m = ask(sock, 2, "input", %{"text" => text})
      said = get_in(m, ["dialogue", "text"])
      outcomes = if is_map(m["result"]), do: m["result"]["outcomes"] || [], else: []

      cond do
        e = m["error"] -> fail!(said || "! " <> error(e))
        Enum.all?(outcomes, &(Map.get(&1, "ok", true) == true)) -> said || ""
        true -> fail!(said || "")
      end
    after
      :gen_tcp.close(sock)
    end
  end

  defp error(%{} = e), do: to_string(e["message"] || e["code"] || inspect(e))
  defp error(e), do: inspect(e)

  defp ask(sock, n, method, params) do
    id = "tzp-#{n}"
    frame(sock, 1, JSON.encode!(%{jsonrpc: "2.0", id: id, method: method, params: params}))
    answer(sock, id)
  end

  defp answer(sock, id) do
    case JSON.decode!(message(sock, [], 0)) do
      %{"id" => ^id} = m -> m
      _ -> answer(sock, id)
    end
  end

  def connect(address) do
    u = URI.parse(address)
    unless u.scheme == "ws" and u.host in ["127.0.0.1", "localhost", "::1"], do: fail!("Xipe Totec is on this machine only (ws://127.0.0.1:<port>/): #{address}")
    family = if u.host == "::1", do: [:inet6], else: []

    case :gen_tcp.connect(String.to_charlist(u.host), u.port || 80, [:binary, active: false, packet: :raw] ++ family, 10_000) do
      {:ok, sock} ->
        :gen_tcp.send(sock, "GET #{u.path || "/"} HTTP/1.1\r\nHost: #{u.host}:#{u.port || 80}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n" <>
          "Sec-WebSocket-Key: #{Base.encode64(:crypto.strong_rand_bytes(16))}\r\nSec-WebSocket-Version: 13\r\n\r\n")
        head = head(sock, "")
        unless head =~ ~r/\A\S+ 101 /, do: fail!("not a WebSocket at #{address}: #{head |> String.split("\r\n") |> hd()}")
        sock

      _ -> fail!("no Xipe Totec at #{address}: xipe start")
    end
  end

  defp head(_, got) when byte_size(got) > 65_536, do: fail!("not a WebSocket")
  defp head(sock, got), do: if(String.ends_with?(got, "\r\n\r\n"), do: got, else: head(sock, got <> some(sock, 1, 10_000)))

  defp some(_, 0, _), do: ""

  defp some(sock, n, timeout) do
    case :gen_tcp.recv(sock, n, timeout) do
      {:ok, data} -> data
      {:error, :timeout} -> fail!("Xipe Totec did not answer")
      {:error, _} -> fail!("Xipe Totec closed the connection")
    end
  end

  defp frame(sock, op, data) do
    n = byte_size(data)
    mask = :crypto.strong_rand_bytes(4)
    size = cond do
      n < 126 -> <<1::1, n::7>>
      n < 65_536 -> <<1::1, 126::7, n::16>>
      true -> <<1::1, 127::7, n::64>>
    end
    pad = binary_part(:binary.copy(mask, div(n, 4) + 1), 0, n)
    :gen_tcp.send(sock, [<<1::1, 0::3, op::4>>, size, mask, :crypto.exor(data, pad)])
  end

  defp message(sock, parts, size) do
    <<fin::1, _::3, op::4, masked::1, n::7>> = some(sock, 2, :infinity)
    n = case n do
      126 -> :binary.decode_unsigned(some(sock, 2, :infinity))
      127 -> :binary.decode_unsigned(some(sock, 8, :infinity))
      _ -> n
    end
    if masked == 1 or size + n > @max, do: fail!("a frame that cannot be read")
    data = some(sock, n, :infinity)

    case op do
      9 -> frame(sock, 10, data) && message(sock, parts, size)
      8 -> fail!("Xipe Totec closed the connection")
      o when o in [0, 1, 2] and fin == 1 -> IO.iodata_to_binary([parts, data])
      o when o in [0, 1, 2] -> message(sock, [parts, data], size + n)
      _ -> message(sock, parts, size)
    end
  end
end
