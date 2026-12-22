# app/bus/lib/intents.ex

tezcatl's intents, run by an Emacs that shows no window (`tzp emacs start`: a daemon of its own, `app/emacs/init.el`), asked
with `emacsclient --eval` in the asker's directory; the answer is JSON. The declarations are read from tezcatl's files
(`TEZCATL_HOME`, else `~/my_app/tezcatl`: `command/dialects/emacs/extensions/*.json`).

## D-intents-as-is

The declarations are tezcatl's files as they are; only the way there is new (no emacs-vent, no port). An intent of the kind
`keys`, or one that runs in the browser, has no meaning without a page and is refused; one that discards needs `intent!`.
Why: Magit and the like keep working from one set of declarations for both tezcatl and this window. Git asking for a
password fails rather than wait for a minibuffer nobody sees.
