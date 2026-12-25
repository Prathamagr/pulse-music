# Helper script to pull Xiaomi Mi Music (com.miui.player) play counts on Windows via ADB.
# Usage: .\tools\extract_xiaomi_counts.ps1
# Requires: USB Debugging enabled on phone and adb in PATH.

$ErrorActionPreference = "Stop"

Write-Host "=== Pulse Music · Xiaomi Mi Music Sync Helper ===" -ForegroundColor Cyan
Write-Host "Checking connected Android device..."
adb devices

Write-Host "`nTrying root pull of com.miui.player databases (works on rooted phones)..." -ForegroundColor Yellow
$outDir = ".\xiaomi_export"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

try {
    adb shell "su -c 'ls /data/data/com.miui.player/databases/'" | Out-Host
    adb shell "su -c 'cp /data/data/com.miui.player/databases/*.db /sdcard/Download/'"
    adb pull /sdcard/Download/music.db "$outDir\music.db" 2>$null
    Write-Host "Copied music.db! Transfer it to your phone and open Pulse Music -> Mi Sync -> Import Xiaomi File." -ForegroundColor Green
    exit 0
} catch {
    Write-Host "Device is non-rooted. Falling back to ADB Backup..." -ForegroundColor Yellow
}

Write-Host "Confirm the backup prompt on your phone screen (leave password blank)."
adb backup -f "$outDir\mi_music.ab" -noapk com.miui.player
Write-Host "Saved $outDir\mi_music.ab. Note: newer HyperOS/Android versions may disallow adb backup on com.miui.player."
Write-Host "If blocked, you can also export a CSV/JSON with columns: title,artist,path,play_count,last_played"
