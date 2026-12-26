#!/bin/sh
# Builds LabCraft and puts the app in the APPS folder on this Mac's Desktop.
set -e
cd "$(dirname "$0")/.."
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH" npx tauri build
to="$HOME/Desktop/APPS/LabCraft.app"
rm -rf "$to.new"
ditto target/release/bundle/macos/LabCraft.app "$to.new"
rm -rf "$to"
mv "$to.new" "$to"
echo "Installed $to, version $(defaults read "$to/Contents/Info" CFBundleShortVersionString)"
