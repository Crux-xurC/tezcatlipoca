defmodule TzpBus.Lines do
  @moduledoc """
  A command line of the bus: `<verb> word ... key=value ...`, the same in a run book's row, in the window's input line and
  in the shell after `tzp`. Quotes as in a shell; nothing is expanded.
  """
  import TzpBus, only: [fail!: 1]

  # the words without a key, by position
  @words %{
    "send" => ~w(to text), "open" => ~w(place), "focus" => ~w(panel), "close" => ~w(panel), "intent" => ~w(id), "table" => ~w(id),
    "read" => ~w(panel), "selection" => ~w(panel), "paste" => ~w(panel), "show" => ~w(scene), "shot" => ~w(path), "run" => ~w(book),
    "publish" => ~w(topic data), "book" => ~w(id out), "prompt" => ~w(text), "halt" => ~w(panel), "keep" => ~w(path), "float" => ~w(text title),
    "group" => ~w(objects), "ungroup" => ~w(objects id)
  }

  def parse(line) do
    case String.split(String.trim(line), " ", parts: 2) do
      # what follows is Xipe Totec's, unread, its quotes too
      ["xipe" | rest] -> {"xipe", %{"text" => String.trim(Enum.join(rest))}}
      _ -> words(split(line), line)
    end
  end

  # -k anywhere: the path in the answer kept in the kill ring (TzpBus.Keep)
  defp words([v | rest], line) when v != "xipe" and rest != [] do
    if "-k" in rest, do: with({verb, args} <- words([v | rest -- ["-k"]], line), do: {verb, Map.put(args, "keep", true)}), else: words2([v | rest], line)
  end

  defp words(w, line), do: words2(w, line)

  defp words2([], _), do: fail!("an empty line")
  defp words2([v | rest], _) when v in ["skin", "skin!"], do: {"skin", %{"words" => rest, "force" => v == "skin!"}}
  defp words2(["intent!" | rest], line), do: words("intent", rest, %{"confirm" => true}, line)
  defp words2([verb | rest], line), do: words(verb, rest, %{}, line)

  defp words(verb, rest, args, line) do
    start = if verb in ["intent", "table"], do: Map.put(args, "params", %{}), else: args

    {args, _} =
      Enum.reduce(rest, {start, Map.get(@words, verb, [])}, fn w, {args, places} ->
        pair = String.split(w, "=", parts: 2)

        case {pair, places} do
          {[k, v], _} when is_map_key(args, "params") and is_map_key(args, "id") -> {put_in(args["params"][k], v), places}
          {_, [p | more]} -> {Map.put(args, p, w), more}
          {[k, v], []} -> if k =~ ~r/\A\w+\z/u, do: {Map.put(args, k, v), []}, else: what(w, line)
          _ -> what(w, line)
        end
      end)

    {verb, args}
  end

  defp what(w, line), do: fail!(~s|what is "#{w}" for? (#{line})|)

  @doc "the words of a line, quotes as in a POSIX shell"
  def split(line), do: split(line, nil, nil, [], line)

  # (rest, the word so far or nil, the quote open or nil, the words, the line)
  defp split("", nil, nil, out, _), do: Enum.reverse(out)
  defp split("", w, nil, out, _), do: Enum.reverse([w | out])
  defp split("", _, _, _, line), do: fail!("No closing quotation: #{line}")
  defp split("'" <> r, w, ?', out, l), do: split(r, w, nil, out, l)
  defp split("\"" <> r, w, ?", out, l), do: split(r, w, nil, out, l)
  defp split("\\" <> <<c::utf8, r::binary>>, w, ?", out, l) when c in [?", ?\\], do: split(r, w <> <<c::utf8>>, ?", out, l)
  defp split(<<c::utf8, r::binary>>, w, q, out, l) when q != nil, do: split(r, w <> <<c::utf8>>, q, out, l)
  defp split(<<c, r::binary>>, w, nil, out, l) when c in ~c" \t\r\n", do: split(r, nil, nil, if(w, do: [w | out], else: out), l)
  defp split(<<c, r::binary>>, w, nil, out, l) when c in [?', ?"], do: split(r, w || "", c, out, l)
  defp split("\\", _, nil, _, l), do: fail!("No escaped character: #{l}")
  defp split("\\" <> <<c::utf8, r::binary>>, w, nil, out, l), do: split(r, (w || "") <> <<c::utf8>>, nil, out, l)
  defp split(<<c::utf8, r::binary>>, w, nil, out, l), do: split(r, (w || "") <> <<c::utf8>>, nil, out, l)
  defp split(_, _, _, _, _), do: fail!("a line that is not UTF-8")

  @doc "tezcatl's lead notation in a row to a terminal: ;e is Return, ;; a semicolon; the rest as it is"
  def typed(text), do: Regex.replace(~r/;([e;])/, text, fn _, "e" -> "\r"; _, ";" -> ";" end)
end
