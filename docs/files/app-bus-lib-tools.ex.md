# app/bus/lib/tools.ex

Tools: programs of any language, each declared by a file in `$XDG_CONFIG_HOME/tezcatlipoca/tools/NAME.json` (or
`TZP_TOOLS`), whose verbs become the bus's: asked by a line, `tzp`, the socket or the WebSocket, and listed by `verbs` and
`tzp tools`. The files are read at each verb, so no restart is needed. Format and modes: the module's `@moduledoc` and
`app/README.md` ("Tools").

## D-tools-compute

A tool only computes: a request in, an answer out, nothing drawn; where the answer goes is up to who asked. The bus carries
([D-bus-carries](app-bus-lib-tzp_bus.ex.md#d-bus-carries)). Three ways of speaking to one:

- `resident`: started at its first verb and kept; a JSON line each way, matched by `id`; ended after ten minutes unasked.
- `oneshot`: run for each verb as `CMD --once VERB PARAMS-JSON`, the answer on stdout.
- `server`: a WebSocket the tool listens on (gun), the resident messages a frame each.

An answer waits 30 s at most. A line's words are text, so a declared `type` (`number`, `integer`, `boolean`, `object`,
`array`, `path` — expanded against the asker's directory) turns each into what the tool expects; what is not declared goes as
it is. Why: computing belongs in whatever language suits it, and the window stays a window.
