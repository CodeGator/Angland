<#
.SYNOPSIS
    Signs a drafted release's SHA256SUMS.txt with the maintainer's minisign key, so that the program
    installs an update only if the owner released it.

.DESCRIPTION
    Without -Init: downloads the draft release's files for this version (from Cargo.toml) into a new
    folder in the temporary files, checks each against SHA256SUMS.txt, asks for the key's
    passphrase, signs SHA256SUMS.txt, checks the signature against the public key in the repository
    and uploads SHA256SUMS.txt.minisig to the draft. It refuses a release that is already published.

    With -Init: makes the key pair once (the secret key goes to ~/.minisign/angland.key, the public
    key into crates/angland-app/src/updates/update-key.pub, which is then committed). It refuses if
    a secret key is there already or the repository already holds a real public key.

    The secret key is never put on GitHub, in a workflow or in the repository: anyone who could
    change a workflow could read it. Keep a copy of it, and its passphrase, somewhere safe: a lost
    key can't be replaced for programs already installed.

    Needs minisign 2.0.1 or later (winget install jedisct1.minisign) and the GitHub CLI (gh),
    signed in. Run it in a terminal, from anywhere in the repository. Where scripts are blocked
    (running scripts is disabled on this system), for this one run only:
        powershell -ExecutionPolicy Bypass -File ./tools/sign-release.ps1 [-Init]
#>
[CmdletBinding()]
param(
    # Make the key pair (once).
    [switch] $Init,
    # The version to sign. Default: the one in Cargo.toml.
    [string] $Version,
    # The GitHub repository.
    [string] $Repo = 'CodeGator/Angland',
    # Where the secret key is kept (or is to be made).
    [string] $KeyPath = (Join-Path $env:USERPROFILE '.minisign\angland.key')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git rev-parse --show-toplevel).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Run this inside the Angland repository.' }
$publicKey = Join-Path $root 'crates/angland-app/src/updates/update-key.pub'
$signatureName = 'SHA256SUMS.txt.minisig'

function Find-Minisign {
    $found = Get-Command minisign -ErrorAction SilentlyContinue
    if ($found) { return $found.Source }
    # winget installs it but does not put it on PATH.
    $packages = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
    $found = Get-ChildItem -Path $packages -Filter minisign.exe -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match 'jedisct1\.minisign' } | Select-Object -First 1
    if ($found) { return $found.FullName }
    throw 'minisign was not found. Install it with: winget install jedisct1.minisign'
}

function Test-Placeholder {
    (Get-Content -Raw -LiteralPath $publicKey) -match 'REPLACE_ME'
}

$minisign = Find-Minisign

if ($Init) {
    if (Test-Path -LiteralPath $KeyPath) {
        throw "A secret key is there already ($KeyPath). Refusing to replace it: programs already installed trust its public key."
    }
    if (-not (Test-Placeholder)) {
        throw "$publicKey already holds a real public key. Refusing to replace it."
    }
    New-Item -ItemType Directory -Force -Path (Split-Path $KeyPath) | Out-Null
    Write-Host "Making the key pair. minisign will ask for a passphrase: choose one you will not lose."
    # -f only because the file holds the placeholder (checked above): minisign won't overwrite a file.
    & $minisign -G -f -p $publicKey -s $KeyPath
    if ($LASTEXITCODE -ne 0) { throw 'minisign could not make the key pair.' }
    Write-Host ''
    Write-Host "Secret key: $KeyPath   (copy it somewhere safe; never commit it)"
    Write-Host "Public key: $publicKey   (commit this)"
    Get-Content -LiteralPath $publicKey
    return
}

if (Test-Placeholder) {
    throw 'The public key in the repository is still the placeholder. Run this script with -Init first, commit the key, and release again.'
}
if (-not (Test-Path -LiteralPath $KeyPath)) {
    throw "No secret key at $KeyPath. (Another place: -KeyPath.)"
}

if (-not $Version) {
    $line = Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^\s*version\s*=\s*"([^"]+)"' |
        Select-Object -First 1
    if (-not $line) { throw 'No version in Cargo.toml. Give one with -Version.' }
    $Version = $line.Matches[0].Groups[1].Value
}
$tag = "v$Version"

$release = & gh release view $tag --repo $Repo --json isDraft,assets | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw "No release $tag in $Repo." }
if (-not $release.isDraft) {
    throw "$tag is already published. A published release is never changed: raise the version."
}
$names = @($release.assets | ForEach-Object { $_.name })
if ($names -notcontains 'SHA256SUMS.txt') { throw "The draft $tag has no SHA256SUMS.txt." }

# A new, empty folder of its own, so that nothing else is signed or deleted.
$work = Join-Path ([IO.Path]::GetTempPath()) ("angland-sign-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    & gh release download $tag --repo $Repo --dir $work --pattern '*'
    if ($LASTEXITCODE -ne 0) { throw "Could not download the files of $tag." }

    # Each file the checksums list must be there and match, so that what is signed is what is shipped.
    $sums = Join-Path $work 'SHA256SUMS.txt'
    $listed = 0
    foreach ($line in [IO.File]::ReadAllLines($sums)) {
        if (-not $line.Trim()) { continue }
        if ($line -notmatch '^([0-9a-fA-F]{64}) [ *](.+)$') { throw "A line of SHA256SUMS.txt is not a checksum: $line" }
        $expected = $Matches[1].ToLowerInvariant()
        $file = Join-Path $work $Matches[2]
        if (-not (Test-Path -LiteralPath $file)) { throw "SHA256SUMS.txt lists $($Matches[2]), which the draft does not have." }
        $actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -ne $expected) { throw "$($Matches[2]) does not match SHA256SUMS.txt. Not signing." }
        $listed++
    }
    if ($listed -eq 0) { throw 'SHA256SUMS.txt lists nothing.' }
    Write-Host "Checked $listed file(s) against SHA256SUMS.txt."

    $signature = Join-Path $work $signatureName
    if (Test-Path -LiteralPath $signature) { Remove-Item -LiteralPath $signature }
    Write-Host "Signing SHA256SUMS.txt of $tag. minisign will ask for the passphrase."
    & $minisign -S -s $KeyPath -x $signature -m $sums
    if ($LASTEXITCODE -ne 0) { throw 'minisign did not sign (a wrong passphrase gives exit code 2). Nothing was uploaded.' }

    # Against the key in the repository, which is the one the program trusts.
    & $minisign -V -p $publicKey -x $signature -m $sums
    if ($LASTEXITCODE -ne 0) { throw 'The signature does not match the public key in the repository. Nothing was uploaded.' }

    & gh release upload $tag $signature --repo $Repo --clobber
    if ($LASTEXITCODE -ne 0) { throw "Could not upload $signatureName." }
    Write-Host "Uploaded $signatureName to the draft $tag. Check it is listed, then publish."
}
finally {
    # Only the folder made above.
    if ((Split-Path $work -Leaf) -like 'angland-sign-*') {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}
