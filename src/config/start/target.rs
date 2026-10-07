//! Typed targets: what a tile opens. A value shaped `command.<id>` or
//! `routine.<id>` is a reference; anything else splits at its first colon,
//! so `path:C:\x`, `url:https://x` and `app:Pkg!App` all parse cleanly. A
//! `%VAR%` in a path stays as written here and expands at use.

// -- Crate Imports --
use super::names::{StartClass, is_id, parse_reference};

// ##########
// # Target #
// ##########

/// What a tile opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileTarget {
    /// An All apps entry by its AppsFolder parsing name: an AUMID, or a
    /// known-folder-relative shortcut path.
    App(String),
    /// A file, folder or program.
    Path(String),
    Url(String),
    /// A quick command, by id.
    Command(String),
    /// A routine, by id.
    Routine(String),
    /// A Hexway action, by name.
    Builtin(String),
    /// A `config.ini` launcher, by its section name in lower case
    /// (`launcher.terminal`, or `launcher`).
    Launcher(String),
}

/// Why a written target is not one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::config) enum TargetFault {
    /// No kind Hexway knows; `drive` when the text starts like a drive path.
    UnknownKind { drive: bool },
    /// A kind with nothing after it, or a reference with no usable id.
    Empty,
}

impl TileTarget {
    /// The text `settings.ini` writes for the target, which parses back to it.
    pub fn to_text(&self) -> String {
        match self {
            TileTarget::App(name) => format!("app:{name}"),
            TileTarget::Path(path) => format!("path:{path}"),
            TileTarget::Url(url) => format!("url:{url}"),
            TileTarget::Command(id) => format!("command.{id}"),
            TileTarget::Routine(id) => format!("routine.{id}"),
            TileTarget::Builtin(name) => format!("builtin:{name}"),
            TileTarget::Launcher(section) => format!("config:{section}"),
        }
    }

    /// Parse a written target.
    pub(in crate::config) fn parse(raw_value: &str) -> Result<TileTarget, TargetFault> {
        let value = raw_value.trim();
        if let Some(id) = parse_reference(value, StartClass::Command) {
            return Ok(TileTarget::Command(id));
        }
        if let Some(id) = parse_reference(value, StartClass::Routine) {
            return Ok(TileTarget::Routine(id));
        }
        let Some((kind, rest)) = value.split_once(':') else {
            return Err(TargetFault::UnknownKind { drive: false });
        };
        let rest = rest.trim();
        let non_empty = |make: fn(String) -> TileTarget| {
            if rest.is_empty() {
                Err(TargetFault::Empty)
            } else {
                Ok(make(rest.to_owned()))
            }
        };
        match kind.to_ascii_lowercase().as_str() {
            "app" => non_empty(TileTarget::App),
            "path" => non_empty(TileTarget::Path),
            "url" => non_empty(TileTarget::Url),
            "builtin" if is_builtin_name(rest) => Ok(TileTarget::Builtin(rest.to_owned())),
            "builtin" => Err(TargetFault::Empty),
            "config" => parse_launcher(rest),
            _ => Err(TargetFault::UnknownKind {
                drive: kind.len() == 1 && kind.bytes().all(|byte| byte.is_ascii_alphabetic()),
            }),
        }
    }
}

/// A builtin action name: `[a-z0-9_]+`.
fn is_builtin_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// `config:launcher.<name>` or `config:launcher`, matched ignoring case.
fn parse_launcher(rest: &str) -> Result<TileTarget, TargetFault> {
    if rest.eq_ignore_ascii_case("launcher") {
        return Ok(TileTarget::Launcher("launcher".to_owned()));
    }
    match rest.split_once('.') {
        Some((prefix, name)) if prefix.eq_ignore_ascii_case("launcher") && !name.is_empty() => Ok(
            TileTarget::Launcher(format!("launcher.{}", name.to_lowercase())),
        ),
        _ if is_id(rest) => Err(TargetFault::UnknownKind { drive: false }),
        _ => Err(TargetFault::Empty),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TargetFault, TileTarget};

    #[test]
    fn every_form_parses_at_the_first_colon() {
        let cases = [
            (
                "app:Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
                TileTarget::App("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_owned()),
            ),
            (
                r"path:C:\Tools\x.exe",
                TileTarget::Path(r"C:\Tools\x.exe".to_owned()),
            ),
            (
                "PATH:%USERPROFILE%\\Dev",
                TileTarget::Path("%USERPROFILE%\\Dev".to_owned()),
            ),
            (
                "url:https://example.com/a:b",
                TileTarget::Url("https://example.com/a:b".to_owned()),
            ),
            (
                "builtin:hexway_config",
                TileTarget::Builtin("hexway_config".to_owned()),
            ),
            (
                "config:launcher.Terminal",
                TileTarget::Launcher("launcher.terminal".to_owned()),
            ),
            (
                "config:launcher",
                TileTarget::Launcher("launcher".to_owned()),
            ),
            ("command.C3D4", TileTarget::Command("c3d4".to_owned())),
            ("routine.5e6f", TileTarget::Routine("5e6f".to_owned())),
        ];
        for (text, expected) in cases {
            assert_eq!(TileTarget::parse(text), Ok(expected), "{text}");
        }
    }

    #[test]
    fn a_drive_letter_gets_the_hint_and_live_is_not_known() {
        assert_eq!(
            TileTarget::parse(r"C:\Tools\x.exe"),
            Err(TargetFault::UnknownKind { drive: true })
        );
        assert_eq!(
            TileTarget::parse("live:clock"),
            Err(TargetFault::UnknownKind { drive: false })
        );
        assert_eq!(
            TileTarget::parse("explorer.exe"),
            Err(TargetFault::UnknownKind { drive: false })
        );
        assert_eq!(TileTarget::parse("path:"), Err(TargetFault::Empty));
        assert_eq!(
            TileTarget::parse("builtin:Bad Name"),
            Err(TargetFault::Empty)
        );
    }
}
