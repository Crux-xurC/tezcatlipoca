defmodule TzpBus.Runner do
  @moduledoc "The one book that runs: a process of its own, so it goes on when the one who asked, or the window, is gone."
  alias TzpBus.{Book, Client, Hub, Verbs}

  @doc "the book's rows one by one -> how many have which status"
  def run(path, cwd) do
    doc = Book.load(path)
    me = self()
    ref = make_ref()

    {pid, mon} =
      spawn_monitor(fn ->
        try do
          Process.register(self(), __MODULE__)
        rescue
          ArgumentError -> send(me, {ref, %{ok: false, error: "a book is running (stop)"}})
        else
          _ -> send(me, {ref, Client.outcome(fn -> rows(%{doc: doc, path: path, cwd: cwd}) end)})
        end
      end)

    receive do
      {^ref, %{ok: true, result: r}} -> Process.demonitor(mon, [:flush]) && r
      {^ref, %{error: why}} -> Process.demonitor(mon, [:flush]) && TzpBus.fail!(why)
      {:DOWN, ^mon, _, ^pid, why} -> TzpBus.fail!("the book ended: #{inspect(why, limit: 5)}")
    end
  end

  def stop do
    pid = Process.whereis(__MODULE__) || TzpBus.fail!("no book is running")
    mon = Process.monitor(pid)
    send(pid, {:stop, self(), mon})

    receive do
      {^mon, n} -> Process.demonitor(mon, [:flush]) && n
      {:DOWN, ^mon, _, _, _} -> TzpBus.fail!("no book is running")
    end
  end

  defp rows(s) do
    s = stopped(s, 0)

    case Book.next(s.doc) do
      nil ->
        Book.save(s.doc, s.path)
        Book.counts(s.doc)

      {row, nil} -> s |> one(row) |> rows()
      {row, because} -> s |> status(row, "skip", "##{because} failed") |> rows()
    end
  end

  defp one(s, row) do
    {s, {st, note}} = sent(%{s | doc: Book.put(s.doc, row["id"], %{"status" => "sent"})}, row, String.trim(row["input"]))
    status(s, row, st, note)
  rescue
    e in TzpBus.Error ->
      # the book cannot be written, or there is no terminal to send to: no going on. The row waits for the next run
      if e.kind in [:book, :no_window], do: reraise(e, __STACKTRACE__), else: status(s, row, "send-failed", e.message)
  end

  # t: tezcatl's letter for its own command line
  defp sent(s, row, dest) when dest in ["t", "bus"] do
    line = Book.expand(s.doc, row, &(&1 |> String.replace("\\", "\\\\") |> String.replace("\"", "\\\"")))
    _ = Book.wait(s.doc, row)
    task = Task.Supervisor.async_nolink(TzpBus.Tasks, fn -> Client.outcome(fn -> Verbs.line(line, s.cwd) end) end)
    beside(s, task.ref)
  end

  defp sent(s, row, dest) do
    wait = Book.wait(s.doc, row)
    text = TzpBus.Lines.typed(Book.expand(s.doc, row, &String.replace(&1, ";", ";;")))
    from = Hub.ask("row", %{"panel" => dest})
    Hub.ask("send", %{"to" => dest, "text" => text, "enter" => false})
    look(s, dest, from, System.monotonic_time(:millisecond) + round(wait * 1000))
  end

  defp beside(s, ref) do
    receive do
      {^ref, %{ok: true}} -> Process.demonitor(ref, [:flush]) && {s, {"done", ""}}
      {^ref, %{error: why}} -> Process.demonitor(ref, [:flush]) && {s, {"err", why}}
      {:DOWN, ^ref, _, _, why} -> {s, {"err", inspect(why, limit: 5)}}
      {:stop, _, _} = m -> s |> stop_now(m) |> beside(ref)
    end
  end

  defp look(s, dest, from, till) do
    s = stopped(s, 50)

    case Book.match(s.doc.keys, String.split(Hub.ask("read", %{"panel" => dest, "from" => from}), "\n")) do
      nil -> if System.monotonic_time(:millisecond) >= till, do: {s, {"done", ""}}, else: look(s, dest, from, till)
      hit -> {s, hit}
    end
  end

  defp stopped(s, ms) do
    receive do
      {:stop, _, _} = m -> stop_now(s, m)
    after
      ms -> s
    end
  end

  defp stop_now(s, {:stop, who, ref}) do
    {doc, n} = Book.stop(s.doc)
    send(who, {ref, n})
    %{s | doc: doc}
  end

  defp status(s, row, st, note) do
    note = note |> to_string() |> String.split() |> Enum.join(" ") |> String.slice(0, 300)
    doc = Book.put(s.doc, row["id"], %{"status" => st, "note" => note})
    Hub.publish("run", %{book: s.path, id: row["id"], status: st, note: note})
    Book.save(doc, s.path)
    %{s | doc: doc}
  end
end
