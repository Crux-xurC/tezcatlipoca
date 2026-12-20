defmodule TzpBus.Book do
  @moduledoc """
  run_table (tezcatl's D-run-table) without its panel: a book of lines sent one by one over the bus, the smallest id with
  an empty status first. The books and templates are tezcatl's files as they are. A status records only facts: sent, done
  (the wait went by with no key seen: not "it worked"), send-failed, skip, stop, or a key whose prefix a line of the
  destination's output began with. Nothing else is read.

  A book is read keeping the order of its keys: `doc.top` is the file's own pairs, `doc.rows` a list of maps.
  """
  import TzpBus, only: [fail!: 1]

  @fixed ~w(id input line wait auto status note)
  @wait 3.0

  def fixed, do: @fixed

  def load(path) do
    top =
      case File.read(path) do
        {:ok, text} -> ordered(text, path)
        {:error, why} -> fail!("#{path}: #{:file.format_error(why)}")
      end

    cols = plain(get(top, "columns")) || []
    if Enum.take(cols, length(@fixed)) != @fixed, do: fail!("#{path}: the columns begin #{Enum.join(@fixed, ", ")}")
    if Enum.uniq(cols) != cols, do: fail!("#{path}: a column is there twice")
    doc = %{top: top, columns: cols, defaults: plain(get(top, "defaults")) || %{}, wait: get(top, "wait"), keys: keys(plain(get(top, "keys")) || %{}), rows: []}

    rows =
      for {r, i} <- Enum.with_index(plain(get(top, "rows")) || [], 1) do
        row = Enum.zip(cols, r) |> Enum.reject(&(elem(&1, 1) in [nil, ""])) |> Enum.reduce(blank(doc), fn {c, v}, row -> Map.put(row, c, text(v)) end)
        if row["id"] == "", do: Map.put(row, "id", "#{i}"), else: row
      end

    %{doc | rows: rows}
  end

  defp keys(mine), do: %{"err" => ["! "]} |> Map.merge(mine) |> Enum.reject(&(elem(&1, 1) in [nil, "", []])) |> Map.new(fn {k, p} -> {k, List.wrap(p)} end)
  defp blank(doc), do: Map.new(doc.columns, &{&1, text(Map.get(doc.defaults, &1, ""))})
  defp text(v) when is_binary(v), do: v
  defp text(nil), do: ""
  defp text(v), do: JSON.encode!(v)

  @doc "written whole or not at all; a row a line"
  def save(doc, path) do
    rows = Enum.map(doc.rows, fn r -> Enum.map(doc.columns, &r[&1]) end)
    top = List.keystore(doc.top, "rows", 0, {"rows", rows})

    body =
      Enum.map_join(top, ",\n", fn
        {"rows", []} -> ~s(  "rows": [])
        {"rows", rows} -> ~s(  "rows": [\n) <> Enum.map_join(rows, ",\n", &("    " <> json(&1))) <> "\n  ]"
        {k, v} -> "  " <> json(k) <> ": " <> json(v)
      end)

    tmp = Path.join(Path.dirname(path), ".book-#{System.pid()}-#{System.unique_integer([:positive])}")

    with :ok <- File.write(tmp, "{\n" <> body <> "\n}\n"), :ok <- File.rename(tmp, path) do
      :ok
    else
      {:error, why} ->
        File.rm(tmp)
        raise TzpBus.Error, message: "#{path}: #{:file.format_error(why)}", kind: :book
    end
  end

  @doc "the rows of an intent's answer (its result.book: {put: {column: key}}) after the book's own"
  def add_answer(doc, spec, answer) do
    unless is_list(answer), do: fail!("the answer is not a list of rows")
    first = doc.rows |> Enum.map(&number(&1["id"])) |> Enum.reject(&is_nil/1) |> Enum.max(fn -> 0 end) |> trunc()

    more =
      for {item, i} <- Enum.with_index(answer, first + 1) do
        Enum.reduce(spec["put"], Map.put(blank(doc), "id", "#{i}"), fn {col, key}, row ->
          if col not in variable(doc), do: fail!("not a variable column of the template: #{col}")
          Map.put(row, col, String.replace(text(item[key]), ~r/\s*[\r\n]+\s*/, " "))
        end)
      end

    %{doc | rows: doc.rows ++ more}
  end

  defp variable(doc), do: Enum.drop(doc.columns, length(@fixed))

  def number(s) do
    case Float.parse(String.trim(s)) do
      {n, ""} -> n
      _ -> nil
    end
  end

  defp order(row), do: if(n = number(row["id"]), do: {0, n, ""}, else: {1, 0.0, row["id"]})
  defp failed?(row), do: String.trim(row["status"]) not in ["", "sent", "done", "skip", "stop"]
  defp empty?(row), do: String.trim(row["status"]) == ""

  @doc "{row, nil} | {row, the id of the failure it is skipped for} | nil"
  def next(doc) do
    case doc.rows |> Enum.filter(&empty?/1) |> Enum.sort_by(&order/1) do
      [] -> nil
      [row | _] ->
        before = if String.upcase(String.trim(row["auto"])) == "F", do: Enum.sort_by(doc.rows, &order/1), else: []
        {row, Enum.find_value(before, &(order(&1) < order(row) && failed?(&1) && &1["id"]))}
    end
  end

  def expand(doc, row, quote \\ & &1) do
    if String.trim(row["line"]) == "", do: fail!("the line is empty")
    names = variable(doc)
    Regex.replace(~r/\{([A-Za-z_][A-Za-z0-9_-]*)\}/, row["line"], fn all, name -> if name in names, do: quote.(row[name]), else: all end)
  end

  def wait(doc, row) do
    v = if String.trim(row["wait"]) == "", do: text(doc.wait || @wait), else: row["wait"]

    case number(v) do
      n when is_number(n) and n >= 0 -> n
      _ -> fail!(~s(the wait "#{String.trim(v)}" is not a number of seconds))
    end
  end

  def match(keys, lines) do
    Enum.find_value(lines, fn l -> Enum.find_value(keys, fn {k, ps} -> Enum.any?(ps, &String.starts_with?(l, &1)) && {k, l} end) end)
  end

  def put(doc, id, fields), do: %{doc | rows: Enum.map(doc.rows, &if(&1["id"] == id, do: Map.merge(&1, fields), else: &1))}
  def counts(doc), do: Enum.frequencies_by(doc.rows, & &1["status"])

  @doc "every empty status: stop -> {doc, how many}"
  def stop(doc) do
    {%{doc | rows: Enum.map(doc.rows, &if(empty?(&1), do: %{&1 | "status" => "stop"}, else: &1))}, Enum.count(doc.rows, &empty?/1)}
  end

  # -- JSON that keeps the order of an object's keys: an object is {:obj, [{key, value}]} --------------
  defp ordered(text, path) do
    push = %{null: nil, object_start: fn _ -> [] end, object_push: fn k, v, acc -> [{k, v} | acc] end, object_finish: fn acc, old -> {{:obj, Enum.reverse(acc)}, old} end}

    case :json.decode(text, :ok, push) do
      {{:obj, top}, _, rest} -> if String.trim(rest) == "", do: top, else: fail!("#{path}: not JSON")
      _ -> fail!("#{path}: a book is an object")
    end
  rescue
    e in ErlangError -> fail!("#{path}: not JSON (#{inspect(e.original)})")
    _ in ArgumentError -> fail!("#{path}: not JSON")
  end

  defp get(top, key), do: with({_, v} <- List.keyfind(top, key, 0), do: v)
  defp plain({:obj, pairs}), do: Map.new(pairs, fn {k, v} -> {k, plain(v)} end)
  defp plain(l) when is_list(l), do: Enum.map(l, &plain/1)
  defp plain(v), do: v
  defp json({:obj, pairs}), do: "{" <> Enum.map_join(pairs, ", ", fn {k, v} -> json(k) <> ": " <> json(v) end) <> "}"
  defp json(l) when is_list(l), do: "[" <> Enum.map_join(l, ", ", &json/1) <> "]"
  defp json(v), do: JSON.encode!(v)
end
