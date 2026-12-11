# End-to-end test: global hotkey → full-screen capture → auto-save PNG.
# Runs the release build in portable mode (target\release\Data) under a separate instance name,
# so the user's settings and any running Phosframe stay untouched.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"
$flag = Join-Path $dir "portable.flag"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$log = Join-Path $dir "phosframe-hotkey-test.log"
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item $log -ErrorAction SilentlyContinue
New-Item -ItemType Directory $data | Out-Null
New-Item -ItemType File $flag -Force | Out-Null
@"
language = "en"
[hotkeys.fullscreen]
ctrl = true
alt = true
key = "F13"
[capture]
auto_save = true
open_editor = true
"@ | Set-Content (Join-Path $data "settings.toml") -Encoding utf8

Add-Type @"
using System; using System.Runtime.InteropServices;
public class Keys { [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra); }
"@
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
try {
  $env:PHOSFRAME_INSTANCE = "-hotkeytest"
  $env:PHOSFRAME_LOG = $log
  $p = Start-Process $Exe -PassThru
  Start-Sleep 4
  # Ctrl+Alt+F13 down/up
  [Keys]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [Keys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
  [Keys]::keybd_event(0x7C, 0, 0, [UIntPtr]::Zero); [Keys]::keybd_event(0x7C, 0, 2, [UIntPtr]::Zero)
  [Keys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); [Keys]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
  Start-Sleep 4
  $lines = Get-Content $log -ErrorAction SilentlyContinue
  Check "hotkey triggered a full-screen capture" ($lines -match "capture-ok kind=capture-fullscreen")
  $png = Get-ChildItem (Join-Path $data "Captures") -Filter *.png -ErrorAction SilentlyContinue
  Check "capture auto-saved as PNG in the configured folder" ($png.Count -eq 1)
  if ($png) { "INFO  $($png[0].Name) $([math]::Round($png[0].Length / 1KB)) KB" }
  Stop-Process $p -ErrorAction SilentlyContinue
} finally {
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_INSTANCE, Env:PHOSFRAME_LOG -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
