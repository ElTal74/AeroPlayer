param(
    [string]$Source = 'target/release/aero-player.exe',
    [string]$Output = 'dist/windows',
    [switch]$RequireSignature
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) { throw "Missing $Source" }
$folder = [IO.Directory]::CreateDirectory((Join-Path $PWD $Output)).FullName
$app = Join-Path $folder 'AERO-Player.exe'
$setup = Join-Path $folder 'setup.exe'
$archive = Join-Path $folder 'AERO-Windows-x64.zip'
Copy-Item -LiteralPath $Source -Destination $app -Force
$certificate = $null
try {
    if ($env:AERO_SIGN_PFX_BASE64) {
        $pfx = [Convert]::FromBase64String($env:AERO_SIGN_PFX_BASE64)
        $certificate = [Security.Cryptography.X509Certificates.X509Certificate2]::new($pfx,$env:AERO_SIGN_PASSWORD,[Security.Cryptography.X509Certificates.X509KeyStorageFlags]::UserKeySet)
        [Array]::Clear($pfx,0,$pfx.Length)
    } elseif ($env:AERO_SIGN_THUMBPRINT) {
        $certificate = Get-Item -LiteralPath ("Cert:\CurrentUser\My\" + $env:AERO_SIGN_THUMBPRINT)
    }
    if ($certificate) {
        if (-not $certificate.HasPrivateKey) { throw 'Signing key unavailable' }
        $signature = Set-AuthenticodeSignature -LiteralPath $app -Certificate $certificate -HashAlgorithm SHA256 -TimestampServer 'http://timestamp.digicert.com'
        if ($signature.Status -ne 'Valid' -or -not $signature.TimeStamperCertificate) { throw 'Authenticode or timestamp verification failed' }
    } elseif ($RequireSignature) {
        throw 'A trusted signing certificate is required'
    }
    # Embed the final player, preserving its signature in both distribution formats.
    $env:AERO_SETUP_PAYLOAD = $app
    $resource = Get-ChildItem -Path (Join-Path (Split-Path -Parent $Source) 'build/aero-player-*/out/app.lib') -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $flags = @('--edition=2024','-C','opt-level=s','-C','panic=abort','-C','strip=symbols')
    if ($resource) { $flags += @('-C', ('link-arg=' + $resource.FullName)) }
    rustc @flags packaging/installer.rs -o $setup
    if ($LASTEXITCODE -ne 0) { throw 'Installer bootstrap failed' }
    if ($certificate) {
        $signature = Set-AuthenticodeSignature -LiteralPath $setup -Certificate $certificate -HashAlgorithm SHA256 -TimestampServer 'http://timestamp.digicert.com'
        if ($signature.Status -ne 'Valid' -or -not $signature.TimeStamperCertificate) { throw 'Installer signature failed' }
    }
} finally {
    $env:AERO_SETUP_PAYLOAD = $null
    if ($certificate) { $certificate.Dispose() }
}
foreach ($file in @($app,$setup)) {
    $signature = Get-AuthenticodeSignature -LiteralPath $file
    if ($signature.Status -eq 'NotSigned' -and -not $RequireSignature) {
        Write-Warning 'Unsigned preview. Windows may show a security warning.'
    } elseif ($signature.Status -ne 'Valid') { throw "Invalid signature for $file" }
}
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$stream = [IO.File]::Open($archive,[IO.FileMode]::Create)
try {
    $zip = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
    try {
        $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$app,'AERO Player.exe')
        foreach ($name in @('LICENSE','README.md')) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Join-Path $PWD $name),$name)
        }
        $null = $zip.CreateEntry('portable.flag')
    } finally { $zip.Dispose() }
} finally { $stream.Dispose() }
$hash = (Get-FileHash -LiteralPath $app -Algorithm SHA256).Hash
if ((Get-FileHash -LiteralPath $setup).Hash -eq $hash) { throw 'Setup must be a separate executable' }
$check = [IO.Compression.ZipFile]::OpenRead($archive)
try {
    if ($check.Entries.Count -ne 4 -or -not $check.GetEntry('portable.flag')) { throw 'Bad portable bundle' }
    $entry = $check.GetEntry('AERO Player.exe').Open()
    try { if ((Get-FileHash -InputStream $entry -Algorithm SHA256).Hash -ne $hash) { throw 'Portable mismatch' } }
    finally { $entry.Dispose() }
} finally { $check.Dispose() }
$lines = foreach ($file in @($app,$setup,$archive)) {
    (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($file)
}
Set-Content -LiteralPath (Join-Path $folder 'SHA256SUMS.txt') -Encoding ascii -Value $lines
$lines
