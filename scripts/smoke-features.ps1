# Extra features: clipboard → editor, colour picker, file-name / folder templates.
# Portable mode + separate instance name; the test injects a private image into the clipboard import path.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"
$flag = Join-Path $dir "portable.flag"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$log = Join-Path $dir "phosframe-features-test.log"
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
  return @(Get-Content $log -Encoding utf8 -ErrorAction SilentlyContinue)
}

New-Item -ItemType File $flag -Force | Out-Null
$env:PHOSFRAME_INSTANCE = "-featuretest"
$env:PHOSFRAME_LOG = $log
try {
  $base = "language = `"en`"`n"
  $l = Run "clipboard" $base
  Check "clipboard picture opened in the editor" ($l -match "clipboard open true doc=64x48")

  $l = Run "color-pick" $base
  Check "colour picker produced a colour code" ($l -match "color picked #[0-9A-F]{6}")
  Check "colour kept in the history" ($l -match "color picked #[0-9A-F]{6} \(history 1\)")
  $tpl = "language = `"en`"`n[capture]`nauto_save = true`n[features]`nname_template = `"{kind}_{counter}`"`nfolder_template = `"{year}`"`n"
  $l = Run "fullscreen" $tpl
  Start-Sleep 1
  $year = (Get-Date).Year
  $saved = Get-ChildItem (Join-Path $data "Captures\$year") -Filter "*.png" -ErrorAction SilentlyContinue
  Check "file name and folder from the templates" ($saved -and $saved[0].Name -match '^.+_00\d\.png$')
  if ($saved) { "INFO  $($saved[0].FullName.Substring($data.Length))" }
  $l = Run "fullscreen" "language = `"en`"`n[capture]`nauto_save = false`npin_after = true`n"
  Check "after-capture action: pinned to the screen" ($l -match "pinned 1")
  $l = Run "bar-demo" $base
  Check "compact bar: main window folds into the bar and back" (($l -match "^compact bar on") -and ($l -match "main_hidden=true") -and ($l -match "^compact bar off"))
  Check "compact bar is kept out of captures" ($l -match "bar excluded from capture")
  Check "compact bar snaps to the screen edge and remembers its place" ($l -match "bar demo: snapped=true saved=1")
  Check "compact bar: another profile changes the buttons, the last capture is shown" ($l -match "bar demo: profile \d+ buttons changed=true last_shot=true")
  $l = Run "pin-through" $base
  $probe = $l | Where-Object { $_ -match "^pin probe" } | Select-Object -First 1
  "INFO  $probe"
  Check "click-through pin: a click at its centre reaches the window below" (($l -match "click-through true") -and $probe -and ($probe -notmatch 'Phosframe pin'))

  # manual made of two guides (chapters, contents, warning block) exported in every format, in all 3 languages
  foreach ($lang in "hu", "en", "de") {
    $out = Join-Path $env:TEMP "phosframe-guide-$lang"
    Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory $out | Out-Null
    Remove-Item $log -ErrorAction SilentlyContinue
    $env:PHOSFRAME_DEMO = "manual"; $env:PHOSFRAME_LANG = $lang; $env:PHOSFRAME_PAGE = "steps"
    $env:PHOSFRAME_GUIDE_EXPORT = $out; $env:PHOSFRAME_SHOT = Join-Path $out "page.png"
    Remove-Item Env:PHOSFRAME_AUTOCAPTURE -ErrorAction SilentlyContinue
    $p = Start-Process $Exe -PassThru
    if (-not $p.WaitForExit(60000)) { $p.Kill() }
    $l = @(Get-Content $log -Encoding utf8 -ErrorAction SilentlyContinue)
    foreach ($ext in "pdf", "docx", "html", "md", "pptx", "txt", "gif", "mp4") {
      Check "$lang manual export $ext" (($l -match "^guide $ext Ok") -and (Test-Path (Join-Path $out "guide.$ext")))
    }
    $md = Get-Content (Join-Path $out "guide.md") -Encoding utf8 -Raw
    $warn = @{ hu = "Figyelem"; en = "Warning"; de = "Achtung" }[$lang]
    Check "$lang chapters and $warn block in the text" (($md -match "## 2\. ") -and ($md -match "\*\*${warn}:\*\*"))
    Remove-Item Env:PHOSFRAME_DEMO, Env:PHOSFRAME_LANG, Env:PHOSFRAME_PAGE, Env:PHOSFRAME_GUIDE_EXPORT, Env:PHOSFRAME_SHOT -ErrorAction SilentlyContinue
    Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
  }
} finally {
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
