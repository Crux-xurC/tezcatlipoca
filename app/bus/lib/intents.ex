defmodule TzpBus.Intents do
  @moduledoc """
  tezcatl's intents, run by an Emacs that shows no window (a daemon of its own, asked with emacsclient).

  The declarations are tezcatl's files as they are (command/dialects/emacs/extensions/*.json); only the way there is new:
  the form is evaluated by `emacsclient --eval` in the directory of the asker, and the answer is JSON. An intent of kind
  "keys", or one that runs in the browser, has no meaning here and is refused.
  """
  import TzpBus, only: [fail!: 1]

  def home do
    [System.get_env("TEZCATL_HOME"), Path.expand("~/my_app/tezcatl")]
    |> Enum.find(&(&1 && File.dir?(Path.join(&1, "command")))) || fail!("tezcatl's declarations are not found (TEZCATL_HOME)")
  end

  def load do
    for f <- Enum.sort(Path.wildcard(Path.join(home(), "command/dialects/emacs/extensions/*.json"))),
        it <- JSON.decode!(File.read!(f))["intents"] || [], into: %{}, do: {it["id"], it}
  end

  def get(id), do: load()[id] || fail!("no intent #{id}")

  def elisp(v) do
    s = Regex.replace(~r/[\\"\x00-\x1f\x7f]/, to_string(v), fn
      "\\" -> "\\\\"
      "\"" -> "\\\""
      "\n" -> "\\n"
      "\t" -> "\\t"
      "\r" -> "\\r"
      <<c>> -> "\\" <> String.pad_leading(Integer.to_string(c, 8), 3, "0")
    end)

    ~s("#{s}")
  end

  defp literal(v, spec) do
    case spec["type"] || "string" do
      t when t in ["string", "path"] -> elisp(v)
      "int" -> if to_string(v) =~ ~r/\A-?\d+\z/, do: to_string(v), else: fail!(~s(#{spec["name"]}: an integer, got "#{v}"))
      "bool" -> if v in [true, "true", "t"], do: "t", else: ":false"
      "enum" -> if to_string(v) in (spec["values"] || []), do: to_string(v), else: fail!("#{spec["name"]}: one of #{Enum.join(spec["values"] || [], ", ")}")
      t -> fail!(~s(unknown param type "#{t}"))
    end
  end

  def fill(it, args) do
    params = Map.new(it["params"] || [], &{&1["name"], &1})

    case Map.keys(args) -- Map.keys(params) do
      [] -> :ok
      extra -> fail!("#{it["id"]} has no param #{Enum.join(extra, ", ")} (it has: #{if params == %{}, do: "none", else: Enum.join(Map.keys(params), ", ")})")
    end

    Regex.replace(~r/\{\{\s*([A-Za-z0-9_.-]+)\s*\}\}/, it["emacs"]["form"], fn _, name ->
      spec = params[name] || fail!("#{it["id"]} needs {{#{name}}}, which only the browser knows")
      v = Enum.find([args[name], spec["default"]], &(&1 not in [nil, ""]))
      if v == nil and spec["required"], do: fail!(~s(missing param "#{name}"))
      literal(if(v == nil, do: "", else: v), spec)
    end)
  end

  def form(it, args, cwd) do
    em = it["emacs"] || %{}
    unless em["kind"] == "eval" and em["form"], do: fail!("#{it["id"]} is not an evaluation in Emacs: it has no meaning outside tezcatl's pages")
    f = fill(it, args)

    # an intent whose form returns a process (later): waited for here; Emacs goes on answering others meanwhile
    f = if em["later"], do: ~s"""
    (let ((p #{f})) (unless (processp p) (error "a later intent's form did not return a process"))
      (while (process-live-p p) (accept-process-output p 0.1)) (accept-process-output nil 0.05)
      (let* ((f (process-get p 'tez-output)) (o (or (and f (ignore-errors (funcall f p))) "")) (c (process-exit-status p)))
        (if (eq c 0) (list :exit 0 :output o) (error "exited %s: %s" c o))))
    """, else: f

    # The answer crosses as base64 of JSON: emacsclient prints a Lisp string, and base64 needs no unescaping
    ~s"""
    (let ((default-directory #{elisp(String.trim_trailing(cwd, "/") <> "/")}))
      (base64-encode-string (json-serialize
        (condition-case e (list :ok t :value (let ((v #{f})) (if (null v) :null v)))
          (quit (list :ok :false :value "interrupted"))
          (error (list :ok :false :value (error-message-string e))))) t))
    """
  end

  def run(id, args, cwd, confirmed) do
    it = get(id)
    if it["discards"] && !confirmed, do: fail!("#{id} discards what cannot be had back: --confirm runs it")
    server = System.get_env("TZP_EMACS_SERVER") || "tezcatlipoca"
    {out, code} = System.cmd(client(), ["-s", server, "--eval", form(it, args, cwd)], stderr_to_stdout: true)
    out = String.trim(out)

    cond do
      code != 0 and out =~ ~r/can't (find socket|connect)/ -> fail!("Emacs is not running for tezcatlipoca: tzp emacs start")
      code != 0 -> fail!(if(out == "", do: "emacsclient exited #{code}", else: out))
      true -> answer(out)
    end
  end

  defp answer(out) do
    last = out |> String.split("\n") |> List.last() |> String.trim("\"")

    with {:ok, text} <- Base.decode64(last), {:ok, %{"ok" => ok, "value" => v}} <- JSON.decode(text) do
      if ok == true, do: v, else: fail!(to_string(v))
    else
      _ -> fail!("not an answer: #{String.slice(out, 0, 200)}")
    end
  end

  defp client do
    d = System.get_env("TZP_EMACS_BIN")
    p = if d, do: Path.join(d, "emacsclient"), else: System.find_executable("emacsclient")
    if p && File.exists?(p), do: p, else: fail!("emacsclient is not found (PATH, or TZP_EMACS_BIN=<its directory>)")
  end
end
