# Step recorder end to end: a test window with a known button, two synthetic clicks recorded by the
# app (portable, separate instance), guide saved and exported to PDF/DOCX/HTML/MD/PPTX.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe", [string]$Lang = "en")
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"; $log = Join-Path $dir "phosframe-steps.log"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$coords = Join-Path $env:TEMP "phosframe-steps-target.txt"
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }

# test window: DPI aware, top-most, one button called "SlipTest OK"; writes the button centre (physical px)
$form = @'
Add-Type -AssemblyName System.Windows.Forms
Add-Type 'using System.Runtime.InteropServices; public class D { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }'
[D]::SetProcessDPIAware() | Out-Null
# the hidden start-up flag applies to the first window shown: let a throw-away form take it
$d = New-Object Windows.Forms.Form; $d.Show(); $d.Hide(); $d.Dispose()
$f = New-Object Windows.Forms.Form
$f.Text = "SlipTest window"; $f.TopMost = $true; $f.Width = 520; $f.Height = 320; $f.StartPosition = "CenterScreen"
$b = New-Object Windows.Forms.Button
$b.Text = "SlipTest OK"; $b.Left = 40; $b.Top = 40; $b.Width = 200; $b.Height = 60
$f.Controls.Add($b)
$tb = New-Object Windows.Forms.TextBox
$tb.Left = 40; $tb.Top = 140; $tb.Width = 220; $tb.AccessibleName = "Name"
$f.Controls.Add($tb)
$f.Add_Shown({
  $p = $b.PointToScreen((New-Object Drawing.Point 100, 30))
  $q = $tb.PointToScreen((New-Object Drawing.Point 60, 8))
  "$($p.X),$($p.Y),$($q.X),$($q.Y)" | Set-Content $args_file
})
$t = New-Object Windows.Forms.Timer; $t.Interval = 40000; $t.Add_Tick({ $f.Close() }); $t.Start()
[Windows.Forms.Application]::Run($f)
'@
$formFile = Join-Path $env:TEMP "phosframe-steps-form.ps1"
('$args_file = "' + $coords + '"' + "`n" + $form) | Set-Content $formFile -Encoding utf8
$win = $null
try {
  Remove-Item $coords, $log -ErrorAction SilentlyContinue
  $win = Start-Process powershell -ArgumentList "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $formFile -PassThru -WindowStyle Hidden
  for ($i = 0; $i -lt 50 -and -not (Test-Path $coords); $i++) { Start-Sleep -Milliseconds 200 }
  $at = (Get-Content $coords -ErrorAction SilentlyContinue | Select-Object -First 1)
  Check "test window shown" ($at -match '^\d+,\d+,\d+,\d+$')

  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $data -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null
  "language = `"$Lang`"`n[steps]`ntemplate = `"branded`"`ncompany = `"Test Ltd.`"`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  $env:PHOSFRAME_INSTANCE = "-stepstest"; $env:PHOSFRAME_LOG = $log; $env:PHOSFRAME_AUTOCAPTURE = "steps"; $env:PHOSFRAME_STEPS_AT = $at
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(60000)) { $p.Kill() }
  $l = @(Get-Content $log -Encoding utf8 -ErrorAction SilentlyContinue)
  $l | Where-Object { $_ -match "step" } | ForEach-Object { "INFO  $_" }
  Check "recorder started" ($l -match "steps recording started")
  Check "three steps recorded (click, field + typing, keys)" ($l -match "steps recording stopped: 3 steps")
  Check "typing written into the field step" ($l -match 'step recorded: In the .SlipTest window. window: Click in the .Name. field\. Type .Anna.\. Then press Enter\.' -or $l -match 'Click in the .Name. field\. Type .Anna.\. Then press Enter\.')
  Check "repeated keys merged" ($l -match 'Press Down arrow \(2')
  Check "button name from UI Automation" ($l -match 'Click the .SlipTest OK. button')
  $exp = Join-Path $data "Exports"
  Check "guide saved" ((Test-Path (Join-Path $exp "steps-test.phosguide")) -and ($l -match "guide saved None"))
  foreach ($e in "pdf", "docx", "html", "md", "pptx", "txt") {
    $f = Join-Path $exp "steps-test.$e"
    Check "export $e" ((Test-Path $f) -and (Get-Item $f).Length -gt 200 -and -not ($l -match "guide export $e error"))
  }
  $log = Get-ChildItem $exp -Filter "Phosframe_steps_*.txt" -ErrorAction SilentlyContinue | Select-Object -First 1
  Check "click-by-click text log written" ($log -ne $null)
  if ($log) {
    $t = Get-Content $log.FullName -Raw -Encoding utf8
    Check "text log: clicks with time, element, position, typed text and keys" (($t -match '1\. \[\d\d:\d\d:\d\d\] ') -and ($t -match '3\. \[') -and ($t -match 'SlipTest OK') -and ($t -match 'Screen position: \d+, \d+') -and ($t -match 'Anna') -and ($t -match 'Down'))
    $t -split "`r`n" | Select-Object -Skip 14 -First 16 | ForEach-Object { "LOG   $_" }
    $t -split "`r`n" | Select-Object -First 14 | ForEach-Object { "LOG   $_" }
  }
  Check "export txt" (Test-Path (Join-Path $exp "steps-test.txt"))
  Check "markdown images" ((Get-ChildItem (Join-Path $exp "steps-test_files") -Filter *.png -ErrorAction SilentlyContinue).Count -eq 3)
  $pdf = [IO.File]::ReadAllBytes((Join-Path $exp "steps-test.pdf"))
  Check "PDF header" ([Text.Encoding]::ASCII.GetString($pdf, 0, 5) -eq "%PDF-")
} finally {
  if ($win -and -not $win.HasExited) { $win.Kill() }
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }; Remove-Item $coords, $formFile -ErrorAction SilentlyContinue
  if (-not $env:PHOSFRAME_KEEP) { Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir }
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
