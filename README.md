# DockCast

**Version 1.2.0**

Show **any HDMI device** on a Windows PC through a USB capture card, with sound, fullscreen, screenshots and recording. It works with Nintendo Switch, Switch OLED and Switch 2, Samsung Galaxy phones and tablets, PlayStation, Xbox, Steam Deck, laptops and cameras.

```
Device HDMI OUT ──HDMI──▶ capture card ──USB──▶ PC running DockCast
(Switch dock · Galaxy USB-C→HDMI adapter · console · camera …)
```

A PC's HDMI ports are outputs, so a capture card is required. Any UVC (USB video class) card works, including Elgato, AVerMedia, UGREEN, Genki and budget "USB Video" cards. Switch Lite has no video output.

## Two ways to run it

| | `DockCast-<version>.exe` | `DockCast-<version>.html` |
|---|---|---|
| Opens in | Its own window (Edge/Chrome app window) | Any Chromium browser or Firefox |
| Camera permission | Remembered | Asked each time (file:// pages) |
| Screenshots | `Pictures\DockCast` | Downloads |
| Recordings | Streamed to `Videos\DockCast` (any length) | Save dialog (Chrome/Edge) or Downloads |

## Features

- Setup guides for Switch / OLED, Switch 2, Samsung Galaxy and other HDMI devices, with a "Before you start" checklist that adapts to the device you pick.
- Version number in the app (top bar, footer, Settings → About, window title) and in the exe's Windows file details (Properties → Details). `--version` shows it too.
- English and Traditional Chinese (繁體中文). Switch with the **中文 / EN** button, or in Settings → Language. Chinese is chosen automatically on Chinese-language PCs.
- Picks the capture card and its audio automatically. Webcams, virtual cameras and laptop mics are skipped, so you don't get feedback.
- Low-latency playback: no echo cancellation or noise suppression on the audio, no rescaling of the video.
- Presets: 1080p60 (default), 1080p120, 1440p60/120, 4K60/30, 720p60, card default.
- Fit / Fill / Stretch, a stats overlay (resolution, measured fps, dropped frames), and auto-hiding controls.
- Reconnects on its own if the card is unplugged, and warns when the picture is black.
- Keys: `F` fullscreen · `M` mute · `↑/↓` volume · `S` screenshot · `R` record · `I` stats · `D` settings.

## Device tips

- **Switch 2:** if the picture is black, set **System Settings → Display → TV Resolution** to 1080p (or whatever your card supports), turn **HDR Output** and **120 Hz Output** off, and set **Audio → TV Sound** to Stereo.
- **Samsung Galaxy:** needs a model with USB-C video out (S8 and newer S phones, Note 8–20, Z Fold, Z Flip7, Tab S4 and newer except FE) and a USB-C to HDMI adapter. Choose Screen mirroring or DeX. Streaming apps show black (copy protection).
- **PlayStation 5:** turn off **Settings → System → HDMI → Enable HDCP**, with the PS5 plugged straight into a TV first.

## Build

Requires Go 1.22+ and Python 3. There are no third-party Go modules.

```sh
./build.sh      # → dist/DockCast-<version>.exe and dist/DockCast-<version>.html
```

The version lives in two places: `version` in `main.go` and `APP_VERSION` in `web/index.html`. `build.sh` refuses to build if they differ. It also regenerates `rsrc_windows_amd64.syso`, which holds the exe icon and its Windows version info, with `tools/make_syso.py`.

### How the exe works

`DockCast.exe` embeds `web/index.html` and serves it on `127.0.0.1:47800` only. It then opens the page with `msedge --app=… --user-data-dir=%LOCALAPPDATA%\DockCast\browser`, falling back to Chrome, Brave or the default browser. API calls need a per-launch random token and are checked against the Host and Origin headers, so other websites can't reach the local server. The exe exits when the window closes.

`--reset` clears saved permissions, `--version` shows the version, and `--no-browser` only starts the server.
