//! The record classes `settings.ini` holds, in one table: each class's token,
//! and for a child the parent its header names. Every question of the shape
//! "is this section a record", "which class", and "which record is its parent
//! by header" goes through here, so a class missing from the table cannot be
//! taken for a singleton and gain a ghost header. The class is the text before
//! the first dot, matched exactly and ignoring ASCII case, so `hive`,
//! `hive_member` and `hive_arrangement` never collide.

// -- Crate Imports --
use super::start::is_record_id;

// ###########
// # Classes #
// ###########

/// Every record class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::config) enum RecordClass {
    Page,
    Folder,
    Tile,
    Label,
    Container,
    Tab,
    Command,
    Routine,
    RoutineStep,
    HiddenApp,
    Pin,
    Screen,
    Bar,
    Hive,
    HiveMember,
    HiveArrangement,
    Preset,
    AppIcon,
    TrayIcon,
    RingItem,
    RingInner,
}

/// Which part of the file a class belongs to, for naming where it lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::config) enum RecordPart {
    Start,
    Bar,
    Screens,
    Hives,
    Look,
    Ring,
}

/// One row: the class, its token, the class its header names as parent, and
/// its part.
struct ClassRow {
    class: RecordClass,
    token: &'static str,
    header_parent: Option<RecordClass>,
    part: RecordPart,
}

const CLASSES: [ClassRow; 21] = [
    row(RecordClass::Page, "page", None, RecordPart::Start),
    row(RecordClass::Folder, "folder", None, RecordPart::Start),
    row(RecordClass::Tile, "tile", None, RecordPart::Start),
    row(RecordClass::Label, "label", None, RecordPart::Start),
    row(RecordClass::Container, "container", None, RecordPart::Start),
    row(RecordClass::Tab, "tab", None, RecordPart::Start),
    row(RecordClass::Command, "command", None, RecordPart::Start),
    row(RecordClass::Routine, "routine", None, RecordPart::Start),
    row(
        RecordClass::RoutineStep,
        "routine_step",
        Some(RecordClass::Routine),
        RecordPart::Start,
    ),
    row(
        RecordClass::HiddenApp,
        "hidden_app",
        None,
        RecordPart::Start,
    ),
    row(RecordClass::Pin, "pin", None, RecordPart::Bar),
    row(RecordClass::Screen, "screen", None, RecordPart::Screens),
    row(RecordClass::Bar, "bar", None, RecordPart::Screens),
    row(RecordClass::Hive, "hive", None, RecordPart::Hives),
    row(
        RecordClass::HiveMember,
        "hive_member",
        Some(RecordClass::Hive),
        RecordPart::Hives,
    ),
    row(
        RecordClass::HiveArrangement,
        "hive_arrangement",
        Some(RecordClass::Hive),
        RecordPart::Hives,
    ),
    row(RecordClass::Preset, "preset", None, RecordPart::Look),
    row(RecordClass::AppIcon, "app_icon", None, RecordPart::Look),
    row(RecordClass::TrayIcon, "tray_icon", None, RecordPart::Bar),
    row(RecordClass::RingItem, "ring_item", None, RecordPart::Ring),
    row(
        RecordClass::RingInner,
        "ring_inner",
        Some(RecordClass::RingItem),
        RecordPart::Ring,
    ),
];

const fn row(
    class: RecordClass,
    token: &'static str,
    header_parent: Option<RecordClass>,
    part: RecordPart,
) -> ClassRow {
    ClassRow {
        class,
        token,
        header_parent,
        part,
    }
}

impl RecordClass {
    fn row(self) -> &'static ClassRow {
        CLASSES
            .iter()
            .find(|row| row.class == self)
            .expect("every class has a row")
    }

    pub(in crate::config) fn token(self) -> &'static str {
        self.row().token
    }

    pub(in crate::config) fn part(self) -> RecordPart {
        self.row().part
    }
}

// ###########
// # Queries #
// ###########

/// The class a section name belongs to, from the text before its first dot.
pub(in crate::config) fn record_class_of(name: &str) -> Option<RecordClass> {
    let (class_text, _) = name.split_once('.')?;
    CLASSES
        .iter()
        .find(|row| class_text.eq_ignore_ascii_case(row.token))
        .map(|row| row.class)
}

/// Whether a section name is shaped like a record of any class, whatever its
/// id: such a section is never a singleton, so a key is never set into one the
/// file does not hold.
pub(in crate::config) fn is_record_name(name: &str) -> bool {
    record_class_of(name).is_some()
}

/// The class token of a record name, such as `tile`.
pub(in crate::config) fn record_class_token(name: &str) -> Option<&'static str> {
    record_class_of(name).map(RecordClass::token)
}

/// The parent a child's header names, as a full section name in lower case:
/// `routine.5e6f` for `[routine_step.5e6f.a0b1]`, `hive.writing` for
/// `[hive_member.writing.notes]`. `None` for a class with no header parent or
/// a header that names no usable id.
pub(in crate::config) fn header_parent(name: &str) -> Option<String> {
    let parent_class = record_class_of(name)?.row().header_parent?;
    let (_, rest) = name.split_once('.')?;
    let (parent_id, _) = rest.split_once('.')?;
    is_record_id(parent_id).then(|| {
        format!(
            "{}.{}",
            parent_class.token(),
            parent_id.to_ascii_lowercase()
        )
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecordClass, RecordPart, header_parent, is_record_name, record_class_of};

    #[test]
    fn every_class_classifies_ignoring_case_and_lookalikes_never_collide() {
        for (name, class) in [
            ("page.a", RecordClass::Page),
            ("TILE.a", RecordClass::Tile),
            ("routine.a", RecordClass::Routine),
            ("routine_step.a.b", RecordClass::RoutineStep),
            ("hidden_app.a", RecordClass::HiddenApp),
            ("Pin.66aa77bb", RecordClass::Pin),
            ("screen.3fa2", RecordClass::Screen),
            ("BAR.7c21e0aa", RecordClass::Bar),
            ("hive.writing", RecordClass::Hive),
            ("hive_member.writing.notes", RecordClass::HiveMember),
            ("Ring_Item.a1", RecordClass::RingItem),
            ("ring_inner.a1.b1", RecordClass::RingInner),
            ("HIVE_ARRANGEMENT.writing.a0", RecordClass::HiveArrangement),
        ] {
            assert_eq!(record_class_of(name), Some(class), "{name}");
            assert!(is_record_name(name));
        }
        for name in [
            "look",
            "window_list",
            "hives",
            "screens",
            "bar",
            "pins.x",
            "hivemember.a",
            "\\\\.\\DISPLAY1",
        ] {
            assert_eq!(record_class_of(name), None, "{name}");
        }
        assert_eq!(RecordClass::Pin.part(), RecordPart::Bar);
        assert_eq!(RecordClass::HiveArrangement.part(), RecordPart::Hives);
    }

    #[test]
    fn children_name_their_parent_by_header_and_others_name_none() {
        assert_eq!(
            header_parent("routine_step.5E6F.a0").as_deref(),
            Some("routine.5e6f")
        );
        assert_eq!(
            header_parent("hive_member.Writing.notes").as_deref(),
            Some("hive.writing")
        );
        assert_eq!(
            header_parent("hive_arrangement.writing.a0").as_deref(),
            Some("hive.writing")
        );
        assert_eq!(header_parent("ring_inner.A2.b1").as_deref(), Some("ring_item.a2"));
        for name in [
            "tile.a",
            "hive.writing",
            "routine_step.only",
            "hive_member..x",
            "pin.a",
        ] {
            assert_eq!(header_parent(name), None, "{name}");
        }
    }
}
