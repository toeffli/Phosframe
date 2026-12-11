# Creates a self-signed code-signing certificate for personal use in the CurrentUser\My store. The private
# key is NOT exportable and never written to a file; .signing\ (git-ignored) only gets the thumbprint and
# the public certificate (.cer). build-release.ps1 signs with it via signtool /sha1.
# A self-signed signature proves the files were not changed after the build; other computers do not
# trust it (that needs a certificate from a public CA or Azure Trusted Signing: set SIGN_THUMBPRINT).
# Earlier versions (1.0.1–1.2.0) exported the key to a .pfx with the password in pass.txt: when those
# files exist, the old certificate is removed from the store and the files are deleted.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$dir = Join-Path $root ".signing"
New-Item -ItemType Directory -Force $dir | Out-Null
$thumbFile = Join-Path $dir "thumbprint.txt"
$oldPfx = Join-Path $dir "phosframe-sign.pfx"
$oldPass = Join-Path $dir "pass.txt"
$cerFile = Join-Path $dir "phosframe-sign.cer"

if ((Test-Path $oldPfx) -or (Test-Path $oldPass)) {
  if (Test-Path $cerFile) {
    $old = New-Object Security.Cryptography.X509Certificates.X509Certificate2 $cerFile
    $inStore = Get-Item "Cert:\CurrentUser\My\$($old.Thumbprint)" -ErrorAction SilentlyContinue
    if ($inStore) { Remove-Item "Cert:\CurrentUser\My\$($old.Thumbprint)" -DeleteKey; "removed the old exportable certificate $($old.Thumbprint)" }
  }
  Remove-Item $oldPfx, $oldPass, $cerFile -ErrorAction SilentlyContinue
  Remove-Item $thumbFile -ErrorAction SilentlyContinue
  "deleted the old .pfx and pass.txt"
}
if (Test-Path $thumbFile) {
  $t = (Get-Content $thumbFile -Raw).Trim()
  if (Test-Path "Cert:\CurrentUser\My\$t") { "already exists: $t"; exit 0 }
}
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=Phosframe (self-signed)" -CertStoreLocation Cert:\CurrentUser\My `
  -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(5)
Set-Content $thumbFile $cert.Thumbprint -NoNewline -Encoding ascii
Export-Certificate -Cert $cert -FilePath $cerFile | Out-Null
"created: $($cert.Thumbprint) (key not exportable, in Cert:\CurrentUser\My)"
