<#
.SYNOPSIS
Signs a release: writes update.txt, which tells every Hexway of the new version, beside its Setup.

.DESCRIPTION
The owner runs it, in a PowerShell window of their own, after scripts\release.ps1. An automated agent
runs it with -Practice only, -Setup included.

It asks nothing: make-update-keys.ps1 saved the main key's path and password under
%APPDATA%\Hexway-signing, the password encrypted by Windows for this account on this PC. -Setup saves
them again for a key that exists: a new PC, a file that moved. -AskPassword types the password and
reads no saved one; -Key names another key file, such as the copy on the drive.

The signature is checked with the public key in the source, not with the key that made it. The serial,
which must grow at each release, is the UTC time of signing written as a number (yyyyMMddHHmmss). The
last one and the highest version are kept beside the saved password. A PC without them asks for the
update.txt published last. A serial not above the last one is refused, and so is a clock more than 30 days
ahead of the last commit, unless -ClockIsRight says that it is right.

Nothing is signed that installed Hexways would refuse: the Setup must be the one release.ps1 built with
the source's public keys, and the version published last must trust the key. -StartOver leaves out that
last check, once, when both keys were lost. A version below the highest one is not published as latest.

-Notes is the release notes in UTF-8, RELEASE_NOTES.md when left out: headings, and bullets that begin
with "- ". The same file goes to GitHub: a title line, the marks before a heading and the bold marks are
left out of what is signed, as Hexway shows plain text. -File is another Setup than the bundle of the
version in Cargo.toml. -Practice signs with the practice key of that folder and writes update.txt there.

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sign-release.ps1

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sign-release.ps1 -Setup

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sign-release.ps1 -Practice C:\Temp\hexway-practice -File C:\path\Hexway-Setup-1.4.0.exe -Notes C:\path\notes.txt
#>
param(
    [switch]$Setup,
    [string]$Notes,
    [string]$File,
    [switch]$AskPassword,
    [string]$Key,
    [switch]$ClockIsRight,
    [switch]$StartOver,
    [string]$Practice
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'sealed-key.ps1')
. (Join-Path $PSScriptRoot 'release-checks.ps1')
. (Join-Path $PSScriptRoot 'release-notes.ps1')

$root = Split-Path -Parent $PSScriptRoot
$places = Get-KeyPlaces $root $Practice
$current = Read-PublicKeys $places.PublicKeys
$public = $current.IN_USE
if (-not $public) { throw "$($places.PublicKeys) has no key. Run make-update-keys.ps1 first." }
if ($Practice) { Write-Host 'PRACTICE: no Hexway trusts this key.' }

if ($Setup) {
    $path = (Read-Host "Path to the main key file ($(Get-KeyFileName $places $public))").Trim().Trim('"')
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "No file at $path" }
    $path = (Resolve-Path -LiteralPath $path).ProviderPath
    Assert-OutsideRepository $root (Split-Path -Parent $path)
    $password = Read-Host -AsSecureString 'Its password'
    try {
        if (-not [SealedKey]::Holds($path, $password, $places.Kind, $public)) {
            throw "Nothing was saved: the password is wrong, or the file is not the main key of $($places.PublicKeys)."
        }
        Save-Signing $places $path $password
    } finally { $password.Dispose() }
    Write-Host "Saved, for this Windows account on this PC only: $($places.Store)"
    return
}

# -- The key --
$again = 'Run sign-release.ps1 once with -Setup.'
$secretPath = Join-Path $places.Store 'password.dpapi'
$configPath = Join-Path $places.Store 'config.json'
if (-not $AskPassword -and -not (Test-Path -LiteralPath $secretPath)) { throw "No password is saved on this PC. $again" }
if (-not $Key) {
    if (-not (Test-Path -LiteralPath $configPath)) { throw "No key is saved on this PC. $again" }
    $Key = (Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json).keyPath
}
if (-not (Test-Path -LiteralPath $Key -PathType Leaf)) { throw "The key file is gone or moved: $Key. $again" }
$Key = (Resolve-Path -LiteralPath $Key).ProviderPath

# -- The Setup and the notes --
$planned = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $File) { $File = Join-Path $root "target\release\bundle\$planned\Hexway-Setup-$planned.exe" }
if (-not (Test-Path -LiteralPath $File -PathType Leaf)) { throw "There is no Setup at $File. Run release.ps1 first." }
$File = (Resolve-Path -LiteralPath $File).ProviderPath
if (-not $Notes) { $Notes = Join-Path $root 'RELEASE_NOTES.md' }
if (-not (Test-Path -LiteralPath $Notes -PathType Leaf)) { throw "There are no notes at $Notes. Name them with -Notes." }
$Notes = (Resolve-Path -LiteralPath $Notes).ProviderPath
$lines = @(Read-ReleaseNotes $Notes)

if ($places.Repository) {
    $changes = Read-Git $places.Repository (@('status', '--porcelain', '--') + $places.Committed)
    if ($changes) { throw "Not signed: these are not as you committed them.`n$($changes -join "`n")" }
}

# The Setup stays open, so the file signed for is the one hashed.
$held = [System.IO.FileStream]::new($File, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::Read)
$password = $null
$signer = $null
try {
    $size = $held.Length
    if ($size -lt 1 -or $size -gt 200MB) { throw "The Setup has $size bytes. Hexway takes at most 200 MB." }
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $hash = [BitConverter]::ToString($sha.ComputeHash($held)).Replace('-', '')
    $sha.Dispose()
    # Every program states its version with a fourth number, always 0.
    $stated = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($File).ProductVersion
    if ($stated -notmatch '^((0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*))\.0$') { throw "The Setup states no version Hexway can read, but '$stated'." }
    $version = $Matches[1]
    $name = "Hexway-Setup-$version.exe"
    if ((Split-Path -Leaf $File) -ne $name) { throw "The Setup must be called $name, as Hexway downloads it." }
    if (-not $Practice -and $version -ne $planned) { throw "The Setup is $version, and Cargo.toml says $planned." }
    $sums = Join-Path (Split-Path -Parent $File) 'SHA256SUMS.txt'
    $hasSums = Test-Path -LiteralPath $sums
    if (-not $hasSums -and -not $Practice) { throw "Not signed: there is no SHA256SUMS.txt beside the Setup. Sign only what release.ps1 built." }
    if ($hasSums -and @(Get-Content -LiteralPath $sums) -notcontains "$hash  $name") {
        throw 'The Setup is not the one SHA256SUMS.txt names. Build the release again.'
    }
    $builtKeys = Join-Path (Split-Path -Parent $File) $places.BuiltKeys
    if (Test-Path -LiteralPath $builtKeys) { Assert-BuiltWith $builtKeys $current }
    elseif (-not $Practice) { throw "Not signed: there is no $($places.BuiltKeys) beside the Setup to say which keys it trusts. Build it again with release.ps1 -Force." }

    $published = Get-Published $places $version
    if (-not $StartOver) { Assert-TrustedByPublished $public $published }

    $invariant = [System.Globalization.CultureInfo]::InvariantCulture
    $now = [DateTime]::UtcNow
    $serial = [uint64]$now.ToString('yyyyMMddHHmmss', $invariant)
    if ($places.Repository) {
        Assert-Clock $now ([long](Read-Git $places.Repository @('log', '-1', '--format=%ct'))[0]) $ClockIsRight
    }
    $last = Read-LastSigned $places
    if ($published -and (-not $last -or [version]$last.Version -lt [version]$published.Version)) {
        Write-Host "This PC does not know the serial of $($published.Version), the version published last."
        Write-Host "Download update.txt from the release $($published.Tag) on GitHub."
        $path = (Read-Host 'Path to that update.txt').Trim().Trim('"')
        $found = Read-PublishedSerial $path @($published.IN_USE, $published.SPARE) $published.Version
        if ($last -and $last.Serial -gt $found) { $found = $last.Serial }
        $last = @{ Serial = $found; Version = $published.Version }
        Save-LastSigned $places $last.Serial $last.Version
    }
    if ($last) { Assert-Serial $serial $last.Serial }
    $highest = Get-HighestVersion @($version, $last.Version, $published.Version)

    Write-Host "Version:      $version"
    Write-Host "Setup:        $File"
    Write-Host "Size:         $size bytes"
    Write-Host "SHA-256:      $hash"
    Write-Host "Serial:       $serial"
    Write-Host "Notes:        $Notes"
    Write-Host "Key file:     $Key"
    Write-Host "This script:  $PSCommandPath"

    if ($AskPassword) {
        $password = Read-Host -AsSecureString 'Password of the main key'
    } else {
        # Set-Content ends the file with a new line, which ConvertTo-SecureString refuses.
        try { $password = (Get-Content -LiteralPath $secretPath -Raw).Trim() | ConvertTo-SecureString }
        catch { throw "Windows does not open the saved password for this account. $again" }
    }
    $signer = [SealedKey]::Open($Key, $password, $places.Kind)
    if (-not $signer) {
        if ($AskPassword) { throw 'The password is wrong, or the key file was changed. Nothing was signed.' }
        throw "The saved password does not open $Key. $again"
    }

    $date = [DateTime]::Now.ToString('yyyy-MM-dd', $invariant)
    $body = "hexway-update 1`nserial = $serial`nversion = $version`ndate = $date`nsize = $size`n" +
        "sha256 = $($hash.ToLowerInvariant())`nnotes =`n$($lines -join "`n")`n"
    $bytes = [System.Text.UTF8Encoding]::new($false).GetBytes($body)
    $signature = $signer.SignData($bytes, [System.Security.Cryptography.HashAlgorithmName]::SHA256)
    if (-not [SealedKey]::Verifies($public, $bytes, $signature)) {
        throw "The key does not match the one in $($places.PublicKeys). Nothing was written."
    }
    $signed = [byte[]]([System.Text.Encoding]::ASCII.GetBytes([Convert]::ToBase64String($signature) + "`n") + $bytes)
    if ($signed.Length -gt 64KB) { throw 'The notes are too long: update.txt would pass 64 KB.' }

    Save-LastSigned $places $serial $highest
    $target = Join-Path $(if ($Practice) { $places.Practice } else { Split-Path -Parent $File }) 'update.txt'
    [System.IO.File]::WriteAllBytes($target, $signed)
    if ([Convert]::ToBase64String([System.IO.File]::ReadAllBytes($target)) -cne [Convert]::ToBase64String($signed)) { throw "$target was not written whole." }
} finally {
    if ($signer) { $signer.Dispose() }
    if ($password) { $password.Dispose() }
    $held.Dispose()
}

Write-Host ''
Write-Host "Signed and checked Hexway ${version}: $target"
$isLatest = $highest -ceq $version
if (-not $isLatest) { Write-Host "Hexway $highest came before it, so $version is not to be published as the latest." }
if ($Practice) { return }
Write-Host "Once the release commit and the tag v$version are pushed, publish with:"
Write-Host "  $(Get-PublishLine $version @($File, $target, $sums) $Notes $isLatest)"
