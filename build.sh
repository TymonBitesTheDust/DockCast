#!/bin/sh
# Builds dist/DockCast-<version>.exe and dist/DockCast-<version>.html.
# Needs Go 1.22+ and Python 3. Pillow is only needed if you delete tools/*.ico.
set -e
cd "$(dirname "$0")"
V=$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' main.go)
H=$(sed -n "s/^const APP_VERSION = '\([^']*\)';.*/\1/p" web/index.html)
if [ -z "$V" ] || [ "$V" != "$H" ]; then
  echo "Version mismatch: main.go says '$V', web/index.html says '$H'. Update both." >&2
  exit 1
fi
[ -f tools/dockcast.ico ] || python3 tools/make_icon.py web/icon.png tools/dockcast.ico
python3 tools/make_syso.py --version "$V" tools/dockcast.ico tools/dockcast-256.ico rsrc_windows_amd64.syso
mkdir -p dist
GOOS=windows GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags "-H=windowsgui -s -w" -o "dist/DockCast-$V.exe" .
cp web/index.html "dist/DockCast-$V.html"
echo "Built DockCast $V: dist/DockCast-$V.exe, dist/DockCast-$V.html"
