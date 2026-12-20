# :juncture point | back | forward | go <id>  -- on this buffer's unsaved text; u undoes it, :w writes it.
# Not loaded by anything: source it from your kakrc if you want it. The program juncture is to be on PATH.
#
# A last line "." is put there and taken away again: when | replaces every line of a buffer, Kakoune adds a line at the
# end, and a line which stays keeps it from that (and the cursor near its place).
define-command juncture -params 1..2 -docstring 'juncture point|back|forward|go <id>: points of the whole text' %{
    evaluate-commands %sh{
        case "$1" in point|back|forward|go) ;; *) echo "fail 'juncture point|back|forward|go <id>'"; exit ;; esac
        case "$2" in *[!a-z0-9]*) echo "fail 'juncture: not a point'"; exit ;; esac
        command -v juncture >/dev/null || echo "fail 'the program juncture is not on PATH'"
    }
    evaluate-commands -draft -no-hooks -save-regs '|' %{
        execute-keys "ge<a-!>echo .<ret>%%|sed '$d' | juncture %arg{1} --pipe ""$kak_buffile"" %arg{2} | awk 1; echo .<ret>gexd"
    }
}
