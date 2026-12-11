# Smoke test of the process shell: single instance, close-to-tray, re-activation, memory, idle CPU.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\smoke-shell.ps1 [-Exe target\release\phosframe.exe]
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public class SmokeWin {
  public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string klass, string name);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static IntPtr MainWindow(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid) { var c = new StringBuilder(64); GetClassNameW(h, c, 64); var t = new StringBuilder(160); GetWindowTextW(h,t,t.Capacity); if (c.ToString() == "Window Class" && t.ToString() == "Phosframe") { found = h; return false; } }
      return true; }, IntPtr.Zero);
    return found;
  }
}
"@
# an instance name of its own: never interfere with a Phosframe the user is running, nor with another
# test or audit run at the same time (a second "-audit" start handed over to that one and showed no window)
if (-not $env:PHOSFRAME_INSTANCE) { $env:PHOSFRAME_INSTANCE = "-shelltest" }
# portable mode: never touch the user's settings
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"
New-Item -ItemType Directory $data -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null
"language = `"en`"`n[hotkeys]`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
$env:PHOSFRAME_LOG = Join-Path $data "smoke.log"
$fail = 0
# waits (up to 15 s) until the test log has the pattern at least $n times
function LogHas($pattern, $n = 1) {
  for ($i = 0; $i -lt 30; $i++) {
    $t = Get-Content $env:PHOSFRAME_LOG -Raw -ErrorAction SilentlyContinue
    if ($t -and ([regex]::Matches($t, $pattern)).Count -ge $n) { return $true }
    Start-Sleep -Milliseconds 500
  }
  $false
}
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
function LogCount($pattern) {
  $t = Get-Content $env:PHOSFRAME_LOG -Raw -ErrorAction SilentlyContinue
  if ($t) { ([regex]::Matches($t, $pattern)).Count } else { 0 }
}
# polls (up to $secs) until the window's visibility is $want
function WaitVisible($want, $secs = 5) {
  for ($i = 0; $i -lt $secs * 5; $i++) { if ([SmokeWin]::IsWindowVisible($h) -eq $want) { return $true }; Start-Sleep -Milliseconds 200 }
  $false
}

$p = Start-Process $Exe -PassThru
try {
# on a busy machine the first window can take several seconds (GPU set-up): wait for it, up to 30 s;
# every later check needs this handle, a zero one would let "hidden" checks pass by mistake
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 150 -and -not ($h -ne [IntPtr]::Zero -and [SmokeWin]::IsWindowVisible($h)); $i++) {
  Start-Sleep -Milliseconds 200; $h = [SmokeWin]::MainWindow([uint32]$p.Id)
}
Check "main window visible after start" ($h -ne [IntPtr]::Zero -and [SmokeWin]::IsWindowVisible($h))
"INFO  {0:o} PID={1} HWND={2}" -f [DateTime]::UtcNow,$p.Id,$h
if ($h -eq [IntPtr]::Zero) { "no main window"; exit 1 }
Start-Sleep 1   # the taskbar button and jump list follow the first frames

# 1.8: taskbar thumbnail buttons, jump list, --action and thumb button clicks
if ([SmokeWin]::FindWindowW("Shell_TrayWnd",$null) -eq [IntPtr]::Zero) {
  "BLOCKED no Explorer taskbar on this desktop; PID=$($p.Id) HWND=$h"
  exit 2
}
Check "taskbar thumbnail buttons added (5)" (LogHas "taskbar buttons 5")
Check "jump list written (7 tasks)" (LogHas "jump list 7")

$second = Start-Process $Exe -PassThru
Check "second instance exits immediately" ($second.WaitForExit(5000))

[SmokeWin]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null   # WM_CLOSE
$hidden = WaitVisible $false
Check "WM_CLOSE keeps process alive (close to tray)" (-not $p.HasExited)
Check "WM_CLOSE hides the window" $hidden
Start-Sleep 1   # let the close settle before the next start

$wake = Start-Process $Exe -PassThru
if (-not $wake.WaitForExit(10000)) { $wake.Kill(); throw "secondary activation timed out" }
Check "second launch brings the hidden window back" (WaitVisible $true)

Start-Sleep 8
$pw = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate / 1MB
# idle CPU: three 4 s samples with the real elapsed time; a repaint loop shows in every sample,
# a one-off (a Windows message, the taskbar re-adding its buttons) only in one
$samples = foreach ($k in 1..3) {
  $p.Refresh(); $c1 = $p.TotalProcessorTime.TotalMilliseconds; $sw = [Diagnostics.Stopwatch]::StartNew()
  Start-Sleep 4; $p.Refresh()
  ($p.TotalProcessorTime.TotalMilliseconds - $c1) / $sw.Elapsed.TotalMilliseconds * 100 / [Environment]::ProcessorCount
}
$cpu = ($samples | Measure-Object -Average).Average
"INFO  private working set {0:N0} MB, idle CPU samples {1} %" -f $pw, (($samples | % { "{0:N2}" -f $_ }) -join " / ")
Check "private working set < 120 MB" ($pw -lt 120)
Check "idle CPU < 0.5 %" ($cpu -lt 0.5)
$wantAction = (LogCount "bar action fullscreen") + 1
$wantDone = (LogCount "capture-ok") + 1
$action = Start-Process $Exe -ArgumentList "--action", "fullscreen" -PassThru
if (-not $action.WaitForExit(10000)) { $action.Kill(); throw "action launch timed out" }
Check "jump list task completed" ((LogHas "bar action fullscreen" $wantAction) -and (LogHas "capture-ok" $wantDone))

function Thumb($index, $pattern) {
  $expected = (LogCount $pattern) + 1
  "INFO  {0:o} HWND={1} thumbnail={2} expected={3} count={4}" -f [DateTime]::UtcNow,$h,$index,$pattern,$expected
  if (-not [SmokeWin]::PostMessageW($h, 0x111, [IntPtr](0x18000000 + 4100 + $index), [IntPtr]::Zero)) { return $false }
  return (LogHas $pattern $expected)
}
Check "thumbnail button click finishes its capture" (Thumb 1 "capture-ok")
Check "taskbar button shows a dot while recording" (Thumb 4 "taskbar overlay [12]")
Check "dot removed after recording" (Thumb 4 "taskbar overlay 0")
} finally {
  if ($fail -and (Test-Path $env:PHOSFRAME_LOG)) { Get-Content $env:PHOSFRAME_LOG }
  if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
  if ($second -and -not $second.HasExited) { $second.Kill(); $second.WaitForExit() }
  Remove-SmokeCopy $dir
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
