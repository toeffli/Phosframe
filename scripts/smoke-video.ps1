# Video recording end to end: region recording through the app (portable, separate instance), MP4 check.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"; $log = Join-Path $dir "phosframe-video.log"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
try {
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $data -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null
  # floating_panel: the compact bar is on and shows the recording state
  "language = `"en`"`nfloating_panel = true`n[video]`nsystem_audio = true`nclick_rings = true`nhighlight_cursor = true`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  Remove-Item $log -ErrorAction SilentlyContinue
  $env:PHOSFRAME_INSTANCE = "-vidtest"; $env:PHOSFRAME_LOG = $log; $env:PHOSFRAME_AUTOCAPTURE = "video"
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(60000)) { $p.Kill() }
  $l = @(Get-Content $log -ErrorAction SilentlyContinue)
  Check "recording started" ($l -match "recording started")
  Check "recording finished without error" (($l -match "video done") -and -not ($l -match "video error"))
  Check "compact bar shows the recording state, then the buttons again" (($l -match "^bar mode video") -and ($l -match "^bar mode buttons"))
  $mp4 = Get-ChildItem (Join-Path $data "Videos") -Filter *.mp4 -ErrorAction SilentlyContinue | Select-Object -First 1
  Check "MP4 written" ($mp4 -and $mp4.Length -gt 10000)
  Check "click-by-click text file next to the video" ($mp4 -and (Test-Path ([IO.Path]::ChangeExtension($mp4.FullName, ".txt"))))
  if ($mp4) {
    $b = [IO.File]::ReadAllBytes($mp4.FullName)
    $s = [Text.Encoding]::ASCII.GetString($b)
    Check "MP4 has video and audio tracks" ($s.Contains("vide") -and $s.Contains("soun"))
    "INFO  $($mp4.Name) $([math]::Round($mp4.Length / 1KB)) KB"
    # video editor: open the recording, export with a caption and a zoom key through the app
    $sample = Join-Path $dir "sample.mp4"
    $exp = Join-Path $dir "edited.mp4"
    Copy-Item $mp4.FullName $sample
    Remove-Item $log -ErrorAction SilentlyContinue
    $env:PHOSFRAME_AUTOCAPTURE = "vid-export"; $env:PHOSFRAME_VIDEO = $sample; $env:PHOSFRAME_VIDEO_OUT = $exp
    $p = Start-Process $Exe -PassThru
    if (-not $p.WaitForExit(90000)) { $p.Kill() }
    $l = @(Get-Content $log -ErrorAction SilentlyContinue)
    Check "video editor export finished" ($l -match "export done")
    Check "edited MP4 written" ((Test-Path $exp) -and ((Get-Item $exp).Length -gt 10000))
  }
} finally {
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
