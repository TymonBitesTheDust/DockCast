# DockCast for developers

DockCast is a UVC capture-card viewer: a single HTML file, plus a small Go launcher that turns it into a Windows app. This page covers how it works and how to build it. The [README](README.md) is the user guide.

## Project layout

| Path | What it is |
|---|---|
| `web/index.html` | The whole viewer: markup, CSS, JS and both languages. It runs standalone in a browser and is also embedded in the exe. |
| `main.go` | The exe: local server, API, lifecycle. |
| `platform_windows.go` | Windows bits: browser discovery, message boxes, known folders (Pictures/Videos), opening Explorer. |
| `platform_other.go` | Stubs so the server builds and runs on Linux/macOS for testing. |
| `rsrc_windows_amd64.syso` | Generated COFF resource holding the exe icon and Windows version info. It's picked up by the Go linker automatically. |
| `tools/make_syso.py` | Writes the `.syso` file (icon + `VS_VERSIONINFO`). No external tools needed. |
| `tools/make_icon.py` | Draws the icon (needs Pillow). It's only needed if you delete `tools/*.ico`. |
| `build.sh` | Version check, then the build. |

## Build

Requires Go 1.22+ and Python 3. There are no third-party Go modules.

```sh
./build.sh
# → dist/DockCast-<version>.exe and dist/DockCast-<version>.html
```

The version lives in two places: `version` in `main.go` and `APP_VERSION` in `web/index.html`. `build.sh` refuses to build if they differ. It also regenerates `rsrc_windows_amd64.syso` with the current version, so Windows shows it in Properties → Details.

To build by hand: `GOOS=windows GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-H=windowsgui -s -w" -o DockCast.exe .`

## How the viewer works

- **Device choice:** `enumerateDevices()` is scored by label. Capture-card names and USB vendor IDs (Elgato, AVerMedia, MacroSilicon, Magewell, Blackmagic) score up; webcams and virtual cameras score down. Audio is matched by `groupId`, then by label. An ordinary microphone is never picked automatically, to avoid feedback.
- **Low latency:** video uses `resizeMode: 'none'` with ideal width, height and fps from the chosen preset. Audio has echo cancellation, noise suppression and AGC turned off, and plays through Web Audio with `latencyHint: 'interactive'`.
- **Recording:** `MediaRecorder` prefers MP4 (H.264/AAC) and falls back to WebM. In the exe, chunks stream to disk through the local API, so length is unlimited. The standalone HTML uses the File System Access save picker, or memory plus a download.
- **Extras:** auto-reconnect on `track.onended` and `devicechange`, a black-frame detector (32×18 luminance probe), the screen Wake Lock, and `localStorage` for settings.
- **Languages:** English text is in the markup. Traditional Chinese is in `ZH_STATIC` (static blocks keyed by `data-i18n`) and `MSG.zh` (runtime strings).

## How the exe works

1. Serves the embedded `index.html` on `127.0.0.1:47800`. It tries 47800–47809, then a random port. The fixed port keeps the page's origin, and therefore its camera permission, stable between launches.
2. Opens it with `msedge --app=… --user-data-dir=%LOCALAPPDATA%\DockCast\browser`, falling back to Chrome, Brave, and finally the default browser.
3. Exits when the window closes. The page sends a heartbeat and a `sendBeacon` goodbye; the exe also watches the browser process.

**Security:** the server only listens on loopback. Every API call needs a random per-launch token (in the page URL). Requests are rejected if the `Host` isn't `127.0.0.1` or `localhost` with the right port (which stops DNS rebinding), or if they carry a foreign `Origin`. File names are sanitised, and files are only written inside `Pictures\DockCast` and `Videos\DockCast`.

**API** (token in `X-DockCast-Token`, or `?t=`):

| Endpoint | What it does |
|---|---|
| `GET /api/ping` | `{"app":"dockcast","version":…}`. No token needed. |
| `POST /api/alive`, `/api/bye` | Lifecycle heartbeat and goodbye. |
| `POST /api/save?name=…png` | Save a screenshot. |
| `POST /api/rec/start?name=…` | Start a recording. Then `POST /api/rec/chunk?id=…` for each chunk and `POST /api/rec/stop?id=…` at the end. |
| `POST /api/open?what=shots\|videos` | Open the folder in Explorer. |

**Flags:** `--reset` (clears the browser profile, including saved permissions), `--version`, `--no-browser` (server only, prints the URL), `--help`.

A second launch finds the running instance through `%LOCALAPPDATA%\DockCast\session.json` and opens another window on it.

## Testing

There's no automated test suite in the repo yet. During development the viewer was driven with Playwright in Chrome using `--use-fake-device-for-media-stream` and `--use-file-for-fake-video-capture=<file>.y4m` to simulate a capture card. For the exe's server, build for Linux and run `go run . --no-browser`.
