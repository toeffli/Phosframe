# Administrator checks in ONE go (one UAC prompt): per-machine install of the test identity with the
# virtual printer and the hu/de/en OCR packs, a test print, then uninstall. The OCR packs stay, and the
# "Phosframe Printer" is set up again at the end so it can be used with the normal Phosframe.
# Start: right click → "Run with PowerShell" (or: powershell -ExecutionPolicy Bypass -File scripts\test-admin.ps1)
param([string]$Dist = "", [switch]$Relaunched)
$ErrorActionPreference = "Stop"
$me = $MyInvocation.MyCommand.Path
# Started from a packaged (MSIX) app's terminal, e.g. the Claude app: new folders under %LOCALAPPDATA%
# are redirected into that app's package, so the print spooler cannot find the printer's inbox folder
# (Add-PrinterPort: 0x80070003). Then start again through Explorer, outside the app.
if (-not $Relaunched) {
  $probe = "Phosframe-probe-" + [guid]::NewGuid().ToString("N")
  New-Item -ItemType Directory (Join-Path $env:LOCALAPPDATA $probe) | Out-Null
  $redirected = Test-Path (Join-Path $env:LOCALAPPDATA "Packages\*\LocalCache\Local\$probe")
  Remove-Item (Join-Path $env:LOCALAPPDATA $probe)
  if ($redirected) {
    $cmd = Join-Path $env:TEMP "Phosframe_AdminTest.cmd"
    # -EncodedCommand keeps the .cmd ASCII although the path has an "ö"
    $inner = "& '" + $me.Replace("'", "''") + "' -Dist '" + $Dist.Replace("'", "''") + "' -Relaunched"
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($inner))
    Set-Content $cmd "@powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand $enc" -Encoding ascii
    Start-Process explorer.exe $cmd
    "Started again through Explorer (this terminal redirects %LOCALAPPDATA%)."
    exit
  }
}
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
  Start-Process powershell.exe -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -NoExit -File `"$me`" -Dist `"$Dist`" -Relaunched"
  exit
}
$root = Split-Path (Split-Path $me) -Parent
if (-not $Dist) { $Dist = Get-ChildItem (Join-Path $root "dist") -Directory | Where-Object { $_.Name -match '^\d+\.\d+\.\d+$' } | Sort-Object { [version]$_.Name } | Select-Object -Last 1 -ExpandProperty FullName }
$setup = Get-ChildItem $Dist -Filter "Phosframe_Setup.exe" | Select-Object -First 1 -ExpandProperty FullName
$report = Join-Path $env:TEMP "Phosframe_AdminTest.txt"
$fail = 0
function Check($name, $cond) { $l = if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ }; $l; Add-Content $report $l }
Set-Content $report "Phosframe admin test $(Get-Date)"
Remove-Item (Join-Path $env:TEMP "Phosframe_AdminTest.cmd") -ErrorAction SilentlyContinue
$env:PHOSFRAME_SETUP_TEST = "1"
$id = "PhosframeSetupTest"
$name = "Phosframe (setup test)"
$printer = "Phosframe Printer"
$dir = Join-Path $env:ProgramFiles $name

"Installing for all users (printer + OCR packs; the OCR download can take several minutes)..."
$p = Start-Process $setup -ArgumentList "--silent", "--per-machine", "--tasks", "assoc,printer,ocr", "--lang", "hu" -PassThru -Wait
Check "per-machine install exit code 0" ($p.ExitCode -eq 0)
Check "program in Program Files" (Test-Path (Join-Path $dir "Phosframe.exe"))
Check "Apps list entry (HKLM)" (Test-Path "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id")
Check "Start menu shortcut for all users" (Test-Path (Join-Path ([Environment]::GetFolderPath("CommonPrograms")) "$name.lnk"))
Check "file type for all users" (Test-Path "HKLM:\Software\Classes\.phosframetest")
$pr = Get-Printer -Name $printer -ErrorAction SilentlyContinue
Check "virtual printer installed" ($pr -ne $null)
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$sddl = (Get-Printer -Name $printer -Full -ErrorAction SilentlyContinue).PermissionSDDL
Check "only this user may print to it (1.2.1)" (($sddl -match [regex]::Escape(";;;$sid)")) -and ($sddl -notmatch ";;;WD\)"))
Check "installer refuses a non-empty folder (exit 6, 1.2.1)" ((Start-Process $setup -ArgumentList "--silent", "--per-user", "--dir", $env:TEMP -PassThru -Wait).ExitCode -eq 6)
foreach ($c in "hu-HU", "de-DE", "en-US") {
  $cap = Get-WindowsCapability -Online -Name "Language.OCR~~~$c~0.0.1.0"
  Check "OCR pack $c" ($cap.State -eq "Installed")
}
if ($pr) {
  $inbox = Join-Path $env:LOCALAPPDATA "Phosframe\PrintInbox"
  Remove-Item (Join-Path $inbox "print.pdf") -ErrorAction SilentlyContinue
  "Phosframe test print $(Get-Date)" | Out-Printer -Name $printer
  $seen = $false
  for ($i = 0; $i -lt 100 -and -not $seen; $i++) {
    Start-Sleep -Milliseconds 200
    # a running Phosframe picks the file up at once and renames it to job_*.pdf / turns it into a capture
    $seen = (Test-Path (Join-Path $inbox "print.pdf")) -or (Get-ChildItem $inbox -Filter "job_*.pdf" -ErrorAction SilentlyContinue)
  }
  Check "test print arrived in the inbox (PDF)" $seen
}

"Uninstalling the test installation..."
$p = Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "--uninstall", "--silent", "--purge" -PassThru -Wait
Start-Sleep 6
Check "uninstall exit code 0" ($p.ExitCode -eq 0)
Check "program folder removed" (-not (Test-Path $dir))
Check "HKLM entry removed" (-not (Test-Path "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id"))
Check "printer removed with the test installation" (-not (Get-Printer -Name $printer -ErrorAction SilentlyContinue))

# keep the printer for the normal Phosframe (printer capture)
$port = Join-Path $env:LOCALAPPDATA "Phosframe\PrintInbox\print.pdf"
New-Item -ItemType Directory -Force (Split-Path $port) | Out-Null
if (-not (Get-PrinterPort -Name $port -ErrorAction SilentlyContinue)) { Add-PrinterPort -Name $port }
Add-Printer -Name $printer -DriverName "Microsoft Print To PDF" -PortName $port
$sddl = "O:BAG:SYD:(A;;LCSWSDRCWDWO;;;BA)(A;OIIO;RPWPSDRCWDWO;;;BA)(A;;LCSWSDRCWDWO;;;SY)(A;OIIO;RPWPSDRCWDWO;;;SY)(A;;SWRC;;;$sid)(A;CIIO;RC;;;CO)(A;OIIO;RPWPSDRCWDWO;;;CO)"
Set-Printer -Name $printer -PermissionSDDL $sddl
Check "printer set up again for everyday use" ((Get-Printer -Name $printer -ErrorAction SilentlyContinue) -ne $null)
Remove-Item Env:PHOSFRAME_SETUP_TEST
""
if ($fail) { "$fail check(s) FAILED – report: $report" } else { "ALL CHECKS PASSED – report: $report" }
