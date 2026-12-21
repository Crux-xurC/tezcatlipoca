defmodule TzpBus.Keep do
  @moduledoc """
  `-k`: a path kept in the kill ring, behind what was copied last. The first after a copy goes to the second place, the
  next ones after it (third, fourth ...), so a few paths kept one after another stay in the order they were kept and the
  text copied stays first. A copy in between (another text first) starts again at the second place.
  """
  use Agent
  import TzpBus, only: [fail!: 1]

  def start_link(_), do: Agent.start_link(fn -> %{front: nil, next: 2} end, name: __MODULE__)

  @doc "an absolute path that is there, into the kill ring -> the place it went to"
  def keep(path) do
    unless is_binary(path) and Path.type(path) == :absolute and File.exists?(path), do: fail!("-k: no file or directory #{inspect(path)}")

    Agent.get_and_update(__MODULE__, fn s ->
      n = if s.front != nil and front() == s.front, do: s.next, else: 2
      ring(["add", "--at", Integer.to_string(n), path])
      {n, %{front: front(), next: n + 1}}
    end)
  end

  @doc "what a verb answered -> the path in it: the answer itself, or its path"
  def path_of(answer) do
    case answer do
      p when is_binary(p) -> p
      %{"path" => p} -> p
      %{path: p} -> p
      _ -> fail!("-k: the answer names no path")
    end
  end

  defp front do
    case System.cmd(killring(), ["get", "1"], stderr_to_stdout: true) do
      {text, 0} -> text
      _ -> nil
    end
  end

  defp ring(args) do
    case System.cmd(killring(), args, stderr_to_stdout: true) do
      {_, 0} -> :ok
      {said, _} -> fail!("killring: " <> String.trim(said))
    end
  end

  defp killring do
    app = System.get_env("TZP_APP") || Path.expand("../..", __DIR__)
    [Path.join(app, "tools/killring"), System.find_executable("killring")] |> Enum.find(&(&1 && File.exists?(&1))) || fail!("no killring")
  end
end
