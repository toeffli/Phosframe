# Reproducible release build: checks, release binaries, licence inventory, installer, portable ZIP,
# optional code signing, SHA-256 sums.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1 [-SkipChecks]
# Signing (optional), signtool.exe from the Windows SDK:
#  - SIGN_THUMBPRINT: a certificate in the CurrentUser\My store (the key need not be exportable), preferred;
#    .signing\thumbprint.txt from scripts\new-signing-cert.ps1 is used when nothing else is set;
#  - SIGN_CERT (.pfx) + SIGN_PASS: for build machines only (the password shows in the process list).
# Every signature gets an RFC 3161 timestamp (SIGN_TSA, default http://timestamp.digicert.com); without
# one the build stops, unless SIGN_ALLOW_NO_TIMESTAMP=1.
param([switch]$SkipChecks)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
$localThumb = Join-Path $root ".signing\thumbprint.txt"
if (-not $env:SIGN_THUMBPRINT -and -not $env:SIGN_CERT -and (Test-Path $localThumb)) {
  $env:SIGN_THUMBPRINT = (Get-Content $localThumb -Raw).Trim()
}
if (Test-Path (Join-Path $root ".signing\pass.txt")) {
  Write-Warning ".signing\pass.txt found: run scripts\new-signing-cert.ps1 once to replace the exportable key"
}
function Invoke-Signing($file) {
  if (-not $env:SIGN_THUMBPRINT -and -not $env:SIGN_CERT) { return }
  $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
  if (-not $signtool) { throw "signing is set up but signtool.exe was not found" }
  $tsa = if ($env:SIGN_TSA) { $env:SIGN_TSA } else { "http://timestamp.digicert.com" }
  $key = if ($env:SIGN_THUMBPRINT) { @("/sha1", $env:SIGN_THUMBPRINT, "/s", "My") } else { @("/f", $env:SIGN_CERT, "/p", $env:SIGN_PASS) }
  for ($try = 1; $try -le 3; $try++) {
    & $signtool.FullName sign /fd SHA256 @key /tr $tsa /td SHA256 $file
    if (-not $LASTEXITCODE) { return }
    Start-Sleep 3
  }
  if ($env:SIGN_ALLOW_NO_TIMESTAMP -ne "1") { throw "signing with a timestamp failed (offline?): $file. Set SIGN_ALLOW_NO_TIMESTAMP=1 to sign without one." }
  Write-Warning "timestamp server unreachable: signing WITHOUT a timestamp (SIGN_ALLOW_NO_TIMESTAMP=1)"
  & $signtool.FullName sign /fd SHA256 @key $file
  if ($LASTEXITCODE) { throw "signing failed: $file" }
}
# no machine-specific paths (user name, cargo folder) in the binaries: same input → same bytes
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
$remap = "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$cargoHome=cargo','--remap-path-prefix=$root=phosframe']"
try {
  if (-not $SkipChecks) {
    cargo fmt --all -- --check
    if ($LASTEXITCODE) { throw "formatting differs from rustfmt (run cargo fmt --all)" }
    cargo test --release --workspace --locked --config $remap
    if ($LASTEXITCODE) { throw "tests failed" }
    cargo clippy --release --workspace --all-targets --locked --config $remap -- -D warnings
    if ($LASTEXITCODE) { throw "clippy failed" }
  }
  cargo build --release --workspace --locked --config $remap
  if ($LASTEXITCODE) { throw "build failed" }

  $version = (Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
  $exeName = "Phosframe.exe"
  # one folder per version: a running older build never blocks a new one
  $dist = Join-Path $root "dist\$version"
  Remove-Item $dist -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $dist | Out-Null

  # 1. licence inventory (fails on a licence that is not allowed)
  & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "licenses.ps1") -OutDir (Join-Path $root "target")
  if ($LASTEXITCODE) { throw "licence check failed" }

  # 2. payload: what gets installed
  $payload = Join-Path $root "target\payload"
  Remove-Item $payload -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $payload | Out-Null
  Copy-Item (Join-Path $root "target\release\phosframe.exe") (Join-Path $payload $exeName)
  Invoke-Signing (Join-Path $payload $exeName)
  Copy-Item (Join-Path $root "i18n") (Join-Path $payload "i18n") -Recurse
  Get-ChildItem (Join-Path $payload "i18n") -Recurse -Filter setup.ftl | Remove-Item   # embedded in the setup
  Copy-Item (Join-Path $root "LICENSE-MIT"), (Join-Path $root "LICENSE-APACHE"), (Join-Path $root "target\THIRD-PARTY-LICENSES.txt") $payload
  New-Item -ItemType Directory (Join-Path $payload "docs") | Out-Null
  Copy-Item (Join-Path $root "docs\user-guide-hu.md"), (Join-Path $root "docs\user-guide-en.md"), (Join-Path $root "docs\user-guide-de.md") (Join-Path $payload "docs") -ErrorAction SilentlyContinue
  Copy-Item (Join-Path $root "CHANGELOG.md") (Join-Path $payload "docs")
  # the uninstaller: the setup program without payload, signed on its own
  Copy-Item (Join-Path $root "target\release\phosframe-setup.exe") (Join-Path $payload "uninstall.exe")
  Invoke-Signing (Join-Path $payload "uninstall.exe")

  # 3. installer = setup executable + payload (fixed timestamps: same input → same bytes)
  $setupName = "Phosframe_Setup.exe"
  $setup = Join-Path $dist $setupName
  $p = Start-Process (Join-Path $root "target\release\phosframe-setup.exe") -ArgumentList "--pack", "`"$payload`"", "`"$setup`"" -Wait -PassThru
  if ($p.ExitCode -ne 0 -or -not (Test-Path $setup)) { throw "packing the installer failed ($($p.ExitCode))" }
  Invoke-Signing $setup

  # 4. portable: the same files + portable.flag (all data stays in .\Data)
  $portable = Join-Path $root "target\portable\Phosframe"
  Remove-Item (Split-Path $portable) -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory $portable | Out-Null
  Copy-Item "$payload\*" $portable -Recurse
  Remove-Item (Join-Path $portable "uninstall.exe")   # nothing to uninstall in the portable version
  New-Item -ItemType File (Join-Path $portable "portable.flag") | Out-Null
  $zip = Join-Path $dist "Phosframe_Portable_x64_$version.zip"
  # reproducible ZIP: entries sorted, fixed time stamps (Compress-Archive stores the file times)
  Add-Type -AssemblyName System.IO.Compression
  $fs = [IO.File]::Create($zip)
  $za = New-Object IO.Compression.ZipArchive($fs, [IO.Compression.ZipArchiveMode]::Create)
  $base = Split-Path $portable
  Get-ChildItem $portable -Recurse -File | Sort-Object FullName | ForEach-Object {
    $rel = $_.FullName.Substring($base.Length + 1).Replace('\', '/')
    $entry = $za.CreateEntry($rel, [IO.Compression.CompressionLevel]::Optimal)
    $entry.LastWriteTime = [DateTimeOffset]::new(2026, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
    $in = [IO.File]::OpenRead($_.FullName); $out = $entry.Open()
    $in.CopyTo($out); $out.Dispose(); $in.Dispose()
  }
  $za.Dispose(); $fs.Dispose()

  # 5. the bare program too (for quick tests), and checksums
  Copy-Item (Join-Path $payload $exeName) (Join-Path $dist $exeName)
  Get-ChildItem $dist -File | Where-Object Name -ne "SHA256SUMS.txt" | ForEach-Object {
    "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
  } | Set-Content (Join-Path $dist "SHA256SUMS.txt") -Encoding utf8
  Get-ChildItem $dist -File | ForEach-Object { "{0,-40} {1,8:N1} MB" -f $_.Name, ($_.Length / 1MB) }
  "dist ready: $dist"
} finally { Pop-Location }
