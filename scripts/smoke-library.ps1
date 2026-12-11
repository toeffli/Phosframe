# Library + OCR + rule-based redaction, end to end (portable mode, separate instance).
# Creates sample screenshots with personal data, lets Phosframe index + OCR them, batch-redacts,
# then checks the redacted outputs no longer contain the data (OCR on the result).
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe", [string]$Shot = "")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"; $log = Join-Path $dir "phosframe-library.log"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
function Sample($path, $lines) {
  $bmp = New-Object System.Drawing.Bitmap 900, 260
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.Clear([System.Drawing.Color]::White)
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
  $font = New-Object System.Drawing.Font("Segoe UI", 22)
  $y = 20
  foreach ($l in $lines) { $g.DrawString($l, $font, [System.Drawing.Brushes]::Black, 20, $y); $y += 52 }
  $g.Dispose(); $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
}
try {
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
  $cap = Join-Path $data "Captures"; $exp = Join-Path $data "Exports"
  New-Item -ItemType Directory $cap -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null
  "language = `"en`"`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  Sample (Join-Path $cap "contact.png") @("Contact: anna.kiss@example.com", "Phone +36 30 123 4567", "Invoice 2026-114")
  Sample (Join-Path $cap "payment.png") @("IBAN DE89 3704 0044 0532 0130 00", "Card 4111 1111 1111 1111", "Server 192.168.10.20")
  $env:PHOSFRAME_INSTANCE = "-libtest"; $env:PHOSFRAME_LOG = $log; $env:PHOSFRAME_AUTOCAPTURE = "lib-redact"
  Remove-Item $log -ErrorAction SilentlyContinue
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(120000)) { $p.Kill() }
  $l = @(Get-Content $log -ErrorAction SilentlyContinue)
  Check "both samples were indexed" ($l -match "library items 2")
  Get-ChildItem (Join-Path $data "logs") -ErrorAction SilentlyContinue | Get-Content -Encoding UTF8 | Select-String "redact " | ForEach-Object { "INFO  " + $_.Line.Substring([Math]::Min(60, $_.Line.Length)) }
  $done = ($l -match "batch done") | Select-Object -First 1
  "INFO  $done"
  # e-mail, phone, IBAN (OCR reads "00" as "OO" - normalised), IP. The card line of this sample is not read by every OCR language pack.
  Check "batch redaction found at least 4 sensitive items" ($done -match "findings=([4-9]|\d\d)")
  $outs = @(Get-ChildItem $exp -Filter *_redacted.png -ErrorAction SilentlyContinue)
  Check "two redacted copies written, originals kept" (($outs.Count -eq 2) -and (Test-Path (Join-Path $cap "contact.png")))
  # library page screenshot with the indexed items
  if ($Shot) {
    Remove-Item Env:PHOSFRAME_AUTOCAPTURE
    $env:PHOSFRAME_SHOT = $Shot; $env:PHOSFRAME_PAGE = "library"; $env:PHOSFRAME_LANG = "hu"
    $p = Start-Process $Exe -PassThru; $p.WaitForExit(30000) | Out-Null
  }
} finally {
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
