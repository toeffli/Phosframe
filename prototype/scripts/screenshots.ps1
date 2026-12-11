# Renders the prototype's main screens to PNG via the built-in SLIPTOFF_SHOT hook.
# Usage: powershell -File scripts\screenshots.ps1 [-Out docs\screenshots]
param([string]$Out = "..\docs\screenshots")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "target\release\sliptoff-prototype.exe"
if (-not (Test-Path $exe)) { cargo build --release --manifest-path (Join-Path $root "Cargo.toml") }
$outDir = if ([IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path $root $Out }
New-Item -ItemType Directory -Force $outDir | Out-Null

$shots = @(
  @{ name = "01-capture-hu";   page = "capture";  lang = "hu"; demo = $false; theme = "dark" },
  @{ name = "02-editor-hu";    page = "editor";   lang = "hu"; demo = $true;  theme = "dark" },
  @{ name = "03-design-hu";    page = "design";   lang = "hu"; demo = $false; theme = "dark" },
  @{ name = "04-settings-en";  page = "settings"; lang = "en"; demo = $false; theme = "dark" },
  @{ name = "05-editor-de-light"; page = "editor"; lang = "de"; demo = $true; theme = "light" },
  @{ name = "06-boot";         page = "capture";  lang = "hu"; demo = $false; theme = "dark"; boot = "0.8" }
)
foreach ($s in $shots) {
  $env:SLIPTOFF_SHOT = Join-Path $outDir "$($s.name).png"
  $env:SLIPTOFF_PAGE = $s.page
  $env:SLIPTOFF_LANG = $s.lang
  $env:SLIPTOFF_THEME = $s.theme
  if ($s.demo) { $env:SLIPTOFF_DEMO = "1" } else { Remove-Item Env:SLIPTOFF_DEMO -ErrorAction SilentlyContinue }
  if ($s.boot) { $env:SLIPTOFF_BOOT = "1"; $env:SLIPTOFF_SHOT_AT = $s.boot } else { Remove-Item Env:SLIPTOFF_BOOT, Env:SLIPTOFF_SHOT_AT -ErrorAction SilentlyContinue }
  $p = Start-Process -FilePath $exe -PassThru
  if (-not $p.WaitForExit(20000)) { $p.Kill(); Write-Warning "$($s.name): timeout" } else { "$($s.name).png" }
}
Remove-Item Env:SLIPTOFF_* -ErrorAction SilentlyContinue
