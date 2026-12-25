#!/usr/bin/env bash
set -euo pipefail

echo "=== Pulse Music · Xiaomi Mi Music Sync Helper ==="
mkdir -p ./xiaomi_export

if adb shell "su -c 'ls /data/data/com.miui.player/databases/'" 2>/dev/null; then
  adb shell "su -c 'cp /data/data/com.miui.player/databases/*.db /sdcard/Download/'"
  adb pull /sdcard/Download/music.db ./xiaomi_export/music.db || true
  echo "Done! Import ./xiaomi_export/music.db inside Pulse Music -> Mi Sync."
else
  echo "Non-root mode: confirm backup prompt on your phone (empty password)."
  adb backup -f ./xiaomi_export/mi_music.ab -noapk com.miui.player
  echo "Saved ./xiaomi_export/mi_music.ab"
fi
