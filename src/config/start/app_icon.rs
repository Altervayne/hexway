//! The person's icons for apps: `[app_icon.<id>]` records, each naming an
//! app (`app:` its AppsFolder name or AppUserModelID) or a program (`path:`)
//! and the icon Hexway shows for it wherever it shows that app, unless a
//! tile sets its own. A picture by content name, a glyph or letters, as a
//! tile's own icon is written, with the mask a picture takes. Nothing runs
//! from one, so it carries no trust. Two for one app: the first in file order
//! is used and the other reported.

// -- Crate Imports --
use super::appearance::{IconShape, TileAppearance, TileIcon};
use super::{StartProblem, StartRecordSink, StartRecords, TileTarget};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::settings::StoreOperation;
use crate::config::start::{IdDrawer, IdSource, is_record_id};
use crate::config::environment::expand_environment_variables;
use crate::config::values::non_empty_value;

/// The class token.
const APP_ICON_CLASS: &str = "app_icon";
/// The keys an app icon is written with.
pub(in crate::config) const APP_ICON_KEYS: [&str; 5] = ["target", "icon", "icon_shape", "image_focus", "image_zoom"];

/// What an app icon is for: an app or a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppIconTarget {
    App(String),
    Path(String),
}

impl AppIconTarget {
    /// The text `target` is written as.
    pub fn to_text(&self) -> String {
        match self {
            AppIconTarget::App(name) => TileTarget::App(name.clone()).to_text(),
            AppIconTarget::Path(path) => TileTarget::Path(path.clone()).to_text(),
        }
    }

    /// Whether `other` names the same app or program, ignoring case and with
    /// `%VAR%` expanded; a program's path also compares with its separators
    /// alike, so `%USERPROFILE%\x.exe` is the program a window runs from.
    pub fn same_as(&self, other: &AppIconTarget) -> bool {
        match (self, other) {
            (AppIconTarget::App(one), AppIconTarget::App(two)) => {
                one.eq_ignore_ascii_case(two)
                    || expand_environment_variables(one).eq_ignore_ascii_case(&expand_environment_variables(two))
            }
            (AppIconTarget::Path(one), AppIconTarget::Path(two)) => {
                one.eq_ignore_ascii_case(two) || comparable_path(one).eq_ignore_ascii_case(&comparable_path(two))
            }
            _ => false,
        }
    }

    /// The app icon target a tile's target is, when it opens an app or a
    /// program.
    pub fn of_tile(target: &TileTarget) -> Option<AppIconTarget> {
        match target {
            TileTarget::App(name) => Some(AppIconTarget::App(name.clone())),
            TileTarget::Path(path) => Some(AppIconTarget::Path(path.clone())),
            _ => None,
        }
    }
}

/// `path` as two spellings of one program compare: variables expanded,
/// forward slashes as backslashes, padding and a trailing separator gone.
fn comparable_path(path: &str) -> String {
    let expanded = expand_environment_variables(path.trim()).replace('/', "\\");
    expanded.trim_end_matches('\\').to_owned()
}

/// An icon the person chose for an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppIcon {
    /// The record, `app_icon.<id>`.
    pub record: String,
    pub target: AppIconTarget,
    pub icon: TileIcon,
    pub shape: IconShape,
}

/// `appearance` with the icon `icons` hold for `target` when it sets no
/// icon of its own.
pub(in crate::config) fn with_app_icon(
    icons: &[AppIcon],
    appearance: &TileAppearance,
    target: Option<&TileTarget>,
) -> TileAppearance {
    let held = target
        .and_then(AppIconTarget::of_tile)
        .and_then(|target| app_icon_for(icons, &target));
    match held {
        Some(held) if appearance.icon.is_none() => TileAppearance {
            icon: Some(held.icon.clone()),
            shape: held.shape,
            from_app: true,
            ..appearance.clone()
        },
        _ => appearance.clone(),
    }
}

/// Every usable app icon of `document`, the first for an app kept and the
/// rest reported.
pub(in crate::config) fn read_app_icons(document: &IniDocument, sink: &mut StartRecordSink<'_>) -> Vec<AppIcon> {
    let mut icons: Vec<AppIcon> = Vec::new();
    for section in document.sections() {
        if record_class_of(&section.name) != Some(RecordClass::AppIcon) {
            continue;
        }
        let Some(icon) = read_app_icon(section, sink) else {
            continue;
        };
        if icons.iter().any(|kept| kept.target.same_as(&icon.target)) {
            sink.problem(section, StartProblem::SecondAppIcon);
            continue;
        }
        icons.push(icon);
    }
    icons
}

fn read_app_icon(section: &IniSection, sink: &mut StartRecordSink<'_>) -> Option<AppIcon> {
    let id = section.name.split_once('.').map(|(_, id)| id)?;
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    for entry in section.entries() {
        if !APP_ICON_KEYS.iter().any(|key| entry.key.eq_ignore_ascii_case(key)) {
            sink.unknown_key(section, entry);
        }
    }
    let target = non_empty_value(section, "target")
        .and_then(|text| TileTarget::parse(&text).ok())
        .and_then(|target| AppIconTarget::of_tile(&target));
    let Some(target) = target else {
        sink.problem(section, StartProblem::AppIconWithoutApp);
        return None;
    };
    let appearance = TileAppearance::read(section);
    let Some(icon) = appearance.icon else {
        sink.problem(section, StartProblem::AppIconWithoutIcon);
        return None;
    };
    Some(AppIcon {
        record: section.name.to_ascii_lowercase(),
        target,
        icon,
        shape: appearance.shape,
    })
}

/// The icon `icons` hold for `target`.
pub fn app_icon_for<'a>(icons: &'a [AppIcon], target: &AppIconTarget) -> Option<&'a AppIcon> {
    icons.iter().find(|icon| icon.target.same_as(target))
}

/// The operations that show `icon` for `target` everywhere, or take the
/// app's own icon back when `icon` is `None`: the record held for it is
/// changed or removed, else one is added.
pub(in crate::config) fn app_icon_operations(
    records: &StartRecords,
    target: &AppIconTarget,
    icon: Option<(&TileIcon, IconShape)>,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Vec<StoreOperation> {
    let held = app_icon_for(records.app_icons(), target);
    let Some((icon, shape)) = icon else {
        return held
            .map(|held| {
                vec![StoreOperation::RemoveRecord {
                    section: held.record.clone(),
                }]
            })
            .unwrap_or_default();
    };
    let appearance = TileAppearance {
        icon: Some(icon.clone()),
        shape,
        ..TileAppearance::default()
    };
    let entries = appearance.entries();
    if let Some(held) = held {
        if held.icon == *icon && held.shape == shape {
            return Vec::new();
        }
        let mut operations: Vec<StoreOperation> = entries
            .iter()
            .map(|(key, value)| StoreOperation::SetKey {
                section: held.record.clone(),
                key: (*key).to_owned(),
                value: value.clone(),
            })
            .collect();
        if shape == IconShape::AsIs && held.shape != IconShape::AsIs {
            operations.push(StoreOperation::RemoveKey {
                section: held.record.clone(),
                key: "icon_shape".to_owned(),
            });
        }
        return operations;
    }
    let mut ids = IdDrawer::new(source, records.span_names(), held_ids);
    let section = format!("{APP_ICON_CLASS}.{}", ids.draw());
    let mut lines = vec![format!("[{section}]"), format!("target = {}", target.to_text())];
    lines.extend(entries.iter().map(|(key, value)| format!("{key} = {value}")));
    vec![StoreOperation::InsertRecord {
        section,
        lines,
        after: None,
    }]
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppIconTarget, app_icon_for, app_icon_operations};
    use crate::config::start::{IconShape, IdSource, TileIcon};
    use crate::config::store_from_text;

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn an_app_icon_reads_the_first_for_an_app_and_needs_an_app_and_an_icon() {
        let store = store_from_text(
            "[app_icon.a]\ntarget = app:Microsoft.WindowsTerminal\nicon = glyph:bolt\n\n\
             [app_icon.b]\ntarget = APP:microsoft.windowsterminal\nicon = letters:T\n\n\
             [app_icon.c]\ntarget = url:https://x\nicon = glyph:bolt\n\n\
             [app_icon.d]\ntarget = path:C:\\Tools\\x.exe\n",
        );
        let icons = store.start().app_icons();
        assert_eq!(icons.len(), 1);
        let terminal = AppIconTarget::App("microsoft.WindowsTerminal".to_owned());
        let found = app_icon_for(icons, &terminal).expect("the first");
        assert_eq!(found.icon, TileIcon::Glyph("bolt".to_owned()));
    }

    #[test]
    fn setting_adds_once_then_changes_and_resetting_removes() {
        let target = AppIconTarget::Path("C:\\Tools\\x.exe".to_owned());
        let icon = TileIcon::Letters("X".to_owned());
        let empty = store_from_text("");
        let added =
            app_icon_operations(empty.start(), &target, Some((&icon, IconShape::AsIs)), &mut Counting(7), &[]);
        let store = empty.with_operations(&added).expect("it applies").0;
        assert_eq!(store.start().app_icons().len(), 1);
        let picture = TileIcon::Image("9f3c0a17e2b4d861.png".to_owned());
        let circle = Some((&picture, IconShape::Circle));
        let changed = app_icon_operations(store.start(), &target, circle, &mut Counting(9), &[]);
        let store = store.with_operations(&changed).expect("it applies").0;
        let held = &store.start().app_icons()[0];
        assert_eq!((held.icon.clone(), held.shape), (picture, IconShape::Circle));
        let removed = app_icon_operations(store.start(), &target, None, &mut Counting(11), &[]);
        let store = store.with_operations(&removed).expect("it applies").0;
        assert!(store.start().app_icons().is_empty());
    }

    #[test]
    fn a_tile_with_its_own_icon_keeps_it_over_the_app_icon() {
        let store = store_from_text(
            "[page.p]\norder = 1\n\
             [tile.own]\nparent = page.p\norder = 1\ntarget = app:x\nicon = letters:O\n\
             [tile.bare]\nparent = page.p\norder = 2\ntarget = app:x\n\n\
             [app_icon.a]\ntarget = app:X\nicon = glyph:bolt\n",
        );
        let layout = crate::config::resolve_start_layout(store.start(), &[]);
        let icons: Vec<_> = layout.pages[0]
            .items
            .iter()
            .map(|item| match item {
                crate::config::StartItem::Tile(tile) => (tile.appearance.icon.clone(), tile.appearance.from_app),
                _ => panic!("a tile"),
            })
            .collect();
        assert_eq!(
            icons,
            [
                (Some(TileIcon::Letters("O".to_owned())), false),
                (Some(TileIcon::Glyph("bolt".to_owned())), true)
            ]
        );
    }

    #[test]
    fn a_program_path_matches_however_it_is_spelled() {
        let Some(profile) = std::env::var_os("USERPROFILE").map(|value| value.to_string_lossy().into_owned()) else {
            return;
        };
        let written = AppIconTarget::Path(r"%USERPROFILE%\Tools\X.exe".to_owned());
        let running = AppIconTarget::Path(format!(r"{profile}\tools\x.EXE"));
        assert!(written.same_as(&running));
        assert!(running.same_as(&written));
        assert!(AppIconTarget::Path("C:/Tools/x.exe".to_owned()).same_as(&AppIconTarget::Path(r"c:\tools\X.exe".to_owned())));
        assert!(!written.same_as(&AppIconTarget::Path(format!(r"{profile}\Tools\Y.exe"))));
        assert!(!written.same_as(&AppIconTarget::App(r"%USERPROFILE%\Tools\X.exe".to_owned())));
        let app = AppIconTarget::App(r"%USERPROFILE%\Apps\Stremio.exe".to_owned());
        assert!(app.same_as(&AppIconTarget::App(format!(r"{profile}\apps\stremio.exe"))));
    }
}
