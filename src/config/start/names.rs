//! Start record names: `[<class>.<id>]`, and `[routine_step.<routine>.<step>]`
//! for a step, so a step always names the routine it belongs to. The class is
//! the text before the first dot, matched exactly and ignoring ASCII case, so
//! `routine` and `routine_step` can never collide. An id is 1 to 40 of
//! `a-z 0-9 - _`, compared ignoring ASCII case.

// ###########
// # Classes #
// ###########

/// The Start record classes `settings.ini` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::config) enum StartClass {
    Page,
    Folder,
    Tile,
    Label,
    /// A tab panel.
    Container,
    Tab,
    Command,
    Routine,
    RoutineStep,
    HiddenApp,
}

impl StartClass {
    const TOKENS: [(StartClass, &'static str); 10] = [
        (StartClass::Page, "page"),
        (StartClass::Folder, "folder"),
        (StartClass::Tile, "tile"),
        (StartClass::Label, "label"),
        (StartClass::Container, "container"),
        (StartClass::Tab, "tab"),
        (StartClass::Command, "command"),
        (StartClass::Routine, "routine"),
        (StartClass::RoutineStep, "routine_step"),
        (StartClass::HiddenApp, "hidden_app"),
    ];

    pub(in crate::config) fn token(self) -> &'static str {
        Self::TOKENS
            .iter()
            .find(|(class, _)| *class == self)
            .map_or("", |(_, token)| token)
    }

    /// Whether a class makes up a layout: what Start's Reset removes.
    pub(in crate::config) fn is_layout(self) -> bool {
        matches!(
            self,
            StartClass::Page
                | StartClass::Folder
                | StartClass::Tile
                | StartClass::Label
                | StartClass::Container
                | StartClass::Tab
        )
    }

    /// Whether a record of the class, whatever its health, keeps the first
    /// tiles from showing: a page, a folder or a tile. A file left holding
    /// only labels or tab panels (an older build's Reset leaves them) shows
    /// the first tiles rather than an empty Start.
    pub(in crate::config) fn holds_tiles(self) -> bool {
        matches!(
            self,
            StartClass::Page | StartClass::Folder | StartClass::Tile
        )
    }
}

/// The class a section name belongs to, from the text before its first dot.
pub(in crate::config) fn start_class_of(name: &str) -> Option<StartClass> {
    let (class_text, _) = name.split_once('.')?;
    StartClass::TOKENS
        .iter()
        .find(|(_, token)| class_text.eq_ignore_ascii_case(token))
        .map(|(class, _)| *class)
}

// ###############
// # Record name #
// ###############

/// A usable record name: its class, its id in lower case, and for a step the
/// routine it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::config) struct RecordName {
    pub(in crate::config) class: StartClass,
    pub(in crate::config) id: String,
    pub(in crate::config) routine: Option<String>,
}

/// Parse a record name: `None` when it is not a Start class at all, `Some(Err)`
/// when the class is one but the rest is not a usable name.
pub(in crate::config) fn parse_record_name(name: &str) -> Option<Result<RecordName, ()>> {
    let class = start_class_of(name)?;
    let rest = name.split_once('.').map_or("", |(_, rest)| rest);
    let parsed = if class == StartClass::RoutineStep {
        match rest.split_once('.') {
            Some((routine, step)) if is_id(routine) && is_id(step) => Ok(RecordName {
                class,
                id: step.to_ascii_lowercase(),
                routine: Some(routine.to_ascii_lowercase()),
            }),
            _ => Err(()),
        }
    } else if is_id(rest) {
        Ok(RecordName {
            class,
            id: rest.to_ascii_lowercase(),
            routine: None,
        })
    } else {
        Err(())
    };
    Some(parsed)
}

/// Whether text is a usable id.
pub(in crate::config) fn is_id(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// A reference to a record of `class`, such as `page.0c1d2e3f`: its id in
/// lower case, or `None` when the text names another class or no usable id.
pub(in crate::config) fn parse_reference(text: &str, class: StartClass) -> Option<String> {
    let (class_text, id) = text.trim().split_once('.')?;
    (class_text.eq_ignore_ascii_case(class.token()) && is_id(id)).then(|| id.to_ascii_lowercase())
}

/// A step's `member`: `hive_member.<hive>.<member>`, in lower case.
pub(in crate::config) fn parse_member(value: &str) -> Result<String, &'static str> {
    let mut parts = value.split('.');
    let named = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(class), Some(hive), Some(member), None) => {
            class.eq_ignore_ascii_case("hive_member") && is_id(hive) && is_id(member)
        }
        _ => false,
    };
    named
        .then(|| value.to_ascii_lowercase())
        .ok_or("hive_member.<hive>.<member>")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartClass, parse_record_name, parse_reference, start_class_of};

    #[test]
    fn every_class_parses_ignoring_case_and_ids_are_lower_cased() {
        for (name, class, id) in [
            ("page.0c1d2e3f", StartClass::Page, "0c1d2e3f"),
            ("FOLDER.Media", StartClass::Folder, "media"),
            ("Tile.terminal", StartClass::Tile, "terminal"),
            ("command.c3d4e5f6", StartClass::Command, "c3d4e5f6"),
            ("routine.start_work", StartClass::Routine, "start_work"),
            ("hidden_app.90ab-12cd", StartClass::HiddenApp, "90ab-12cd"),
        ] {
            let parsed = parse_record_name(name)
                .expect("a Start class")
                .expect("a usable name");
            assert_eq!((parsed.class, parsed.id.as_str()), (class, id), "{name}");
            assert_eq!(parsed.routine, None);
        }
    }

    #[test]
    fn a_step_names_its_routine_and_routine_never_matches_routine_step() {
        let step = parse_record_name("routine_step.5E6F.a0b1")
            .unwrap()
            .unwrap();
        assert_eq!(step.class, StartClass::RoutineStep);
        assert_eq!(step.routine.as_deref(), Some("5e6f"));
        let routine = parse_record_name("routine.step").unwrap().unwrap();
        assert_eq!(routine.class, StartClass::Routine);
    }

    #[test]
    fn bad_names_are_start_records_that_cannot_be_used() {
        for name in [
            "tile.",
            "tile.my tile",
            "tile.caf\u{E9}",
            "routine_step.only",
            "routine_step.a.b.c",
            "page.12345678901234567890123456789012345678901",
        ] {
            assert_eq!(parse_record_name(name), Some(Err(())), "{name:?}");
            assert!(start_class_of(name).is_some());
        }
        for name in [
            "look",
            "launcher.Files",
            "tiles.x",
            "pagex.1",
            "\\\\.\\DISPLAY1",
        ] {
            assert_eq!(parse_record_name(name), None, "{name:?}");
        }
    }

    #[test]
    fn references_ignore_case_and_must_name_the_class() {
        assert_eq!(
            parse_reference("Page.ABC", StartClass::Page),
            Some("abc".to_owned())
        );
        assert_eq!(parse_reference("folder.abc", StartClass::Page), None);
        assert_eq!(parse_reference("page.", StartClass::Page), None);
    }

    #[test]
    fn a_member_is_a_hive_member_record_and_nothing_else() {
        use super::parse_member;
        assert_eq!(
            parse_member("Hive_Member.Writing.Notes").as_deref(),
            Ok("hive_member.writing.notes")
        );
        for value in [
            "hive.writing",
            "hive_member.writing",
            "hive_member.writing.notes.extra",
            "hivemember.writing.notes",
            "hive_member..notes",
            "hive_member.writing.no tes",
            "tile.a.b",
        ] {
            assert!(parse_member(value).is_err(), "{value}");
        }
    }
}
