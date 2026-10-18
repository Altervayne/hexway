# Builds a Hexway release in its two steps: the release hexway.exe first,
# then hexway-setup.exe carrying it (Cargo cannot make one program another's
# input). Copies Setup to its download name and prints the SHA-256 of both
# files, for the release notes and the download page.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -DownloadPage https://example.org/hexway
#
# -DownloadPage is the page a damaged download's "Open the download page"
# opens; without it, Setup offers no such button.

param([string]$DownloadPage = '')

$ErrorActionPreference = 'Stop'
if ($DownloadPage -and -not $DownloadPage.StartsWith('https://')) {
    throw "-DownloadPage must be an https:// address, not '$DownloadPage'"
}
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    Remove-Item Env:HEXWAY_SETUP_PAYLOAD -ErrorAction SilentlyContinue
    if ($DownloadPage) {
        $env:HEXWAY_DOWNLOAD_PAGE = $DownloadPage
    } else {
        Remove-Item Env:HEXWAY_DOWNLOAD_PAGE -ErrorAction SilentlyContinue
    }

    cargo build --release --bin hexway
    if ($LASTEXITCODE -ne 0) { throw 'hexway.exe did not build' }

    $env:HEXWAY_SETUP_PAYLOAD = Join-Path $root 'target\release'
    cargo build --release --bin hexway-setup
    if ($LASTEXITCODE -ne 0) { throw 'hexway-setup.exe did not build' }

    $version = (Select-String -Path 'Cargo.toml' -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    $setup = Join-Path $root "target\release\Hexway-Setup-$version.exe"
    Copy-Item 'target\release\hexway-setup.exe' $setup -Force

    foreach ($file in (Join-Path $root 'target\release\hexway.exe'), $setup) {
        $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
        '{0}  {1}  {2} bytes' -f $hash, (Split-Path -Leaf $file), (Get-Item $file).Length
    }
} finally {
    Remove-Item Env:HEXWAY_SETUP_PAYLOAD -ErrorAction SilentlyContinue
    Remove-Item Env:HEXWAY_DOWNLOAD_PAGE -ErrorAction SilentlyContinue
    Pop-Location
}
