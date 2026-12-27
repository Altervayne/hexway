<#
.SYNOPSIS
Makes the two keys that sign Hexway's updates, once.

.DESCRIPTION
The owner runs it, in a PowerShell window of their own. An automated agent runs it with -Practice only.

The main key goes to %USERPROFILE%\hexway-keys (or -KeyFolder), with a copy in hexway-keys on the
removable drive. The spare key goes to the drive only. Each file is sealed with its own password. Both
public keys are written into src\platform\update_trust\public_keys.rs, then every file is opened again.
Last, the main key's path and password are saved for sign-release.ps1 under %APPDATA%\Hexway-signing,
the password encrypted by Windows for this account on this PC. The spare's password is never saved.

-Replace Main is for a main key lost or stolen: the spare takes its place and a new spare is made.
-Replace Spare makes a new spare only. Either is refused while the last change of keys was not published:
an installed Hexway knows only the keys it was built with. -Check opens the main and the spare key, compares
them with the source and changes nothing. -StartOver makes two new keys when both are lost: no installed
Hexway accepts them, and each one has to be updated by hand. -NotRemovable takes a drive Windows calls fixed, as it does many
external disks. -Practice does it all inside one folder, with keys no Hexway trusts.
A key file is never written over another one.

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-update-keys.ps1 -Practice C:\Temp\hexway-practice

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-update-keys.ps1 -Drive E:

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-update-keys.ps1 -Drive E: -Replace Main

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-update-keys.ps1 -Drive E: -Check
#>
param(
    [string]$Drive,
    [string]$KeyFolder,
    [ValidateSet('', 'Main', 'Spare')][string]$Replace = '',
    [switch]$Check,
    [switch]$StartOver,
    [switch]$NotRemovable,
    [string]$Practice
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'sealed-key.ps1')
. (Join-Path $PSScriptRoot 'release-checks.ps1')
if (@($Replace, $Check, $StartOver | Where-Object { $_ }).Count -gt 1) { throw 'Use one of -Replace, -Check and -StartOver.' }

# Ask for a new password until it is strong enough and typed twice the same.
function Read-NewPassword([string]$Name, $NotThis) {
    while ($true) {
        $password = Read-Host -AsSecureString "New password for the $Name key"
        $weakness = [SealedKey]::Weakness($password)
        if ($weakness) { Write-Host "Too weak: $weakness."; continue }
        if ([SealedKey]::SamePassword($password, $NotThis)) {
            Write-Host 'That is the other key''s password. One leak would open both.'; continue
        }
        if ([SealedKey]::SamePassword($password, (Read-Host -AsSecureString 'The same again'))) { return $password }
        Write-Host 'The two are not the same. Start again.'
    }
}

$root = Split-Path -Parent $PSScriptRoot
$places = Get-KeyPlaces $root $Practice
if ($Practice) {
    if (-not $Check -and -not (Test-Path -LiteralPath $places.PublicKeys)) {
        New-Item -ItemType Directory -Force -Path $places.Practice | Out-Null
        [System.IO.File]::WriteAllText($places.PublicKeys, (Format-PublicKeys '' ''))
    }
    Write-Host 'PRACTICE: no Hexway trusts these keys, and the source is left alone.'
} else {
    if ($KeyFolder) { $places.Folder = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($KeyFolder) }
    Assert-OutsideRepository $root $places.Folder
    if ($Drive -notmatch '^[A-Za-z]:\\?$') { throw 'Say which drive with -Drive, for example: -Drive E:' }
    $letter = $Drive.Substring(0, 2).ToUpperInvariant()
    $volume = [System.IO.DriveInfo]::new($letter)
    if (-not $volume.IsReady) { throw "$letter is not ready. Is the drive plugged in?" }
    foreach ($used in $places.Folder, $root, $env:SystemRoot) {
        if ($used.StartsWith($letter, [StringComparison]::OrdinalIgnoreCase)) {
            throw "$letter already holds $used. The copy must be on another drive, one you can unplug."
        }
    }
    if ($volume.DriveType -ne 'Removable' -and -not $NotRemovable -and -not $Check) {
        throw "Windows says $letter is '$($volume.DriveType)', not removable. If you can unplug it, add -NotRemovable."
    }
    $places.Drive = "$letter\hexway-keys"
}

$before = Read-PublicKeys $places.PublicKeys

if ($Check) {
    if (-not $before.IN_USE -or -not $before.SPARE) { throw "$($places.PublicKeys) has no keys to check." }
    $wrong = 0
    foreach ($role in @('main', $before.IN_USE, @($places.Folder, $places.Drive)), @('spare', $before.SPARE, @($places.Drive))) {
        $password = Read-Host -AsSecureString "Password of the $($role[0]) key"
        try {
            foreach ($folder in $role[2]) {
                $file = Join-Path $folder (Get-KeyFileName $places $role[1])
                $answer = 'opens, and matches the source'
                try {
                    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { $answer = 'IS NOT THERE' }
                    elseif (-not [SealedKey]::Holds($file, $password, $places.Kind, $role[1])) { $answer = 'DOES NOT OPEN: the password is wrong, or the file was changed' }
                } catch { $answer = "DOES NOT OPEN: $($_.Exception.Message)" }
                if ($answer -cne 'opens, and matches the source') { $wrong++ }
                Write-Host "The $($role[0]) key, ${file}: $answer"
            }
        } finally { $password.Dispose() }
    }
    if ($wrong) { throw "$wrong of the 3 files did not pass. Nothing was changed." }
    Write-Host 'All 3 files are good. Nothing was changed.'
    return
}

$original = [System.IO.File]::ReadAllBytes($places.PublicKeys)
$folders = $places.Folder, $places.Drive
if ($before.IN_USE) {
    $mark = Get-UnsavedMark (Join-Path $places.Folder (Get-KeyFileName $places $before.IN_USE))
    if (Test-Path -LiteralPath $mark) {
        throw "The keys are made already; only the main password was not saved. Run sign-release.ps1 -Setup.`nIf that password is forgotten, delete $mark first."
    }
}
$published = Get-Published $places
if ($StartOver) {
    Write-Host 'STARTING OVER: no installed Hexway will accept a release signed with the new keys.'
} elseif (-not $Replace) {
    if ($before.IN_USE -or $before.SPARE) {
        throw "$($places.PublicKeys) already has keys. If only the password was not saved, run sign-release.ps1 -Setup. For a key lost or stolen, use -Replace Main or -Replace Spare."
    }
    if ($published) { throw "$($published.Tag) was published with update keys, and the source has none. Put them back: git restore --source $($published.Tag) -- $($places.KeysPath)" }
    $found = $folders | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Get-ChildItem -LiteralPath $_ -Filter '*.key' } | Select-Object -First 1
    if ($found) { throw "There is a key already: $($found.FullName). Nothing was changed." }
} elseif (-not $before.IN_USE -or -not $before.SPARE) {
    throw "$($places.PublicKeys) has no keys to replace. Run this without -Replace."
} else {
    Assert-MayReplace $places $before $published
}

Write-Host "This script:  $PSCommandPath"
Write-Host "On this PC:   $($places.Folder)"
Write-Host "On the drive: $($places.Drive)"
Write-Host 'A password is 6 random words with spaces, or 20 random letters and digits.'
Write-Host 'Write each on its own paper. Nobody can bring back a forgotten one.'

$made = @()
$checks = @()
$key = $null
$done = $false
$mainPassword = New-Object System.Security.SecureString
$sparePassword = New-Object System.Security.SecureString
try {
    if ($Replace) {
        # The key that signs from now on: the old spare, or the main key as it is.
        if ($Replace -eq 'Main') { $inUse = $before.SPARE; $from, $to = $places.Drive, $places.Folder; $which = 'spare' }
        else { $inUse = $before.IN_USE; $from, $to = $places.Folder, $places.Drive; $which = 'main' }
        $name = Get-KeyFileName $places $inUse
        $source = Join-Path $from $name
        $copy = Join-Path $to $name
        if (-not (Test-Path -LiteralPath $source)) { throw "The $which key is not at $source." }
        $mainPassword = Read-Host -AsSecureString "Password of the $which key you have now"
        if (-not [SealedKey]::Holds($source, $mainPassword, $places.Kind, $inUse)) { throw 'The password is wrong, or the file was changed.' }
    } else {
        $mainPassword = Read-NewPassword 'main' $sparePassword
    }
    $sparePassword = Read-NewPassword 'spare' $mainPassword

    Write-Host 'Making the keys. This takes some seconds.'
    New-Item -ItemType Directory -Force -Path $folders | Out-Null
    if ($Replace) {
        # A copy already there is opened below like a new one.
        if (-not (Test-Path -LiteralPath $copy)) {
            $made += $copy
            [SealedKey]::WriteNew($copy, [System.IO.File]::ReadAllBytes($source))
        }
        $checks += , @($copy, $mainPassword, $inUse)
    } else {
        $key = [SealedKey]::Make()
        $inUse = [SealedKey]::PublicHex($key)
        $sealed = [System.Text.Encoding]::ASCII.GetBytes([SealedKey]::Seal($key, $mainPassword, $places.Kind))
        $key.Dispose()
        foreach ($folder in $folders) {
            $file = Join-Path $folder (Get-KeyFileName $places $inUse)
            if (Test-Path -LiteralPath $file) { throw "$file is there already." }
            $made += $file
            [SealedKey]::WriteNew($file, $sealed)
            $checks += , @($file, $mainPassword, $inUse)
        }
    }
    $key = [SealedKey]::Make()
    $spare = [SealedKey]::PublicHex($key)
    $file = Join-Path $places.Drive (Get-KeyFileName $places $spare)
    if (Test-Path -LiteralPath $file) { throw "$file is there already." }
    $made += $file
    [SealedKey]::WriteNew($file, [System.Text.Encoding]::ASCII.GetBytes([SealedKey]::Seal($key, $sparePassword, $places.Kind)))
    $checks += , @($file, $sparePassword, $spare)

    if ($Replace -ne 'Spare') {
        $mark = Get-UnsavedMark (Join-Path $places.Folder (Get-KeyFileName $places $inUse))
        $made += $mark
        [System.IO.File]::WriteAllText($mark, "The password of this key is not saved. Run sign-release.ps1 -Setup.`n")
    }
    Write-PublicKeys $places.PublicKeys $inUse $spare
    $after = Read-PublicKeys $places.PublicKeys
    if ($after.IN_USE -cne $inUse -or $after.SPARE -cne $spare) { throw 'The public keys were not written as they should be.' }
    foreach ($item in $checks) {
        if (-not [SealedKey]::Holds($item[0], $item[1], $places.Kind, $item[2])) { throw "$($item[0]) does not open again." }
        Write-Host "Opened again: $($item[0])"
    }
    $done = $true
} finally {
    if ($key) { $key.Dispose() }
    if (-not $done) {
        # Only what this run made: no release was signed with it.
        foreach ($file in $made) { Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue }
        [System.IO.File]::WriteAllBytes($places.PublicKeys, $original)
        $mainPassword.Dispose()
        Write-Host 'Stopped. Nothing was kept from this run.'
    }
    $sparePassword.Dispose()
}
try {
    if ($Replace -ne 'Spare') { Save-Signing $places (Join-Path $places.Folder (Get-KeyFileName $places $inUse)) $mainPassword }
} catch {
    throw "The keys are made, but the password was not saved: $($_.Exception.Message) Run sign-release.ps1 -Setup, not this script again."
} finally {
    $mainPassword.Dispose()
}

Write-Host ''
Write-Host "Main key:       $(Get-KeyFileName $places $inUse), on this PC and on the drive"
Write-Host "Spare key:      $(Get-KeyFileName $places $spare), on the drive only"
Write-Host "Public keys:    $($places.PublicKeys)"
if ($Replace -ne 'Spare') { Write-Host "Saved password: $($places.Store), the main key's only, for this Windows account" }
if (-not $Practice) { Write-Host 'Commit the public keys. Unplug the drive. Keep it and the spare''s password in two different places.' }
