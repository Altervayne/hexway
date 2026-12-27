# Builds and signs a Hexway release. The build has two steps: the release hexway.exe,
# hexpick.exe, hexsnap.exe and hexspan.exe first, then hexway-setup.exe
# carrying all four (Cargo cannot make one program another's input). All build in their
# own target folder, target\testing\bundle-build, so a Hexway running from
# target\release never blocks the build. The release lands in
# target\release\bundle\<version>\: Setup under its download name, the
# standalone hexway.exe, hexpick.exe, hexsnap.exe and hexspan.exe it carries,
# and SHA256SUMS.txt with the SHA-256 of all five in upper case, as Get-FileHash
# shows them, for the release notes and the download page. update-keys.txt holds
# the two public update keys these programs were built with: sign-release.ps1
# refuses a Setup whose keys are not the source's. Without both keys nothing is
# built, since that Hexway could never be updated. Last, sign-release.ps1 signs
# the Setup and prints the line that publishes it; it asks nothing. What it
# needs is looked at before the build, which takes minutes. If signing alone
# failed, run sign-release.ps1, not this again. An automated agent, and anyone
# without the key, builds with -Unsigned.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Unsigned
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Force
#
# -DownloadPage is the page a damaged download's "Open the download page"
# opens and the Installed apps entry links to: Hexway's own when left out. With
# -DownloadPage '', Setup offers no such button. A tree with changes not
# committed is warned about and still built, unless signing needs those files. A version whose bundle folder already exists
# is refused, so a published release is never overwritten by mistake; -Force
# builds it again over that folder, whose signature (update.txt) is removed.

param([string]$DownloadPage = 'https://hexway.douay.me', [switch]$Force, [switch]$Unsigned)

$ErrorActionPreference = 'Stop'
if ($DownloadPage -and -not $DownloadPage.StartsWith('https://')) {
    throw "-DownloadPage must be an https:// address, not '$DownloadPage'"
}
. (Join-Path $PSScriptRoot 'sealed-key.ps1')
. (Join-Path $PSScriptRoot 'release-checks.ps1')
. (Join-Path $PSScriptRoot 'release-notes.ps1')
$root = Split-Path -Parent $PSScriptRoot
$places = Get-KeyPlaces $root ''
$publicKeys = $places.PublicKeys
$keys = Read-PublicKeys $publicKeys
if (-not $keys.IN_USE -or -not $keys.SPARE) {
    throw "$publicKeys has no update keys: run scripts\make-update-keys.ps1 first"
}
if (-not $Unsigned) { Assert-ReadyToSign $places (Join-Path $root 'RELEASE_NOTES.md') }
Push-Location $root
try {
    $version = (Select-String -Path 'Cargo.toml' -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    $bundle = Join-Path $root "target\release\bundle\$version"
    if ((Test-Path $bundle) -and -not $Force) {
        throw "$bundle already exists: bump the version, or pass -Force to build $version again over it"
    }

    # Neither is true of the Setup about to be built.
    foreach ($name in 'update.txt', 'update-keys.txt') {
        $stale = Join-Path $bundle $name
        if (Test-Path -LiteralPath $stale) { Remove-Item -LiteralPath $stale -Force }
    }

    # Read only: the status is only looked at.
    try {
        $changes = git status --porcelain
        $known = $LASTEXITCODE -eq 0
    } catch {
        $known = $false
    }
    if (-not $known) {
        Write-Warning 'git could not say whether the tree is clean'
    } elseif ($changes) {
        Write-Warning 'the tree has changes not committed: this build is not the commit it names'
    }
    if (-not $DownloadPage) {
        Write-Warning 'no -DownloadPage: a damaged download offers no page, and the Installed apps entry links to none'
    }

    Remove-Item Env:HEXWAY_SETUP_PAYLOAD -ErrorAction SilentlyContinue
    # A release trusts Hexway's own update keys, never a practice one.
    Remove-Item Env:HEXWAY_REHEARSAL_KEY -ErrorAction SilentlyContinue
    # And looks at Hexway's own page, never at a test server.
    Remove-Item Env:HEXWAY_REHEARSAL_SOURCE -ErrorAction SilentlyContinue
    if ($DownloadPage) {
        $env:HEXWAY_DOWNLOAD_PAGE = $DownloadPage
    } else {
        Remove-Item Env:HEXWAY_DOWNLOAD_PAGE -ErrorAction SilentlyContinue
    }

    $targetDir = Join-Path $root 'target\testing\bundle-build'
    $built = Join-Path $targetDir 'release'

    cargo build --release --bin hexway --bin hexpick --bin hexsnap --bin hexspan --target-dir $targetDir
    if ($LASTEXITCODE -ne 0) { throw 'hexway.exe, hexpick.exe, hexsnap.exe or hexspan.exe did not build' }

    $env:HEXWAY_SETUP_PAYLOAD = $built
    cargo build --release --bin hexway-setup --target-dir $targetDir
    if ($LASTEXITCODE -ne 0) { throw 'hexway-setup.exe did not build' }

    New-Item -ItemType Directory -Force $bundle | Out-Null
    $setup = Join-Path $bundle "Hexway-Setup-$version.exe"
    $files = @()
    foreach ($name in 'hexway.exe', 'hexpick.exe', 'hexsnap.exe', 'hexspan.exe') {
        $file = Join-Path $bundle $name
        Copy-Item (Join-Path $built $name) $file -Force
        $files += $file
    }
    Copy-Item (Join-Path $built 'hexway-setup.exe') $setup -Force
    $files += $setup

    $sums = @()
    foreach ($file in $files) {
        $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToUpperInvariant()
        $name = Split-Path -Leaf $file
        $sums += '{0}  {1}' -f $hash, $name
        '{0}  {1}  {2} bytes' -f $hash, $name, (Get-Item $file).Length
    }
    $sumsFile = Join-Path $bundle 'SHA256SUMS.txt'
    [System.IO.File]::WriteAllText($sumsFile, (($sums -join "`n") + "`n"), [System.Text.Encoding]::ASCII)
    "written: $sumsFile"

    $after = Read-PublicKeys $publicKeys
    if ($after.IN_USE -cne $keys.IN_USE -or $after.SPARE -cne $keys.SPARE) {
        throw 'the update keys changed during the build: build again with -Force'
    }
    $keysFile = Join-Path $bundle 'update-keys.txt'
    [System.IO.File]::WriteAllText($keysFile, (Format-PublicKeys $keys.IN_USE $keys.SPARE), [System.Text.Encoding]::ASCII)
    "written: $keysFile"
} finally {
    Remove-Item Env:HEXWAY_SETUP_PAYLOAD -ErrorAction SilentlyContinue
    Remove-Item Env:HEXWAY_DOWNLOAD_PAGE -ErrorAction SilentlyContinue
    Pop-Location
}

if ($Unsigned) {
    'Not signed, as asked: no installed Hexway takes this build as an update.'
    return
}
''
& (Join-Path $PSScriptRoot 'sign-release.ps1')
