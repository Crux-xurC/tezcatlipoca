defmodule TzpBus.Grid do
  @moduledoc """
  Objects of a grid: a rectangle of cells (col, row from 1, cols × rows), its name and its letters, a JSON line each in a file of
  objects (FILE.objects.jsonl beside the canvas FILE, by tzp grid canvas). The bus writes them, one writer at a time, and
  says each change on the topic grid/objects ({"path", "id", "change"}): a table of them reads again.
  """
  use Agent
  import TzpBus, only: [fail!: 1]
  alias TzpBus.Hub

  @fields ~w(col row cols rows)

  def start_link(_), do: Agent.start_link(fn -> nil end, name: __MODULE__)

  @doc "a rectangle grouped: an object appended -> %{path, id}"
  def group(path, a) do
    [col, row, cols, rows] = Enum.map(@fields, &whole(a, &1))
    name = a["name"] |> to_string() |> String.trim()
    text = if is_binary(a["text"]), do: a["text"], else: ""

    serial(fn ->
      have = read(path)
      n = have |> Enum.map(&number(&1["id"])) |> Enum.max(fn -> 0 end)
      id = "o#{n + 1}"
      obj = %{"id" => id, "name" => if(name == "", do: id, else: name), "col" => col, "row" => row, "cols" => cols, "rows" => rows,
              "text" => text, "canvas" => a["canvas"], "panel" => a["panel"], "at" => DateTime.utc_now() |> DateTime.truncate(:second) |> DateTime.to_iso8601()}
      File.mkdir_p!(Path.dirname(path))
      File.write!(path, [JSON.encode_to_iodata!(Map.reject(obj, fn {_, v} -> v in [nil, ""] end)), ?\n], [:append])
      said(path, id, "group")
      %{path: path, id: id}
    end)
  end

  @doc "an object taken away (its line gone; the others as they are)"
  def ungroup(path, id) do
    serial(fn ->
      lines = if File.exists?(path), do: File.read!(path) |> String.split("\n", trim: true), else: []
      {gone, kept} = Enum.split_with(lines, fn l -> match?({:ok, %{"id" => ^id}}, JSON.decode(l)) end)
      if gone == [], do: fail!("no object #{id} in #{path}")
      File.write!(path <> ".part", Enum.map(kept, &[&1, ?\n]))
      File.rename!(path <> ".part", path)
      said(path, id, "ungroup")
      %{path: path, id: id}
    end)
  end

  # one writer at a time; what fails is raised in the one who asked, the writer goes on
  defp serial(work) do
    case Agent.get(__MODULE__, fn _ -> try do: {:ok, work.()}, rescue: (e -> {:error, e, __STACKTRACE__}) end) do
      {:ok, v} -> v
      {:error, e, st} -> reraise e, st
    end
  end

  @doc "the objects of a file (a line not JSON is passed over)"
  def read(path) do
    case File.read(path) do
      {:ok, t} -> for l <- String.split(t, "\n", trim: true), {:ok, %{} = o} <- [JSON.decode(l)], do: o
      _ -> []
    end
  end

  defp said(path, id, change), do: Hub.publish("grid/objects", %{"path" => path, "id" => id, "change" => change})

  defp number("o" <> n), do: (case Integer.parse(n), do: ({i, ""} -> i; _ -> 0))
  defp number(_), do: 0

  defp whole(a, k) do
    case a[k] do
      n when is_integer(n) and n >= 1 -> n
      s when is_binary(s) -> (case Integer.parse(s), do: ({n, ""} when n >= 1 -> n; _ -> fail!("#{k}: a whole number from 1")))
      nil -> fail!("#{k} is needed")
      _ -> fail!("#{k}: a whole number from 1")
    end
  end
end
