# What a release must agree with before it is signed, or before a key is
# replaced: the version published last, the commit, the clock, and the release
# signed last. For make-update-keys.ps1, sign-release.ps1 and release.ps1,
# which load this file after sealed-key.ps1. It does nothing when run alone.
#
# An installed Hexway trusts the two keys it was built with and no other, and
# refuses a serial below the highest it has seen. One release that breaks
# either rule leaves every installed Hexway without updates.

# The lines git answers. It is only ever asked, never told to change anything.
# No answer stops the script: a check that was not made is not a check passed.
function Read-Git([string]$Repository, [string[]]$Question) {
    try {
        $answer = & git -C $Repository @Question
        $known = $LASTEXITCODE -eq 0
    } catch { $known = $false }
    if (-not $known) { throw "Stopped: git did not answer 'git $($Question -join ' ')' in $Repository. Nothing was changed." }
    , @($answer)
}

# Refuse a build that could not be signed at its end: files not committed, a
# key or password not saved, notes Hexway would refuse. sign-release.ps1 looks
# at all of it again. Needs release-notes.ps1 too.
function Assert-ReadyToSign($Places, [string]$Notes) {
    if ($Places.Repository) { Assert-Committed $Places }
    $config = Join-Path $Places.Store 'config.json'
    foreach ($path in $config, (Join-Path $Places.Store 'password.dpapi')) {
        if (-not (Test-Path -LiteralPath $path)) { throw "Signing is not set up on this PC: there is no $path. Run sign-release.ps1 once with -Setup, or build with -Unsigned." }
    }
    $key = (Get-Content -LiteralPath $config -Raw | ConvertFrom-Json).keyPath
    if (-not (Test-Path -LiteralPath $key -PathType Leaf)) { throw "The key file is gone or moved: $key. Run sign-release.ps1 once with -Setup." }
    if (-not (Test-Path -LiteralPath $Notes -PathType Leaf)) { throw "There are no notes at $Notes." }
    [void](Read-ReleaseNotes $Notes)
}

# Refuse to sign while what decides about the keys is not as committed.
function Assert-Committed($Places) {
    $changes = Read-Git $Places.Repository (@('status', '--porcelain', '--') + $Places.Committed)
    if ($changes) { throw "Not signed: these are not as you committed them.`n$($changes -join "`n")" }
}

# The highest version published with update keys, by its release tag, and those
# keys; nothing when there is none. The tag of -Except is passed over.
function Get-Published($Places, [string]$Except) {
    if (-not $Places.Repository) { return }
    $path = $Places.KeysPath
    $tags = Read-Git $Places.Repository @('for-each-ref', '--format=%(refname:strip=2)', 'refs/tags') |
        ForEach-Object { $_ } |
        Where-Object { $_ -cmatch '^v[0-9]+\.[0-9]+\.[0-9]+$' -and $_ -cne "v$Except" } |
        Sort-Object { [version]$_.Substring(1) } -Descending
    foreach ($tag in $tags) {
        if (-not (Read-Git $Places.Repository @('ls-tree', '--name-only', $tag, '--', $path))) { continue }
        $keys = Get-KeysInText ((Read-Git $Places.Repository @('show', "${tag}:$path")) -join "`n") "$path of $tag"
        if ($keys.IN_USE -or $keys.SPARE) {
            return @{ Tag = $tag; Version = $tag.Substring(1); IN_USE = $keys.IN_USE; SPARE = $keys.SPARE }
        }
    }
}

# Refuse new keys while the last ones made were never published.
function Assert-MayReplace($Places, $Current, $Published) {
    if (-not $Published) {
        Write-Host 'No release tag has update keys: nothing was published with them yet.'
        return
    }
    if ($Current.IN_USE -ceq $Published.IN_USE -and $Current.SPARE -ceq $Published.SPARE) { return }
    throw "The keys in the source are not those of $($Published.Tag), the version published last.`n" +
        "They were changed already. Publish a release first: after a second change, no installed Hexway would trust the main key.`n" +
        "If only the password was not saved, run sign-release.ps1 -Setup.`n" +
        "To undo the change instead: git restore --source $($Published.Tag) -- $($Places.KeysPath)`n" +
        'then run sign-release.ps1 -Setup.'
}

# Refuse a release that no installed Hexway would accept.
function Assert-TrustedByPublished([string]$InUse, $Published) {
    if ($Published -and $InUse -cne $Published.IN_USE -and $InUse -cne $Published.SPARE) {
        throw "Not signed: $($Published.Tag), the version published last, trusts neither key it would be signed with. " +
            'Every installed Hexway would refuse it. Put its public keys back, or see "Both keys are lost" in the guide.'
    }
}

# Refuse a Setup that was built with other public keys than the source has.
function Assert-BuiltWith([string]$BuiltKeys, $Current) {
    $built = Read-PublicKeys $BuiltKeys
    if ($built.IN_USE -cne $Current.IN_USE -or $built.SPARE -cne $Current.SPARE) {
        throw 'Not signed: the Setup was built with other public keys than the source has now. Build it again with release.ps1 -Force.'
    }
}

# Refuse a clock more than 30 days ahead of the last commit. A serial from the
# future would make every later release look old.
function Assert-Clock([DateTime]$NowUtc, [long]$CommitSeconds, [bool]$Confirmed) {
    $commit = [DateTimeOffset]::FromUnixTimeSeconds($CommitSeconds).UtcDateTime
    if ($Confirmed -or $NowUtc -le $commit.AddDays(30)) { return }
    throw "Not signed: this PC says it is $($NowUtc.ToString('yyyy-MM-dd HH:mm')) UTC, more than 30 days after the last commit ($($commit.ToString('yyyy-MM-dd HH:mm')) UTC). " +
        'If the date is wrong, correct it. If it is right, run the same command with -ClockIsRight.'
}

function Assert-Serial([uint64]$Serial, [uint64]$Last) {
    if ($Serial -gt $Last) { return }
    throw "Not signed: the serial $Serial is not above the last one, $Last. Is this PC's clock behind?"
}

# The highest serial and version signed so far, or nothing.
function Read-LastSigned($Places) {
    $path = Join-Path $Places.Store 'last-signed.json'
    if (-not (Test-Path -LiteralPath $path)) { return }
    $read = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    @{ Serial = [uint64]$read.serial; Version = [string]$read.version }
}

function Save-LastSigned($Places, [uint64]$Serial, [string]$Version) {
    New-Item -ItemType Directory -Force -Path $Places.Store | Out-Null
    @{ serial = "$Serial"; version = $Version } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Places.Store 'last-signed.json') -Encoding UTF8
}

# The serial of the update.txt published with that version, its signature
# checked with the keys given.
function Read-PublishedSerial([string]$Path, [string[]]$Keys, [string]$Version) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "No file at $Path" }
    $file = [System.IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Path).ProviderPath)
    $end = [Array]::IndexOf($file, [byte]10)
    if ($end -lt 1 -or $end -gt 100 -or $end + 1 -ge $file.Length) { throw "$Path is not an update.txt." }
    try { $signature = [Convert]::FromBase64String([System.Text.Encoding]::ASCII.GetString($file, 0, $end).Trim()) }
    catch { throw "$Path is not an update.txt." }
    $signed = [byte[]]$file[($end + 1)..($file.Length - 1)]
    if (-not ($Keys | Where-Object { $_ -and [SealedKey]::Verifies($_, $signed, $signature) })) { throw "$Path is not signed with one of Hexway's keys." }
    $header = ([System.Text.Encoding]::UTF8.GetString($signed) -split '(?m)^notes =', 2)[0]
    if ($header -notmatch '(?m)^serial = ([0-9]+)\r?$') { throw "$Path states no serial." }
    $serial = [uint64]$Matches[1]
    if ($header -notmatch '(?m)^version = ([0-9.]+)\r?$' -or $Matches[1] -cne $Version) { throw "$Path is not the one of $Version, the version published last." }
    $serial
}

# The higher of the versions given; empty ones are passed over.
function Get-HighestVersion([string[]]$Versions) {
    $Versions | Where-Object { $_ } | Sort-Object { [version]$_ } | Select-Object -Last 1
}

# The command that publishes a release. One below another version is not to
# become GitHub's "latest", the only release Hexway reads.
function Get-PublishLine([string]$Version, [string[]]$Assets, [string]$Notes, [bool]$IsLatest) {
    $named = ($Assets | ForEach-Object { '"{0}"' -f $_ }) -join ' '
    $latest = if ($IsLatest) { '' } else { ' --latest=false' }
    "gh release create v$Version $named --verify-tag$latest --title `"Hexway $Version`" --notes-file `"$Notes`""
}
