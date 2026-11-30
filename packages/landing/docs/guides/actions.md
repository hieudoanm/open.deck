# Actions

Actions are named commands the server can run on the host — triggered from the
TUI, the desktop web console, the REST API, or a connected client via the
`run_action` WebSocket message. Two kinds exist:

- **`key`** — a key chord (`"Control+Alt+K"`, `"Return"`, `"a"`) injected
  through the same input thread as client keystrokes.
- **`command`** — an arbitrary shell command spawned detached (`sh -c`, stdio
  discarded, not awaited).

## Built-in actions

Always available, no configuration needed:

| Name               | Kind | Detail           |
| ------------------ | ---- | ---------------- |
| `media-play-pause` | key  | `MediaPlayPause` |
| `media-next`       | key  | `MediaNextTrack` |
| `media-prev`       | key  | `MediaPrevTrack` |
| `volume-up`        | key  | `VolumeUp`       |
| `volume-down`      | key  | `VolumeDown`     |
| `volume-mute`      | key  | `VolumeMute`     |

## Custom actions

Define your own in a JSON file — `--actions <path>`, or the default
`$XDG_CONFIG_HOME/opendeck/actions.json` (falls back to
`~/.config/opendeck/actions.json`):

```json
{
  "actions": [
    { "name": "toggle-dnd", "key": "Control+Alt+D" },
    { "name": "screenshot", "command": "grim -g \"$(slurp)\" - | wl-copy" },
    { "name": "lock", "command": "loginctl lock-session" },
    { "name": "spotify-next", "key": "MediaNextTrack" }
  ]
}
```

Rules:

- `name` is required and must be unique enough to address via the API/WS —
  duplicates resolve to the first match.
- `key` and `command` are mutually exclusive in practice: if both are present,
  `key` wins. An entry with neither is skipped.
- Chords follow the same syntax as WS `key` messages: single chars, key names
  (`Return`, `Escape`, `F1`–`F12`), or `Control+Alt+K`-style combinations.
- Commands run detached on the host with the server's environment — they can do
  anything the server user can. There's no sandboxing; anyone who can call
  `run_action` or `POST /actions/run` can execute them, so keep the pairing
  token private (or use a `view`-scoped token for clients that shouldn't run
  actions — `view` tokens get an `error` reply to `run_action` and `403` on the
  REST route).

The file is read once at startup — restart the server (or use `--actions` with a
new path) to pick up changes.

## Running actions

**REST** (token-gated):

```sh
curl -X POST -H 'X-OpenDeck-Token: <token>' \
  -H 'Content-Type: application/json' \
  -d '{"name":"screenshot"}' \
  http://192.168.1.10:47821/actions/run
```

**WebSocket** — any connected client can send:

```json
{ "type": "run_action", "name": "toggle-dnd" }
```

(`full`-scoped tokens only — `view` tokens get an `error` frame.)

**TUI** — the Actions tab (`--tui`, press `3`) lists every action; `Enter` runs
the selected one.

**Desktop web console** — the Overview page's actions runner hits
`GET /actions` + `POST /actions/run`.

Unknown names return an error (`unknown action '<name>'`); a `key` action
injects the chord through the input thread, a `command` action spawns it and
returns immediately — there's no output capture or completion signal.
