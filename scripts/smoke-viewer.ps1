# Image viewer, live: opens a picture from the command line (as a double-click does), pages to the next
# one, turns it and saves the turn, renames, deletes to the Recycle Bin, runs the slideshow and full
# screen. Portable mode + own instance name; works only on its own test pictures in %TEMP%. The one
# picture it moves to the Recycle Bin is removed from there again at the end.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"
$flag = Join-Path $dir "portable.flag"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$log = Join-Path $dir "phosframe-viewer-test.log"
$pics = Join-Path $env:TEMP "sl-viewer-smoke-$PID"
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }

New-Item -ItemType Directory -Force $pics | Out-Null
# a.png 400x300, b.png 600x200 (turned: 200x600), c.png 300x300
foreach ($s in @(@("a", 400, 300), @("b", 600, 200), @("c", 300, 300))) {
  $b = New-Object Drawing.Bitmap $s[1], $s[2]
  $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::FromArgb(40, 160, 90)); $g.Dispose()
  $b.Save((Join-Path $pics "$($s[0]).png"), [Drawing.Imaging.ImageFormat]::Png); $b.Dispose()
}
New-Item -ItemType File $flag -Force | Out-Null
Remove-Item $log -ErrorAction SilentlyContinue
$env:PHOSFRAME_INSTANCE = "-viewertest"
$env:PHOSFRAME_LOG = $log
$env:PHOSFRAME_AUTOCAPTURE = "viewer-demo"
try {
  $p = Start-Process $Exe -ArgumentList "`"$(Join-Path $pics 'a.png')`"" -PassThru
  if (-not $p.WaitForExit(40000)) { $p.Kill(); "FAIL  timeout"; $fail++ }
  $l = @(Get-Content $log -Encoding utf8 -ErrorAction SilentlyContinue)
  $l | Where-Object { $_ -match "^(viewer|demo)" } | ForEach-Object { "LOG   $_" }
  Check "double-clicked picture opens in the viewer with its folder" ($l -match "viewer open .*a\.png \(3 in folder\)")
  Check "next picture" ($l -match "demo paged to 1 size 600x200")
  Check "turned picture saved into the file (re-read: 200x600)" ($l -match "demo after save 200x600")
  Check "renamed" ($l -match "demo renamed True")
  Check "rename that only changes the case (renamed -> Renamed)" ($l -cmatch "demo case rename Renamed\.png")
  Check "deleted to the Recycle Bin, list shorter" ($l -match "demo deleted True list 3->2")
  Check "slideshow moves on" ($l -match "demo slideshow moved True")
  Check "full screen" ($l -match "demo fullscreen true")
  Check "no timeout" (-not ($l -match "demo timeout"))
} finally {
  # take our test picture out of the Recycle Bin again (only files from this test folder)
  $shell = New-Object -ComObject Shell.Application
  $bin = $shell.Namespace(10)
  foreach ($i in @($bin.Items())) {
    $orig = $bin.GetDetailsOf($i, 1)
    if ($orig -like "*sl-viewer-smoke-$PID*") { Remove-Item $i.Path -Force -Recurse -ErrorAction SilentlyContinue }
  }
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item $pics -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
