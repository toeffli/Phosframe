# Printer capture without a printer: a one-page PDF dropped into the print inbox becomes a capture
# (portable, separate instance). Installing the virtual printer itself needs admin rights and is not done here.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"; $log = Join-Path $dir "phosframe-print.log"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }

function Write-SamplePdf($path) {
  $content = "0 0.6 0.2 rg 100 500 300 200 re f"
  $objs = @(
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>",
    "<< /Length $($content.Length) >>`nstream`n$content`nendstream")
  $sb = New-Object Text.StringBuilder
  [void]$sb.Append("%PDF-1.4`n")
  $offs = @()
  for ($i = 0; $i -lt $objs.Count; $i++) { $offs += $sb.Length; [void]$sb.Append("$($i + 1) 0 obj`n$($objs[$i])`nendobj`n") }
  $xref = $sb.Length
  [void]$sb.Append("xref`n0 $($objs.Count + 1)`n0000000000 65535 f `n")
  foreach ($o in $offs) { [void]$sb.Append(("{0:D10} 00000 n `n" -f $o)) }
  [void]$sb.Append("trailer`n<< /Size $($objs.Count + 1) /Root 1 0 R >>`nstartxref`n$xref`n%%EOF`n")
  [IO.File]::WriteAllText($path, $sb.ToString(), [Text.Encoding]::ASCII)
}

try {
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $data -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null
  "language = `"en`"`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  $inbox = Join-Path $data "PrintInbox"; New-Item -ItemType Directory $inbox -Force | Out-Null
  Write-SamplePdf (Join-Path $inbox "print.pdf")
  Remove-Item $log -ErrorAction SilentlyContinue
  $env:PHOSFRAME_INSTANCE = "-printtest"; $env:PHOSFRAME_LOG = $log; $env:PHOSFRAME_AUTOCAPTURE = "print"
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(40000)) { $p.Kill() }
  $l = @(Get-Content $log -Encoding utf8 -ErrorAction SilentlyContinue)
  Check "print job imported" ($l -match "print imported 1 pages")
  $png = Get-ChildItem (Join-Path $data "Captures") -Filter "Phosframe*_print_*.png" -ErrorAction SilentlyContinue | Select-Object -First 1
  Check "page saved as capture" ($png -ne $null)
  Check "inbox emptied" (-not (Get-ChildItem $inbox -Filter *.pdf -ErrorAction SilentlyContinue))
  if ($png) {
    Add-Type -AssemblyName System.Drawing
    $bmp = [Drawing.Bitmap]::FromFile($png.FullName)
    $c = $bmp.GetPixel(700, 700)   # inside the green box (1600 px wide page)
    Check "page content rendered" ($c.G -gt 120 -and $c.R -lt 40)
    "INFO  $($png.Name) $($bmp.Width)x$($bmp.Height)"
    $bmp.Dispose()
  }
} finally {
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
