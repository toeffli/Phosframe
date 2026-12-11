# Third-party licence inventory of everything that ends up in Phosframe.exe / Phosframe_Setup.exe.
# Writes docs\licenses.md (table) and <OutDir>\THIRD-PARTY-LICENSES.txt (full licence texts) and fails
# on licences that are not on the allow list. Offline: reads the local cargo registry only.
param([string]$OutDir = "$PSScriptRoot\..\target")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$allowed = @("MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0", "MPL-2.0", "CC0-1.0", "BSL-1.0",
             "0BSD", "Unlicense", "MIT-0", "OFL-1.1", "Ubuntu-font-1.0")

$lines = & cargo tree -e normal,build --prefix none --format "{p}|{l}|{r}" -p phosframe-app -p phosframe-setup --target x86_64-pc-windows-msvc --locked
if ($LASTEXITCODE) { throw "cargo tree failed" }
$crates = @{}
foreach ($l in $lines) {
  if (-not $l -or $l -match '\(\*\)') { continue }
  $parts = $l.Split('|')
  if ($parts[0] -notmatch '^(\S+) v(\S+)') { continue }
  $name = $Matches[1]; $ver = $Matches[2]
  if ($name -like "phosframe*") { continue }
  $crates["$name $ver"] = [pscustomobject]@{ Name = $name; Version = $ver; License = $parts[1].Trim(); Repo = $parts[2].Trim() }
}
$list = $crates.Values | Sort-Object Name, Version

# every licence expression must be satisfiable with allowed licences (OR: one suffices, AND: all)
$bad = @()
foreach ($c in $list) {
  $expr = $c.License -replace '/', ' OR ' -replace '[()]', ''
  $ok = $false
  foreach ($alt in ($expr -split ' OR ')) {
    $all = ($alt -split ' AND ') | ForEach-Object { $_.Trim() }
    if (($all | Where-Object { $allowed -notcontains $_ }).Count -eq 0) { $ok = $true }
  }
  if (-not $ok) { $bad += "$($c.Name) $($c.Version): $($c.License)" }
}

$registry = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src" -Directory | Select-Object -First 1
$md = New-Object Text.StringBuilder
[void]$md.AppendLine("# Harmadik féltől származó összetevők és licencek")
[void]$md.AppendLine("")
[void]$md.AppendLine("Generálva: ``scripts\licenses.ps1`` (a Phosframe.exe és a Phosframe_Setup.exe Windows-os függőségei, ``cargo tree`` alapján). Összesen: $($list.Count) csomag. A teljes licencszövegeket a telepítési mappa ``THIRD-PARTY-LICENSES.txt`` fájlja tartalmazza.")
[void]$md.AppendLine("")
[void]$md.AppendLine("Engedélyezett licencek: $($allowed -join ', '). Kettős licencnél (pl. ``Apache-2.0 OR GPL-2.0-only``) a megengedő változatot használjuk.")
[void]$md.AppendLine("")
$byLic = $list | Group-Object License | Sort-Object Count -Descending
[void]$md.AppendLine("| Licenc | Csomagok |")
[void]$md.AppendLine("|---|---|")
foreach ($g in $byLic) { [void]$md.AppendLine("| $($g.Name) | $($g.Count) |") }
[void]$md.AppendLine("")
[void]$md.AppendLine("| Csomag | Verzió | Licenc | Forrás |")
[void]$md.AppendLine("|---|---|---|---|")
$txt = New-Object Text.StringBuilder
[void]$txt.AppendLine("Phosframe – third-party software licences")
[void]$txt.AppendLine("========================================")
[void]$txt.AppendLine("")
$missing = @()
foreach ($c in $list) {
  [void]$md.AppendLine("| $($c.Name) | $($c.Version) | $($c.License) | $($c.Repo) |")
  [void]$txt.AppendLine("------------------------------------------------------------------------------")
  [void]$txt.AppendLine("$($c.Name) $($c.Version) – $($c.License)")
  if ($c.Repo) { [void]$txt.AppendLine($c.Repo) }
  [void]$txt.AppendLine("")
  $dir = Join-Path $registry.FullName "$($c.Name)-$($c.Version)"
  $files = @(Get-ChildItem $dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' })
  if ($files.Count -eq 0) { $missing += "$($c.Name) $($c.Version)"; [void]$txt.AppendLine("(licence: $($c.License); no licence file shipped in the crate package)") }
  foreach ($f in $files) {
    [void]$txt.AppendLine("[$($f.Name)]")
    [void]$txt.AppendLine((Get-Content $f.FullName -Raw -Encoding utf8))
  }
  [void]$txt.AppendLine("")
}
# crates that ship no licence file: the standard texts of their licences
[void]$txt.AppendLine("==============================================================================")
[void]$txt.AppendLine("Standard licence texts for the packages above that ship no licence file")
[void]$txt.AppendLine("")
[void]$txt.AppendLine("[Apache-2.0]")
[void]$txt.AppendLine((Get-Content (Join-Path $root "LICENSE-APACHE") -Raw -Encoding utf8))
[void]$txt.AppendLine("[MIT] (copyright holder: the respective package authors)")
[void]$txt.AppendLine(((Get-Content (Join-Path $root "LICENSE-MIT") -Raw -Encoding utf8) -replace 'Copyright \(c\) 2026 Phosframe contributors', 'Copyright (c) the package authors'))
New-Item -ItemType Directory -Force $OutDir | Out-Null
[IO.File]::WriteAllText((Join-Path $root "docs\licenses.md"), $md.ToString(), (New-Object Text.UTF8Encoding $false))
[IO.File]::WriteAllText((Join-Path $OutDir "THIRD-PARTY-LICENSES.txt"), $txt.ToString(), (New-Object Text.UTF8Encoding $false))
"crates: $($list.Count), without licence file: $($missing.Count)"
if ($bad.Count) { $bad | ForEach-Object { "NOT ALLOWED: $_" }; exit 1 }
"licences OK"
