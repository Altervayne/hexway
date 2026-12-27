# The release notes as they are signed. For sign-release.ps1 and
# release.ps1, which load this file. It does nothing when run alone.
#
# The file at -Path is the one GitHub shows; Hexway shows plain text, so the
# title line, the marks before a heading and the bold marks are taken off. The
# spaces before a bullet stay: two more put it under the one above.

# The lines to sign. Stops, with a message that names the line, on notes that
# installed Hexways would refuse.
function Read-ReleaseNotes([string]$Path) {
    try { $text = [System.IO.File]::ReadAllText($Path, [System.Text.UTF8Encoding]::new($false, $true)) }
    catch [System.Text.DecoderFallbackException] { throw "The notes are not saved as UTF-8: $Path. Save them again with that encoding." }
    $lines = @($text.Replace("`r`n", "`n").Trim("`n").Split("`n"))
    $heading = '^#{1,6} +'

    # A title is the first line, with the first section's heading right under it.
    $under = $lines | Select-Object -Skip 1 | Where-Object { $_.Trim() } | Select-Object -First 1
    if ($lines[0] -notmatch '^\s*- ' -and $under -match $heading) { $lines = @($lines | Select-Object -Skip 1) }

    $lines = @($lines | ForEach-Object {
        $line = $_ -replace $heading, '' -replace '\*\*(\S(?:.*?\S)?)\*\*', '$1'
        # A tab before a bullet is one step in.
        $before = [regex]::Match($line, '^[ \t]*').Value
        $before.Replace("`t", '  ') + $line.Substring($before.Length).TrimEnd()
    })
    foreach ($line in $lines) {
        if ($line -match '\p{Cc}') { throw "The notes have a tab or another control character inside this line: '$line'" }
    }
    if (-not ($lines -match '^- ')) { throw 'The notes have no line that begins with "- ".' }
    ($lines -join "`n").Trim("`n").Split("`n")
}
