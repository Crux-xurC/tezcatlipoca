defmodule TzpBus.Hub do
  @moduledoc "Who hears what, and who took on which verbs."
  use GenServer

  @none "no window is running: tzp window"

  def start_link(_), do: GenServer.start_link(__MODULE__, nil, name: __MODULE__)

  def subscribe(me, topics), do: GenServer.call(__MODULE__, {:subscribe, me, topics})
  def publish(topic, data), do: GenServer.call(__MODULE__, {:publish, topic, data})
  def provide(me, verbs, info), do: GenServer.call(__MODULE__, {:provide, me, verbs, info}) |> result()
  def answer(pid, n, ok, value), do: GenServer.cast(__MODULE__, {:answer, pid, n, ok, value})
  @doc "the window's own verbs and what it said of itself, or nil"
  def window, do: GenServer.call(__MODULE__, :window)
  @doc "one of the window's verbs, answered by it"
  def ask(verb, args), do: GenServer.call(__MODULE__, {:ask, verb, args}, :infinity) |> result()

  defp result({:ok, v}), do: v
  defp result({:error, :none}), do: TzpBus.fail!(@none, :no_window)
  defp result({:error, why}), do: TzpBus.fail!(to_string(why))

  @impl true
  def init(_), do: {:ok, %{subs: %{}, window: nil, calls: %{}, n: 0}}

  @impl true
  def handle_call({:subscribe, me, topics}, _, s) do
    unless s.subs[me.pid], do: Process.monitor(me.pid)
    {_, had} = Map.get(s.subs, me.pid, {me.writer, MapSet.new()})
    has = MapSet.union(had, MapSet.new(topics))
    {:reply, Enum.sort(has), put_in(s.subs[me.pid], {me.writer, has})}
  end

  def handle_call({:publish, topic, data}, _, s) do
    to = for {_, {w, topics}} <- s.subs, topic in topics or "*" in topics, do: w
    Enum.each(to, &TzpBus.Client.say(&1, %{topic: topic, data: data}))
    {:reply, length(to), s}
  end

  def handle_call({:provide, _, _, _}, _, %{window: %{}} = s), do: {:reply, {:error, "a window is already running"}, s}

  def handle_call({:provide, me, verbs, info}, _, s) do
    Process.monitor(me.pid)
    {:reply, {:ok, nil}, %{s | window: %{pid: me.pid, writer: me.writer, verbs: verbs, info: info}}}
  end

  def handle_call(:window, _, s), do: {:reply, s.window && Map.take(s.window, [:verbs, :info]), s}
  def handle_call({:ask, _, _}, _, %{window: nil} = s), do: {:reply, {:error, :none}, s}

  def handle_call({:ask, verb, args}, from, s) do
    n = s.n + 1
    TzpBus.Client.say(s.window.writer, %{call: n, verb: verb, args: args})
    {:noreply, %{s | n: n, calls: Map.put(s.calls, n, from)}}
  end

  @impl true
  def handle_cast({:answer, pid, n, ok, value}, %{window: %{pid: pid}} = s) do
    {from, calls} = Map.pop(s.calls, n)
    if from, do: GenServer.reply(from, {if(ok, do: :ok, else: :error), value})
    {:noreply, %{s | calls: calls}}
  end

  def handle_cast({:answer, _, _, _, _}, s), do: {:noreply, s}

  @impl true
  def handle_info({:DOWN, _, :process, pid, _}, s) do
    s = %{s | subs: Map.delete(s.subs, pid)}

    if s.window && s.window.pid == pid do
      for {_, from} <- s.calls, do: GenServer.reply(from, {:error, "the window closed before it answered"})
      {:noreply, %{s | window: nil, calls: %{}}}
    else
      {:noreply, s}
    end
  end
end
