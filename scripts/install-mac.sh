#!/bin/sh
# Builds VIcraft and puts the app in the APPS folder on this Mac's Desktop.
set -e
cd "$(dirname "$0")/.."
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH" npx tauri build
to="$HOME/Desktop/APPS/VIcraft.app"
rm -rf "$to.new"
ditto target/release/bundle/macos/VIcraft.app "$to.new"
# The whole app, not only its program: macOS asks about the camera in the words of its Info.plist.
codesign --force --sign - "$to.new"
rm -rf "$to"
mv "$to.new" "$to"
echo "Installed $to, version $(defaults read "$to/Contents/Info" CFBundleShortVersionString)"
