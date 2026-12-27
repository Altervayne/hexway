//! A release's notes line by line, as the card and the details window both
//! read them: a line led by `- ` is a bullet, two more spaces before it put
//! it under the one above, and any other line is a heading.

const BULLET: &str = "- ";
const STEP: usize = 2;
/// The deepest a bullet stands; one further in stands there too.
const DEEPEST: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteLine<'notes> {
    Heading(&'notes str),
    /// `depth` is 0 for a bullet under no other.
    Bullet { depth: usize, text: &'notes str },
}

/// The lines of `notes`, the empty ones left out.
pub fn note_lines(notes: &str) -> impl Iterator<Item = NoteLine<'_>> {
    notes.lines().filter(|line| !line.trim().is_empty()).map(|line| {
        let text = line.trim();
        match text.strip_prefix(BULLET) {
            Some(bullet) => {
                let before = line.len() - line.trim_start().len();
                NoteLine::Bullet { depth: (before / STEP).min(DEEPEST), text: bullet.trim() }
            }
            None => NoteLine::Heading(text),
        }
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::card_extract;
    use super::{NoteLine, note_lines};
    use crate::config::scratch::ScratchDirectory;
    use std::process::Command;

    /// The notes as they stand on the release's page.
    const WRITTEN: &str = "Hexway - Release 1.5.0\r\n\r\n# What's New\r\n\r\n- **Wind down :** it rests. Off by default.\r\n\r\n\
        - New widgets :\r\n  - Clock\r\n\t- Moon\r\n    - Full\r\n- L\u{2019}app starts 2 ** 3 times faster\r\n- A fourth\r\n\r\n\
        # What's Improved\r\n\r\n- Less\r\n\r\n# What's Fixed\r\n\r\n- A stop\r\n";

    /// What `scripts/release-notes.ps1` makes of `notes`, or why it refuses.
    fn signed(name: &str, notes: &[u8]) -> Result<String, String> {
        let folder = ScratchDirectory::new(name);
        let from = folder.write("notes.md", notes);
        let to = folder.path.join("signed.txt");
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/release-notes.ps1");
        let command = format!(
            "$ErrorActionPreference = 'Stop'; try {{ . '{script}'; $lines = Read-ReleaseNotes '{}'; \
             [System.IO.File]::WriteAllText('{}', ($lines -join \"`n\")) }} catch {{ [Console]::Out.Write($_.Exception.Message); exit 1 }}",
            from.display(),
            to.display()
        );
        let windows = std::env::var("SystemRoot").expect("Windows names its folder");
        let ran = Command::new(format!(r"{windows}\System32\WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &command])
            .output()
            .expect("PowerShell runs");
        if ran.status.success() {
            return Ok(std::fs::read_to_string(to).expect("written"));
        }
        Err(String::from_utf8_lossy(&ran.stdout).into_owned())
    }

    #[test]
    fn a_release_s_page_is_signed_without_its_title_and_marks_and_reads_back_in_its_sections() {
        use NoteLine::{Bullet, Heading};
        let notes = signed("notes_page", WRITTEN.as_bytes()).expect("signed");
        let bullet = |depth, text| Bullet { depth, text };
        let expected = [
            Heading("What's New"),
            bullet(0, "Wind down : it rests. Off by default."),
            bullet(0, "New widgets :"),
            bullet(1, "Clock"),
            bullet(1, "Moon"),
            bullet(2, "Full"),
            bullet(0, "L\u{2019}app starts 2 ** 3 times faster"),
            bullet(0, "A fourth"),
            Heading("What's Improved"),
            bullet(0, "Less"),
            Heading("What's Fixed"),
            bullet(0, "A stop"),
        ];
        assert_eq!(note_lines(&notes).collect::<Vec<_>>(), expected);
        assert_eq!(card_extract(&notes), ["Wind down : it rests", "New widgets", "L\u{2019}app starts 2 ** 3 times faster"]);
    }

    #[test]
    fn notes_with_no_title_or_sections_are_signed_as_they_stand_and_a_refusal_is_plain() {
        for plain in ["- One.\n- Two.", "New\n- One.\n\nFixed\n- Two."] {
            assert_eq!(signed("notes_plain", plain.as_bytes()).as_deref(), Ok(plain));
        }
        let refused = |name, notes: &[u8]| signed(name, notes).expect_err("refused");
        assert!(refused("notes_control", b"- One\x07 two").contains("control character"));
        assert!(refused("notes_ansi", b"- L\x92app").contains("UTF-8"));
        assert!(refused("notes_empty", b"# New").contains("no line that begins with"));
    }
}
