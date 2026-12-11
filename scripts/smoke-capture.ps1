# Capture self-tests (PHOSFRAME_AUTOCAPTURE): every overlay path end to end.
# Portable mode + separate instance name: the user's settings, folders and running Phosframe are untouched.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"
$flag = Join-Path $dir "portable.flag"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$log = Join-Path $dir "phosframe-capture-test.log"
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }

function Run($mode, $settings) {
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $data | Out-Null
  $settings | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  Remove-Item $log -ErrorAction SilentlyContinue
  $env:PHOSFRAME_AUTOCAPTURE = $mode
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(30000)) { $p.Kill(); return @("TIMEOUT") }
  return @(Get-Content $log -ErrorAction SilentlyContinue)
}

New-Item -ItemType File $flag -Force | Out-Null
$env:PHOSFRAME_INSTANCE = "-capturetest"
$env:PHOSFRAME_LOG = $log
try {
  $base = "language = `"en`"`n[capture]`nauto_save = false`n"

  $l = Run "fullscreen" $base
  Check "full screen = size of the monitor under the pointer" ($l -match "capture-ok kind=capture-fullscreen size=\d+x\d+")

  $l = Run "region" $base
  Check "overlay covers the whole virtual desktop" (($l -match "^overlay") -and ($l -match "capture-ok kind=capture-region"))
  $before = ($l -match "^before outer=") | Select-Object -First 1
  $after = ($l -match "^idle ") | Select-Object -First 1
  Check "window position restored after capture" ($after -and $before -and $after.Contains($before.Substring(13)))

  $l = Run "region-window" $base
  Check "click on a window captures that window" ($l -match "capture-ok kind=capture-window")

  $l = Run "region-multi" $base
  Check "multi-area: 2 areas composed into one 500x300 image" ($l -match "capture-ok kind=capture-multi size=500x300")

  $l = Run "region-fixed" ($base + "fixed_size = [320, 200]`n")
  Check "fixed-size selection gives exactly 320x200" ($l -match "capture-ok kind=capture-region size=320x200")

  $l = Run "fullscreen" ($base.Replace("auto_save = false", "auto_save = false`ninclude_cursor = true"))
  Check "mouse pointer captured" ($l -match "cursor drawn \d+x\d+")
  Check "pointer becomes a movable object in the editor" ($l -match "cursor object added")

  $l = Run "series" "language = `"en`"`n"
  $files = @(Get-ChildItem (Join-Path $data "Captures") -Filter *.png -ErrorAction SilentlyContinue)
  Check "repeating capture: 3 shots, 3 PNG files" ((@($l -match "capture-ok kind=capture-fullscreen").Count -eq 3) -and ($files.Count -eq 3))

  $l = Run "preset" "language = `"en`"`n[[presets]]`nname = `"Teszt`"`nmode = `"fullscreen`"`ndelay_s = 0`n[presets.options]`nauto_save = true`nopen_editor = false`n"
  $files = @(Get-ChildItem (Join-Path $data "Captures") -Filter *.png -ErrorAction SilentlyContinue)
  Check "preset runs with its own options (full screen + auto-save)" (($l -match "capture-ok kind=capture-fullscreen") -and ($files.Count -eq 1))

  $l = Run "region-cancel" $base
  Check "Esc/cancel returns without a capture" (-not ($l -match "capture-ok") -and ($l -match "^idle page=Capture"))
  $l = Run "region-ruler" $base
  $exp = ($l | Where-Object { $_ -match "^overlay ruler test expects" } | Select-Object -First 1) -replace "^overlay ruler test expects ", ""
  $got = ($l | Where-Object { $_ -match "^overlay ruler measured" } | Select-Object -First 1) -replace "^overlay ruler measured ", ""
  "INFO  ruler expects $exp, measured $got"
  Check "ruler on the capture overlay measures in screen pixels" ($exp -and ($exp -eq $got) -and -not ($l -match "capture-ok"))
} finally {
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_INSTANCE, Env:PHOSFRAME_LOG, Env:PHOSFRAME_AUTOCAPTURE -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
