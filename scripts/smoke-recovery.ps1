# Crash recovery: an open document is written to Data\recovery; after a crash the next start offers it;
# a normal exit removes it. Portable mode + separate instance.
param([string]$Exe = "$PSScriptRoot\..\target\release\phosframe.exe")
$ErrorActionPreference = "Stop"
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class RW { public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static IntPtr MainWindow(uint pid) { IntPtr f = IntPtr.Zero; EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid) { var c = new StringBuilder(64); GetClassNameW(h, c, 64); if (c.ToString() == "Window Class") { f = h; return false; } } return true; }, IntPtr.Zero); return f; } }
"@
. "$PSScriptRoot\smoke-guard.ps1"; $Exe = New-SmokeCopy $Exe; $dir = Split-Path $Exe -Parent
$data = Join-Path $dir "Data"; $flag = Join-Path $dir "portable.flag"; $log = Join-Path $dir "phosframe-recovery.log"
$hadFlag = $false # a fresh copy of its own (smoke-guard.ps1)
$rec = Join-Path $data "recovery\recovery.phosframe"
$fail = 0
function Check($name, $cond) { if ($cond) { "PASS  $name" } else { "FAIL  $name"; $script:fail++ } }
try {
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $data -Force | Out-Null; New-Item -ItemType File $flag -Force | Out-Null
  "language = `"en`"`nclose_to_tray = false`n" | Set-Content (Join-Path $data "settings.toml") -Encoding utf8
  $env:PHOSFRAME_INSTANCE = "-rectest"; $env:PHOSFRAME_LOG = $log; $env:PHOSFRAME_DEMO = "1"; $env:PHOSFRAME_PAGE = "editor"
  Remove-Item $log -ErrorAction SilentlyContinue
  $p = Start-Process $Exe -PassThru
  Start-Sleep 13
  Check "open document written to the recovery file" (Test-Path $rec)
  Stop-Process $p -Force   # simulated crash
  Start-Sleep 1
  Remove-Item Env:PHOSFRAME_DEMO
  $p = Start-Process $Exe -PassThru
  Start-Sleep 4
  Check "next start offers recovery" ((Get-Content $log) -match "recovery offered")
  [RW]::PostMessageW([RW]::MainWindow([uint32]$p.Id), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
  $p.WaitForExit(10000) | Out-Null
  Check "normal exit removes the recovery file" (-not (Test-Path $rec))
} finally {
  Get-Process phosframe -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$dir*" } | Stop-Process -Force -ErrorAction SilentlyContinue
  if (-not $hadFlag) { Remove-Item $flag -ErrorAction SilentlyContinue }
  Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; Remove-SmokeCopy $dir
  Remove-Item Env:PHOSFRAME_* -ErrorAction SilentlyContinue
}
if ($fail) { "$fail check(s) failed"; exit 1 } else { "all checks passed" }
