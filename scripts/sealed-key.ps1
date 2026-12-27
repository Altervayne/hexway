# The sealed key file of Hexway's updates, for make-update-keys.ps1 and
# sign-release.ps1, which load this file. It does nothing when run alone.
#
# A key file is text: its kind, the public key, the day it was made, then the
# private key sealed with a password. PBKDF2-SHA256 (600,000 rounds, a random
# salt) turns the password into a key, HMAC-SHA256 makes two of it, one to
# encrypt with AES-256-CBC and one to check every line above the last.
#
# Everything secret goes through the methods of a class: PowerShell's own
# logging can record what a command or a function is given, not a method call.
# Keys are made and opened in memory, never in Windows' key store.

class SealedKey {
    static [int] $Rounds = 600000

    # The characters of a password. The caller clears them.
    static [char[]] PasswordChars([securestring] $password) {
        $chars = [char[]]::new($password.Length)
        $copy = [System.Runtime.InteropServices.Marshal]::SecureStringToGlobalAllocUnicode($password)
        try { [System.Runtime.InteropServices.Marshal]::Copy($copy, $chars, 0, $chars.Length) }
        finally { [System.Runtime.InteropServices.Marshal]::ZeroFreeGlobalAllocUnicode($copy) }
        return $chars
    }

    static [bool] SamePassword([securestring] $one, [securestring] $other) {
        $a = [SealedKey]::PasswordChars($one)
        $b = [SealedKey]::PasswordChars($other)
        try {
            if ($a.Length -ne $b.Length) { return $false }
            for ($i = 0; $i -lt $a.Length; $i++) { if ([int]$a[$i] -ne [int]$b[$i]) { return $false } }
            return $true
        } finally {
            [Array]::Clear($a, 0, $a.Length)
            [Array]::Clear($b, 0, $b.Length)
        }
    }

    # Why a password is refused, or an empty text. It cannot tell whether the
    # words were picked at random.
    static [string] Weakness([securestring] $password) {
        $chars = [SealedKey]::PasswordChars($password)
        try {
            $different = [System.Collections.Generic.HashSet[char]]::new()
            $words = 0; $run = 0; $spaces = 0; $letters = 0; $digits = 0
            foreach ($char in $chars) {
                [void]$different.Add($char)
                if ([char]::IsLetter($char)) { $letters++ }
                if ([char]::IsDigit($char)) { $digits++ }
                if ($char -eq [char]' ') { $spaces++; $run = 0 } else { $run++; if ($run -eq 3) { $words++ } }
            }
            if ($spaces -gt 0 -and $words -lt 6) { return "it has $words words of 3 letters or more; 6 are needed" }
            if ($spaces -eq 0 -and $chars.Length -lt 20) { return "it has $($chars.Length) characters; 20 are needed, or 6 words with spaces" }
            if ($spaces -eq 0 -and ($letters -eq 0 -or $digits -eq 0)) { return 'without spaces it needs both letters and digits' }
            if ($different.Count -lt 10) { return 'it repeats the same few characters' }
            return ''
        } finally { [Array]::Clear($chars, 0, $chars.Length) }
    }

    # A new P-256 key pair that exists in memory only.
    static [System.Security.Cryptography.ECDsaCng] Make() {
        # Asked for by its curve, not by a key name: an empty name given to
        # CngKey.Create would save the key in Windows' key store.
        return [SealedKey]::InMemory([System.Security.Cryptography.ECDsa]::Create([System.Security.Cryptography.ECCurve+NamedCurves]::nistP256))
    }

    static [System.Security.Cryptography.ECDsaCng] InMemory([System.Security.Cryptography.ECDsa] $key) {
        if ($key -isnot [System.Security.Cryptography.ECDsaCng] -or -not $key.Key.IsEphemeral) {
            $key.Dispose()
            throw 'Windows did not keep the key in memory only. Stopped.'
        }
        return $key
    }

    # The public key as 128 hex digits, X then Y.
    static [string] PublicHex([System.Security.Cryptography.ECDsa] $key) {
        $point = $key.ExportParameters($false).Q
        return [BitConverter]::ToString([byte[]]($point.X + $point.Y)).Replace('-', '').ToLowerInvariant()
    }

    static [System.Security.Cryptography.ECParameters] Parameters([string] $publicHex) {
        if ($publicHex -notmatch '^[0-9a-fA-F]{128}$') { throw 'A public key is 128 hex digits.' }
        $bytes = [byte[]]::new(64)
        for ($i = 0; $i -lt 64; $i++) { $bytes[$i] = [Convert]::ToByte($publicHex.Substring(2 * $i, 2), 16) }
        $point = [System.Security.Cryptography.ECPoint]::new()
        $point.X = [byte[]]$bytes[0..31]
        $point.Y = [byte[]]$bytes[32..63]
        $parameters = [System.Security.Cryptography.ECParameters]::new()
        $parameters.Curve = [System.Security.Cryptography.ECCurve+NamedCurves]::nistP256
        $parameters.Q = $point
        return $parameters
    }

    # Whether the signature over the bytes is by the key of that public half.
    static [bool] Verifies([string] $publicHex, [byte[]] $bytes, [byte[]] $signature) {
        $key = [System.Security.Cryptography.ECDsa]::Create([SealedKey]::Parameters($publicHex))
        try { return $key.VerifyData($bytes, $signature, [System.Security.Cryptography.HashAlgorithmName]::SHA256) }
        finally { $key.Dispose() }
    }

    # The two keys a password gives with a salt: encrypting, then checking.
    static [byte[][]] Derived([securestring] $password, [byte[]] $salt) {
        $chars = [SealedKey]::PasswordChars($password)
        $typed = [System.Text.Encoding]::UTF8.GetBytes($chars)
        [Array]::Clear($chars, 0, $chars.Length)
        $base = [byte[]]::new(32)
        try {
            $stretch = [System.Security.Cryptography.Rfc2898DeriveBytes]::new($typed, $salt, [SealedKey]::Rounds, [System.Security.Cryptography.HashAlgorithmName]::SHA256)
            $base = $stretch.GetBytes(32)
            $stretch.Dispose()
            $mac = [System.Security.Cryptography.HMACSHA256]::new($base)
            $encrypt = $mac.ComputeHash([System.Text.Encoding]::ASCII.GetBytes('encrypt'))
            $check = $mac.ComputeHash([System.Text.Encoding]::ASCII.GetBytes('check'))
            $mac.Dispose()
            return [byte[][]]@($encrypt, $check)
        } finally {
            [Array]::Clear($typed, 0, $typed.Length)
            [Array]::Clear($base, 0, $base.Length)
        }
    }

    static [string] Check([byte[]] $key, [string] $lines) {
        $mac = [System.Security.Cryptography.HMACSHA256]::new($key)
        try { return [Convert]::ToBase64String($mac.ComputeHash([System.Text.Encoding]::ASCII.GetBytes($lines))) }
        finally { $mac.Dispose() }
    }

    # The text of a key file.
    static [string] Seal([System.Security.Cryptography.ECDsa] $key, [securestring] $password, [string] $kind) {
        $salt = [byte[]]::new(32)
        $random = [System.Security.Cryptography.RandomNumberGenerator]::Create()
        $random.GetBytes($salt)
        $random.Dispose()
        $keys = [SealedKey]::Derived($password, $salt)
        $secret = $key.ExportParameters($true).D
        $aes = [System.Security.Cryptography.Aes]::Create()
        try {
            $aes.Mode = 'CBC'; $aes.Padding = 'PKCS7'; $aes.Key = $keys[0]
            $aes.GenerateIV()
            $encryptor = $aes.CreateEncryptor()
            $data = $encryptor.TransformFinalBlock($secret, 0, $secret.Length)
            $encryptor.Dispose()
            $made = [DateTime]::Now.ToString('yyyy-MM-dd', [System.Globalization.CultureInfo]::InvariantCulture)
            $lines = "$kind 1`npublic = $([SealedKey]::PublicHex($key))`nmade = $made`n" +
                "salt = $([Convert]::ToBase64String($salt))`niv = $([Convert]::ToBase64String($aes.IV))`n" +
                "data = $([Convert]::ToBase64String($data))`n"
            return $lines + "check = $([SealedKey]::Check($keys[1], $lines))`n"
        } finally {
            $aes.Dispose()
            [Array]::Clear($secret, 0, $secret.Length)
            [Array]::Clear($keys[0], 0, 32)
            [Array]::Clear($keys[1], 0, 32)
        }
    }

    # The key in the file at the path, or null when the password is wrong or
    # the file was changed.
    static [System.Security.Cryptography.ECDsaCng] Open([string] $path, [securestring] $password, [string] $kind) {
        $text = [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::ASCII).Replace("`r`n", "`n")
        $shape = "\A((?<kind>[a-z-]+) 1`npublic = (?<public>[0-9a-f]{128})`nmade = [0-9-]{10}`n" +
            "salt = (?<salt>[A-Za-z0-9+/=]+)`niv = (?<iv>[A-Za-z0-9+/=]+)`ndata = (?<data>[A-Za-z0-9+/=]+)`n)" +
            "check = (?<check>[A-Za-z0-9+/=]+)`n\z"
        $found = [regex]::Match($text, $shape)
        if (-not $found.Success) { throw "$path is not a key file, or it is damaged." }
        if ($found.Groups['kind'].Value -cne $kind) { throw "$path is a '$($found.Groups['kind'].Value)' file, not a '$kind' file." }
        $keys = [SealedKey]::Derived($password, [Convert]::FromBase64String($found.Groups['salt'].Value))
        $secret = [byte[]]::new(0)
        $aes = [System.Security.Cryptography.Aes]::Create()
        try {
            if ([SealedKey]::Check($keys[1], $found.Groups[1].Value) -cne $found.Groups['check'].Value) { return $null }
            $aes.Mode = 'CBC'; $aes.Padding = 'PKCS7'; $aes.Key = $keys[0]
            $aes.IV = [Convert]::FromBase64String($found.Groups['iv'].Value)
            $data = [Convert]::FromBase64String($found.Groups['data'].Value)
            $decryptor = $aes.CreateDecryptor()
            $secret = $decryptor.TransformFinalBlock($data, 0, $data.Length)
            $decryptor.Dispose()
            $parameters = [SealedKey]::Parameters($found.Groups['public'].Value)
            $parameters.D = $secret
            return [SealedKey]::InMemory([System.Security.Cryptography.ECDsa]::Create($parameters))
        } finally {
            $aes.Dispose()
            [Array]::Clear($secret, 0, $secret.Length)
            [Array]::Clear($keys[0], 0, 32)
            [Array]::Clear($keys[1], 0, 32)
        }
    }

    # Whether the file opens with the password and holds the private half of
    # that public key.
    static [bool] Holds([string] $path, [securestring] $password, [string] $kind, [string] $publicHex) {
        $key = [SealedKey]::Open($path, $password, $kind)
        if ($null -eq $key) { return $false }
        try {
            $probe = [System.Text.Encoding]::ASCII.GetBytes('a key file is checked')
            $signature = $key.SignData($probe, [System.Security.Cryptography.HashAlgorithmName]::SHA256)
            return [SealedKey]::Verifies($publicHex, $probe, $signature)
        } finally { $key.Dispose() }
    }

    # Write a new file, never over another one, and through to the disk.
    static [void] WriteNew([string] $path, [byte[]] $bytes) {
        $file = [System.IO.FileStream]::new($path, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write)
        try { $file.Write($bytes, 0, $bytes.Length); $file.Flush($true) } finally { $file.Dispose() }
    }
}

# The two public keys a file states, each 128 hex digits or empty.
function Read-PublicKeys([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "There are no public keys at $Path." }
    Get-KeysInText ([System.IO.File]::ReadAllText($Path)) $Path
}

function Get-KeysInText([string]$Text, [string]$Name) {
    $keys = @{}
    foreach ($constant in 'IN_USE', 'SPARE') {
        $found = [regex]::Matches($Text, "(?m)^const $constant`: &str = `"([0-9a-f]{128}|)`";")
        if ($found.Count -ne 1) { throw "$Name does not state $constant once, as a key or empty." }
        $keys[$constant] = $found[0].Groups[1].Value
    }
    $keys
}

# Both public keys alone, as Read-PublicKeys reads them.
function Format-PublicKeys([string]$InUse, [string]$Spare) {
    "const IN_USE: &str = `"$InUse`";`nconst SPARE: &str = `"$Spare`";`n"
}

# Write both public keys into the file, the rest of it kept as it is.
function Write-PublicKeys([string]$Path, [string]$InUse, [string]$Spare) {
    $text = [System.IO.File]::ReadAllText($Path)
    $text = $text -creplace '(?m)^const IN_USE: &str = "[0-9a-f]*";', "const IN_USE: &str = `"$InUse`";"
    $text = $text -creplace '(?m)^const SPARE: &str = "[0-9a-f]*";', "const SPARE: &str = `"$Spare`";"
    [System.IO.File]::WriteAllText($Path, $text, [System.Text.UTF8Encoding]::new($false))
}

# Where everything is: the real places, or a practice folder's own. A practice
# folder that is itself a repository has its tags and commits checked too.
function Get-KeyPlaces([string]$Root, [string]$Practice) {
    if (-not $Practice) {
        return @{
            Kind = 'hexway-update-key'; Prefix = 'hexway-key'
            Folder = Join-Path $env:USERPROFILE 'hexway-keys'
            Store = Join-Path $env:APPDATA 'Hexway-signing'
            PublicKeys = Join-Path $Root 'src\platform\update_trust\public_keys.rs'
            BuiltKeys = 'update-keys.txt'; Repository = $Root
            KeysPath = 'src/platform/update_trust/public_keys.rs'
            Committed = 'scripts/sealed-key.ps1', 'scripts/release-checks.ps1', 'scripts/make-update-keys.ps1',
                'scripts/sign-release.ps1', 'scripts/release.ps1', 'src/platform/update_trust'
        }
    }
    $Practice = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Practice)
    Assert-OutsideRepository $Root $Practice
    @{
        Kind = 'hexway-practice-key'; Prefix = 'practice-key'; Practice = $Practice
        Folder = Join-Path $Practice 'this-pc'
        Drive = Join-Path $Practice 'removable-drive'
        Store = Join-Path $Practice 'saved-password'
        PublicKeys = Join-Path $Practice 'practice-public-keys.txt'
        BuiltKeys = 'practice-update-keys.txt'
        Repository = $(if (Test-Path -LiteralPath (Join-Path $Practice '.git')) { $Practice })
        KeysPath = 'practice-public-keys.txt'; Committed = @('practice-public-keys.txt')
    }
}

function Assert-OutsideRepository([string]$Root, [string]$Folder) {
    if (($Folder.TrimEnd('\') + '\').StartsWith($Root.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Folder is inside the repository. Keys stay outside it."
    }
}

# The name of a key's file, from the first digits of its public key.
function Get-KeyFileName($Places, [string]$PublicHex) {
    '{0}-{1}.key' -f $Places.Prefix, $PublicHex.Substring(0, 8)
}

# The mark make-update-keys.ps1 leaves beside a new main key until its password
# is saved.
function Get-UnsavedMark([string]$KeyPath) { "$KeyPath.password-not-saved" }

# Save the main key's path and its password, and take the mark away. Without a key of its own,
# ConvertFrom-SecureString encrypts with Windows' data protection: only this
# Windows account on this PC opens it.
function Save-Signing($Places, [string]$KeyPath, [securestring]$Password) {
    New-Item -ItemType Directory -Force -Path $Places.Store | Out-Null
    $Password | ConvertFrom-SecureString | Set-Content -LiteralPath (Join-Path $Places.Store 'password.dpapi') -Encoding ASCII
    @{ keyPath = $KeyPath } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Places.Store 'config.json') -Encoding UTF8
    $mark = Get-UnsavedMark $KeyPath
    if (Test-Path -LiteralPath $mark) { Remove-Item -LiteralPath $mark -Force }
}
