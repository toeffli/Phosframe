# Shared by the smoke tests. They wipe the "Data" folder next to the program and use portable.flag,
# so they never run the program where it was given: New-SmokeCopy copies it (with its i18n and docs folders,
# if present) into a new, empty folder of its own in %TEMP%, and the test works only there. A real
# portable Phosframe next to the given program, its Data and portable.flag are never touched.
# Remove-SmokeCopy deletes that folder again, and only a folder New-SmokeCopy made.
function New-SmokeCopy([string]$Exe) {
  $src = Resolve-Path $Exe -ErrorAction Stop
  $dir = Join-Path $env:TEMP ("phosframe-smoke-" + [guid]::NewGuid().ToString("N"))
  New-Item -ItemType Directory $dir | Out-Null
  Copy-Item $src $dir
  foreach ($sub in "i18n", "docs") {
    $from = Join-Path (Split-Path $src -Parent) $sub
    if (Test-Path $from -PathType Container) { Copy-Item $from $dir -Recurse }
  }
  return (Join-Path $dir (Split-Path $src -Leaf))
}

function Remove-SmokeCopy([string]$Dir) {
  if ((Split-Path $Dir -Leaf) -notlike "phosframe-smoke-*" -or (Split-Path $Dir -Parent) -ne $env:TEMP.TrimEnd("\")) { return }
  # the program may still be closing: a few tries
  for ($i = 0; $i -lt 10 -and (Test-Path $Dir); $i++) {
    Remove-Item $Dir -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path $Dir) { Start-Sleep -Milliseconds 500 }
  }
}
