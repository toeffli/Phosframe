# Installer end to end with a separate test identity (PHOSFRAME_SETUP_TEST=1: "Phosframe (setup test)",
# own registry keys, own file extensions), so a real Phosframe installation is never touched.
# Per-user only (no admin): silent install → upgrade while the program runs → uninstall keeping data →
# install → uninstall with --purge. Everything it creates is removed again (also on failure).
param([string]$Dist = "")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Dist) { $Dist = Get-ChildItem (Join-Path $root "dist") -Directory | Where-Object { $_.Name -match '^\d+\.\d+\.\d+$' } | Sort-Object { [version]$_.Name } | Select-Object -Last 1 -ExpandProperty FullName }
$setup = Get-ChildItem $Dist -Filter "Phosframe*_Setup.exe" | Select-Object -First 1 -ExpandProperty FullName
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
$env:PHOSFRAME_INSTANCE = "-setuptest"   # its own name, as the other smoke tests
$env:PHOSFRAME_SETUP_TEST = "1"
$id = "PhosframeSetupTest"
$name = "Phosframe (setup test)"
$exeName = "Phosframe.exe"
$dir = Join-Path $env:TEMP "sl-setup-test\$name"
$uninstKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id"
$startLnk = Join-Path ([Environment]::GetFolderPath("Programs")) "$name.lnk"
$deskLnk = Join-Path ([Environment]::GetFolderPath("Desktop")) "$name.lnk"
$dataRoam = Join-Path $env:APPDATA $id
$dataLocal = Join-Path $env:LOCALAPPDATA $id

function Invoke-Exe($exe, [string[]]$a, $timeout = 120) {
  $p = Start-Process $exe -ArgumentList $a -PassThru
  if (-not $p.WaitForExit($timeout * 1000)) { $p.Kill(); return -1 }
  return $p.ExitCode
}
function Remove-Everything {
  Remove-Item $uninstKey -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item "HKCU:\Software\Classes\SystemFileAssociations\image\shell\$id.Edit" -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item "HKCU:\Software\Classes\.phosframetest", "HKCU:\Software\Classes\.phosguidetest", "HKCU:\Software\Classes\$id.Project", "HKCU:\Software\Classes\$id.Guide" -Recurse -Force -ErrorAction SilentlyContinue
  Remove-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name $id -ErrorAction SilentlyContinue
  Remove-Item $startLnk, $deskLnk -Force -ErrorAction SilentlyContinue
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($dir, [StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force -ErrorAction SilentlyContinue
  Remove-Item (Split-Path $dir) -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $dataRoam, $dataLocal -Recurse -Force -ErrorAction SilentlyContinue
}

try {
  Remove-Everything
  "INFO  setup: $setup"
  # 1. silent per-user install
  $code = Invoke-Exe $setup @("--silent", "--per-user", "--dir", "`"$dir`"", "--tasks", "assoc,desktop,autostart", "--lang", "hu")
  Check "silent install exit code 0" ($code -eq 0)
  # a folder with other files in it is never taken over (it would be replaced): exit code 6, files kept
  $foreign = Join-Path $env:TEMP "sl-foreign-$PID"
  New-Item -ItemType Directory -Force $foreign | Out-Null
  Set-Content (Join-Path $foreign "mine.txt") "keep"
  $code6 = Invoke-Exe $setup @("--silent", "--per-user", "--dir", "`"$foreign`"", "--lang", "hu")
  Check "non-empty foreign folder refused (exit 6), its files kept" (($code6 -eq 6) -and (Test-Path (Join-Path $foreign "mine.txt")) -and -not (Test-Path (Join-Path $foreign "install.json")))
  Remove-Item $foreign -Recurse -Force -ErrorAction SilentlyContinue
  Set-Content (Join-Path $dir "my-notes.txt") "keep"
  Check "program installed" (Test-Path (Join-Path $dir $exeName))
  Check "uninstaller + record written" ((Test-Path (Join-Path $dir "uninstall.exe")) -and (Test-Path (Join-Path $dir "install.json")))
  Check "licences shipped" (Test-Path (Join-Path $dir "THIRD-PARTY-LICENSES.txt"))
  $k = Get-ItemProperty $uninstKey -ErrorAction SilentlyContinue
  Check "Apps list entry" ($k -and $k.DisplayName -eq $name -and $k.QuietUninstallString -match "--silent" -and $k.EstimatedSize -gt 1000)
  Check "Start menu shortcut" (Test-Path $startLnk)
  Check "desktop shortcut" (Test-Path $deskLnk)
  Check "file type .phosframetest" ((Get-ItemProperty "HKCU:\Software\Classes\.phosframetest" -ErrorAction SilentlyContinue).'(default)' -eq "$id.Project")
  $cmd = (Get-ItemProperty "HKCU:\Software\Classes\$id.Project\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
  Check "open command points to the program" ($cmd -like "*$exeName*%1*")
  Check "Explorer 'Edit with' verb for pictures" ((Get-ItemProperty "HKCU:\Software\Classes\SystemFileAssociations\image\shell\$id.Edit\command" -ErrorAction SilentlyContinue).'(default)' -like "*%1*")
  Check "autostart with --tray" ((Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).$id -like "*--tray")
  $sig = (Get-Item (Join-Path $dir $exeName)).VersionInfo
  Check "version resource" ($sig.ProductName -eq "Phosframe" -and $sig.ProductVersion)

  # 2. upgrade while the program runs (portable + own instance name: it never touches real data)
  New-Item -ItemType File (Join-Path $dir "portable.flag") -Force | Out-Null
  $app = Start-Process (Join-Path $dir $exeName) -PassThru
  Start-Sleep 4
  Check "installed program starts" (-not $app.HasExited)
  New-Item -ItemType Directory $dataRoam -Force | Out-Null
  "user=1" | Set-Content (Join-Path $dataRoam "settings.toml")
  # folders of the user next to the installation, named like the old fixed staging names (audit 1.2.1)
  foreach ($sib in "$dir.old", "$dir.new") { New-Item -ItemType Directory -Force $sib | Out-Null; Set-Content (Join-Path $sib "backup.txt") "keep" }
  $code = Invoke-Exe $setup @("--silent", "--per-user", "--dir", "`"$dir`"", "--tasks", "assoc", "--lang", "hu")
  Check "upgrade exit code 0" ($code -eq 0)
  Check "running program was asked to quit" ($app.HasExited -or $app.WaitForExit(3000))
  Check "upgrade replaced the folder (portable.flag gone)" (-not (Test-Path (Join-Path $dir "portable.flag")))
  Check "user's own file kept on upgrade" (Test-Path (Join-Path $dir "my-notes.txt"))
  Check "user data kept on upgrade" (Test-Path (Join-Path $dataRoam "settings.toml"))
  Check "user's folders <name>.old / <name>.new untouched" ((Test-Path (Join-Path "$dir.old" "backup.txt")) -and (Test-Path (Join-Path "$dir.new" "backup.txt")))
  Check "no leftover staging folders" (-not (Get-ChildItem (Split-Path $dir) -Directory | Where-Object { $_.Name -match '\.(new|old)-[0-9a-f]+$' }))
  Remove-Item "$dir.old", "$dir.new" -Recurse -Force -ErrorAction SilentlyContinue
  Check "desktop shortcut removed when no longer chosen" (-not (Test-Path $deskLnk))
  Check "autostart removed when no longer chosen" (-not (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).$id)
  Check "file types kept (still chosen)" (Test-Path "HKCU:\Software\Classes\.phosframetest")

  # 3. silent uninstall, keeping data
  $code = Invoke-Exe (Join-Path $dir "uninstall.exe") @("--uninstall", "--silent")
  Check "uninstall exit code 0" ($code -eq 0)
  Start-Sleep 6
  Check "program files removed, the user's own file kept" ((-not (Test-Path (Join-Path $dir $exeName))) -and (-not (Test-Path (Join-Path $dir "i18n"))) -and (Test-Path (Join-Path $dir "my-notes.txt")))
  Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  Check "Apps list entry removed" (-not (Test-Path $uninstKey))
  Check "shortcuts removed" (-not (Test-Path $startLnk) -and -not (Test-Path $deskLnk))
  Check "'Edit with' verb removed" (-not (Test-Path "HKCU:\Software\Classes\SystemFileAssociations\image\shell\$id.Edit"))
  Check "file types removed" (-not (Test-Path "HKCU:\Software\Classes\.phosframetest") -and -not (Test-Path "HKCU:\Software\Classes\$id.Project"))
  Check "user data kept" (Test-Path (Join-Path $dataRoam "settings.toml"))

  # 4. install again, uninstall with --purge
  $code = Invoke-Exe $setup @("--silent", "--per-user", "--dir", "`"$dir`"", "--tasks", "none")
  Check "reinstall exit code 0" ($code -eq 0)
  $code = Invoke-Exe (Join-Path $dir "uninstall.exe") @("--uninstall", "--silent", "--purge")
  Start-Sleep 6
  Check "purge uninstall exit code 0" ($code -eq 0)
  Check "user data purged" (-not (Test-Path $dataRoam))
  Check "nothing left behind" (-not (Test-Path $dir) -and -not (Test-Path $uninstKey))

  # 5. damaged installer is refused
  $bad = Join-Path $env:TEMP "sl-setup-damaged.exe"
  $bytes = [IO.File]::ReadAllBytes($setup)
  $i = [int]($bytes.Length * 0.8); $bytes[$i] = $bytes[$i] -bxor 0xFF
  [IO.File]::WriteAllBytes($bad, $bytes)
  $code = Invoke-Exe $bad @("--silent", "--per-user", "--dir", "`"$dir`"")
  Check "damaged payload rejected (exit 5)" ($code -eq 5 -and -not (Test-Path $dir))
  Remove-Item $bad -ErrorAction SilentlyContinue

  # 6. portable ZIP
  $zip = Get-ChildItem $Dist -Filter "*Portable*.zip" | Select-Object -First 1
  $px = Join-Path $env:TEMP "sl-portable-test"
  Remove-Item $px -Recurse -Force -ErrorAction SilentlyContinue
  Expand-Archive $zip.FullName $px
  $pdir = Get-ChildItem $px -Directory | Select-Object -First 1
  Check "portable ZIP has program + portable.flag" ((Test-Path (Join-Path $pdir.FullName $exeName)) -and (Test-Path (Join-Path $pdir.FullName "portable.flag")))
  Remove-Item $px -Recurse -Force -ErrorAction SilentlyContinue
} finally {
  Remove-Everything
  Remove-Item Env:PHOSFRAME_SETUP_TEST, Env:PHOSFRAME_INSTANCE -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
