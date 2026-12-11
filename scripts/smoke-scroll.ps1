# Live scrolling-capture test: opens a WinForms window with 300 numbered lines, lets Phosframe
# auto-scroll it and checks that the stitched image is much taller than the visible area.
# Portable mode + separate instance name: user settings and a running Phosframe stay untouched.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe", [string]$KeepResult = "")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class SW { [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
"@
[SW]::SetProcessDPIAware() | Out-Null
$form = @'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System.Runtime.InteropServices; public class D { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
"@
[D]::SetProcessDPIAware() | Out-Null
$f = New-Object System.Windows.Forms.Form
$f.Text = "Phosframe scroll test"; $f.StartPosition = "Manual"; $f.Location = New-Object System.Drawing.Point(100,100); $f.Size = New-Object System.Drawing.Size(640,520); $f.TopMost = $true
$t = New-Object System.Windows.Forms.TextBox; $t.Multiline = $true; $t.ScrollBars = "Vertical"; $t.Dock = "Fill"; $t.Font = New-Object System.Drawing.Font("Consolas", 12)
$t.Text = (1..300 | ForEach-Object { "Line {0:D3}  " -f $_ + ("abcdefghijklmnopqrstuvwxyz".Substring(0, ($_ * 7) % 26 + 1)) * 2 }) -join "`r`n"
$t.SelectionStart = 0; $f.Controls.Add($t)
[System.Windows.Forms.Application]::Run($f)
'@
$ff = Join-Path $env:TEMP "phosframe-scrollform.ps1"
Set-Content $ff $form -Encoding utf8
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"; $log = Join-Path $dir "phosframe-scroll.log"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
$fp = Start-Process powershell -ArgumentList "-NoProfile -STA -ExecutionPolicy Bypass -File `"$ff`"" -PassThru
try {
  $h = [IntPtr]::Zero
  for ($i = 0; $i -lt 40 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250; $h = [SW]::FindWindowW([NullString]::Value, "Phosframe scroll test") }
  if ($h -eq [IntPtr]::Zero) { throw "test window did not appear - aborting so no other window gets scrolled" }
  Start-Sleep 1
  $r = New-Object SW+RECT; [SW]::GetWindowRect($h, [ref]$r) | Out-Null
  # inside the text box, below the title bar, left of the scrollbar
  $region = "{0},{1},{2},{3}" -f ($r.L + 20), ($r.T + 60), ($r.R - $r.L - 80), ($r.B - $r.T - 120)
  "INFO  test window $($r.L),$($r.T)-$($r.R),$($r.B); region $region"
  New-Item -ItemType Directory $data -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null; Remove-Item $log -ErrorAction SilentlyContinue
  "language = `"en`"`n[capture]`nauto_save = true`nopen_editor = false`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  $env:PHOSFRAME_INSTANCE = "-scrolltest"; $env:PHOSFRAME_LOG = $log; $env:PHOSFRAME_AUTOCAPTURE = "scroll"; $env:PHOSFRAME_SCROLL_RECT = $region
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(120000)) { $p.Kill() }
  $l = @(Get-Content $log -ErrorAction SilentlyContinue)
  $png = Get-ChildItem (Join-Path $data "Captures") -Filter *.png -ErrorAction SilentlyContinue | Select-Object -First 1
  Check "scrolling capture finished" ($l -match "capture-ok kind=capture-scrolling")
  if ($png) {
    $im = [System.Drawing.Image]::FromFile($png.FullName); $wh = "$($im.Width)x$($im.Height)"; $tall = $im.Height; $im.Dispose()
    "INFO  stitched image $wh"
    Check "stitched image is at least 4x taller than the visible area" ($tall -ge 4 * ($r.B - $r.T - 120))
    if ($KeepResult) { Copy-Item $png.FullName $KeepResult -Force }
  } else { Check "stitched image saved" $false }

  # object capture (UI Automation): the text box under desktop point (600,400) inside the test window
  Remove-Item $log -ErrorAction SilentlyContinue
  $env:PHOSFRAME_AUTOCAPTURE = "region-object"
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(60000)) { $p.Kill() }
  $l = @(Get-Content $log -ErrorAction SilentlyContinue)
  $objs = ($l -match "^objects ") | Select-Object -First 1
  $ok = ($l -match "capture-ok kind=capture-window size=(\d+)x(\d+)") | Select-Object -First 1
  "INFO  $objs; $ok"
  $sizeOk = $false
  if ($ok -match "size=(\d+)x(\d+)") { $w = [int]$Matches[1]; $hh = [int]$Matches[2]; $sizeOk = ($w -lt ($r.R - $r.L)) -and ($hh -lt ($r.B - $r.T)) -and $w -gt 100 }
  Check "Shift-hover object capture returns a UI element smaller than its window" $sizeOk
} finally {
  Stop-Process $fp -ErrorAction SilentlyContinue
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }; Remove-Item $ff -ErrorAction SilentlyContinue
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_INSTANCE, Env:PHOSFRAME_LOG, Env:PHOSFRAME_AUTOCAPTURE, Env:PHOSFRAME_SCROLL_RECT -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
