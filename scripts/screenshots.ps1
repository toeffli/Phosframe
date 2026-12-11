# Renders the main screens to PNG via the built-in PHOSFRAME_SHOT hook. Runs a portable copy of the program in a
# folder of its own in %TEMP% (smoke-guard.ps1) with its own instance name, so the user's profile, settings, library
# and running Phosframe are never touched.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\screenshots.ps1 [-Out docs\screenshots]
param([string]$Out = "docs\screenshots")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "target\release\phosframe.exe"
if (-not (Test-Path $exe)) { cargo build --release --manifest-path (Join-Path $root "Cargo.toml") }
$outDir = if ([IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path $root $Out }
New-Item -ItemType Directory -Force $outDir | Out-Null

$shots = @(
  @{ name = "01-capture-hu";   page = "capture";  lang = "hu"; demo = $false; theme = "dark" },
  @{ name = "02-editor-hu";    page = "editor";   lang = "hu"; demo = $true;  theme = "dark" },
  @{ name = "03-design-hu";    page = "design";   lang = "hu"; demo = $false; theme = "dark" },
  @{ name = "04-settings-en";  page = "settings"; lang = "en"; demo = $false; theme = "dark" },
  @{ name = "05-editor-de-light"; page = "editor"; lang = "de"; demo = $true; theme = "light" },
  @{ name = "10-steps-hu";     page = "steps";    lang = "hu"; demo = $true;  theme = "dark" },
  @{ name = "11-simplify-hu";  page = "editor";   lang = "hu"; demo = "simplify"; theme = "dark" },
  @{ name = "13-library-empty-hu"; page = "library"; lang = "hu"; demo = $false; theme = "dark" },
  @{ name = "14-viewer-empty-de"; page = "viewer"; lang = "de"; demo = $false; theme = "light" },
  @{ name = "15-capture-1366x768-hu"; page = "capture"; lang = "hu"; demo = $false; theme = "dark"; size = "1093x576" },
  @{ name = "16-editor-1366x768-en"; page = "editor"; lang = "en"; demo = $true; theme = "dark"; size = "1093x576" },
  @{ name = "06-boot";         page = "capture";  lang = "hu"; demo = $false; theme = "dark"; boot = "0.8" }
)
. "$PSScriptRoot\smoke-guard.ps1"
$exe = New-SmokeCopy $exe; $copyDir = Split-Path $exe -Parent
Set-Content (Join-Path $copyDir "portable.flag") "" -Encoding ascii
$env:PHOSFRAME_INSTANCE = "-test"
foreach ($s in $shots) {
  $env:PHOSFRAME_SHOT = Join-Path $outDir "$($s.name).png"
  $env:PHOSFRAME_PAGE = $s.page
  $env:PHOSFRAME_LANG = $s.lang
  $env:PHOSFRAME_THEME = $s.theme
  if ($s.demo) { $env:PHOSFRAME_DEMO = $(if ($s.demo -is [string]) { $s.demo } else { "1" }) } else { Remove-Item Env:PHOSFRAME_DEMO -ErrorAction SilentlyContinue }
  if ($s.boot) { $env:PHOSFRAME_BOOT = "1"; $env:PHOSFRAME_SHOT_AT = $s.boot } else { Remove-Item Env:PHOSFRAME_BOOT, Env:PHOSFRAME_SHOT_AT -ErrorAction SilentlyContinue }
  if ($s.size) { $env:PHOSFRAME_WINDOW = $s.size } else { Remove-Item Env:PHOSFRAME_WINDOW -ErrorAction SilentlyContinue }
  # the Design system page is a developer page (hidden in release builds unless PHOSFRAME_DEV=1)
  if ($s.page -eq "design") { $env:PHOSFRAME_DEV = "1" } else { Remove-Item Env:PHOSFRAME_DEV -ErrorAction SilentlyContinue }
  $p = Start-Process -FilePath $exe -PassThru
  if (-not $p.WaitForExit(20000)) { $p.Kill(); Write-Warning "$($s.name): timeout" } else { "$($s.name).png" }
}
Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
Remove-SmokeCopy $copyDir
