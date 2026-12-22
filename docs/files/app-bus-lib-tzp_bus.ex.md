# app/bus/lib/tzp_bus.ex

The bus: JSON lines over a Unix socket (`$XDG_RUNTIME_DIR/tezcatlipoca/bus.sock`) only its owner can open, and the application
under it: the hub, `Keep`, `Grid`, the clients, the tools' processes, and the WebSocket when one is set. Its messages are written in the
module's `@moduledoc`; the verbs it answers itself are `verbs.ex`'s, the others go to whoever `provide`d them.

```
{"id": 1, "verb": "send", "args": {...}}  ->  {"id": 1, "ok": true, "result": ...} | {"id": 1, "ok": false, "error": "..."}
{"verb": "subscribe", "args": {"topics": ["activity"]}}  -> from then on also {"topic": "...", "data": ...}
{"id": 1, "verb": "provide", "args": {"verbs": {"send": "to, text"}, "info": {...}}}
bus -> window {"call": 7, "verb": ..., "args": ...}      window -> bus {"answer": 7, "ok": true, "result": ...}
```

## D-bus-carries

The bus carries requests and answers and reads no meaning into them. What only a window can do (terminals, pictures, the
skin) the window takes on with `provide`, and the bus forwards those verbs to it as calls. Why: the window can be replaced
or written in another language with no change to the bus, and every client (`tzp`, a script, a page over the WebSocket, a
tool) asks the same way. A second bus on the same socket is refused; a dead socket is replaced.

## D-bus-outlives

The bus is started by `tzp` when it is needed and goes on when the window closes; a running book goes on too, up to its first
row for a terminal, which waits for the next window (`runner.ex`: the book is a process of its own). A window started from a
newer package replaces an older bus nobody uses. Why: closing the window must not lose work in flight, and what does not need
a window (intents, tools, Xipe Totec, the kill ring) works without one.
