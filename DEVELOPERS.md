# DockCast for developers

DockCast is one Windows exe, written in Rust. It has two parts:

- **The viewer:** a single HTML page (`web/index.html`) that shows a UVC capture card. It also runs on its own in a browser.
- **Controllers:** Bluetooth pairing and battery reading for Nintendo Switch controllers. This is the engine from Switch Controller Connector, merged in for 1.3.0.

The [README](README.md) is the user guide.

## Project layout

| Path | What it is |
|---|---|
| `web/index.html` | The whole interface: markup, CSS, JS and both languages. The exe embeds it, and it also works standalone. |
| `src/main.rs` | Entry point: options, single instance, starting the server, the browser window and the tray, and deciding when to exit. |
| `src/server.rs` | Local API: page, screenshots, recordings, heartbeat and the `/api/ctl/*` controller routes. |
| `src/http.rs` | A minimal HTTP/1.1 server on 127.0.0.1 (standard library only). |
| `src/ctl.rs` | Controller state behind the Controllers panel: list, nicknames, auto-connect, battery and low-battery alerts. It's a port of Switch Controller Connector's window logic. |
| `src/bt.rs`, `src/battery.rs`, `src/joycon.rs`, `src/names.rs` | Switch Controller Connector's engine, unchanged apart from moving the message types into `types.rs`. |
| `src/types.rs` | Messages between the engine and the rest of the app (`DeviceRow`, `Event`, `Cmd`, `Tx`). |
| `src/demo.rs` | Fake Bluetooth worker with sample controllers. Used on non-Windows builds and with `--features demo`, for testing. |
| `src/tray.rs` | Notification-area icon (Windows): battery tooltip, low-battery warning, and Open/Quit menu. |
| `src/platform.rs` | Windows-specific bits (finding Edge/Chrome, known folders, message boxes, focusing the window, RNG) and stand-ins for other platforms. |
| `res/` | Icon, manifest and version resource (`dockcast.rc`). |

## Build

Requires Rust and MinGW (for `windres`, which adds the icon, manifest and version info).

```sh
rustup target add x86_64-pc-windows-gnu
./build.sh
# → dist/DockCast-V<version>.exe and dist/DockCast-V<version>.html
```

The version lives in three places: `version` in `Cargo.toml`, `res/dockcast.rc`, and `APP_VERSION` in `web/index.html`. `build.rs` refuses to build if they differ.

To try the interface without Windows or Bluetooth, run `cargo run -- --no-browser` on Linux or macOS. It uses the fake controllers from `demo.rs`. Open the printed address in Chrome.

`cargo test` runs the unit tests: battery maths, nickname storage, query decoding and file-name cleaning.

## How it works

1. **Server.** It serves the embedded page on `127.0.0.1:47800`, trying 47800–47809 and then a random port. The fixed port keeps the page's origin, and therefore its camera permission, stable between launches.
2. **Window.** It opens the page with `msedge --app=… --user-data-dir=%LOCALAPPDATA%\DockCast\browser`, falling back to Chrome, Brave, and finally the default browser.
3. **Controllers.** The Bluetooth and battery workers start right away. The Controllers panel polls `/api/ctl/state` and sends commands.
4. **Tray icon.** It shows each connected controller's battery and gives a Windows warning when one drops below about 10%.
5. **Exit.** DockCast exits when its window closes: the page sends a goodbye beacon, and the exe also watches the browser process. While its own browser is still running, a page that goes quiet (for example minimised and throttled) doesn't close the app, so controller warnings keep working.

A second launch finds the running instance through `%LOCALAPPDATA%\DockCast\session.json` and brings its window to the front.

**Security.** The server only listens on loopback. Every API call needs a random per-launch token from the page URL. Requests are rejected if the `Host` isn't `127.0.0.1` or `localhost` with the right port (DNS rebinding), or if they carry a foreign `Origin`. Saved files are limited to `Pictures\DockCast` and `Videos\DockCast`.

**API** (token in `X-DockCast-Token` or `?t=`):

| Endpoint | What it does |
|---|---|
| `GET /api/ping` | `{"app":"dockcast","version":…}`. No token needed. |
| `POST /api/alive`, `/api/bye` | Lifecycle heartbeat and goodbye. |
| `POST /api/save?name=…png` | Save a screenshot. |
| `POST /api/rec/start?name=…` | Start a recording. Then `POST /api/rec/chunk?id=…` for each chunk and `POST /api/rec/stop?id=…` at the end. |
| `POST /api/open?what=shots\|videos` | Open the folder in Explorer. |
| `GET /api/ctl/state` | Controllers, battery, status line, auto-connect setting, latest low-battery alert and log. |
| `POST /api/ctl/connect?id=…`, `/forget?id=…`, `/rescan`, `/name?id=…&nick=…` | Controller commands. They return `409` while another one is running. |
| `POST /api/ctl/prefs?auto=0\|1&lang=en\|zh` | Auto-connect, plus the language for tray notifications. |

**Flags:** `--reset` (clears the browser profile, including saved permissions), `--version`, `--no-browser`, `--help`.

Nicknames are stored where Switch Controller Connector kept them (`%APPDATA%\SwitchControllerConnector\nicknames.tsv`), so they carry over.
