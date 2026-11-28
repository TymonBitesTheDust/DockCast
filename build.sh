#!/bin/sh
# Builds dist/DockCast-V<version>.exe and dist/DockCast-V<version>.html.
# Needs Rust with the x86_64-pc-windows-gnu target and MinGW (windres).
# build.rs stops the build if Cargo.toml, res/dockcast.rc and web/index.html disagree on the version.
set -e
cd "$(dirname "$0")"
V=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)
cargo build --release --target x86_64-pc-windows-gnu
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/dockcast.exe "dist/DockCast-V$V.exe"
cp web/index.html "dist/DockCast-V$V.html"
echo "Built DockCast $V: dist/DockCast-V$V.exe, dist/DockCast-V$V.html"
