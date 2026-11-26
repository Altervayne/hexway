//! How the uninstaller's window looks and speaks: it is Hexway reading its
//! own settings, so it takes the person's style, colours and language, as
//! `config.ini` and `settings.ini` resolve them. Settings it cannot read, or
//! written by a newer Hexway, give way to the defaults: premium, Corridor,
//! and the language Windows shows.

// -- Crate Imports --
use crate::app::installer_window::WindowLook;
use crate::app::theme_choice::{THEME_RULES, palette_for};
use crate::config::{
    BarContext, BarStyle, ConfigFile, StoreSource, default_config_path, default_settings_paths, load,
    load_settings, resolve_with,
};
use crate::locale::{Catalog, choose_language};
use crate::platform::{preferred_ui_languages, system_uses_light_theme};
use crate::render::theme::Palette;

/// The person's look, or the defaults.
pub(super) fn person_look() -> WindowLook {
    let windows = preferred_ui_languages();
    let catalog_for = |tag: Option<&str>| {
        Catalog::bundled(choose_language(tag, &windows).tag).unwrap_or_else(Catalog::english)
    };
    let session = load_settings(default_settings_paths().as_ref());
    let store = session.store();
    let usable = matches!(store.source(), StoreSource::Loaded | StoreSource::Absent) && store.unsupported_schema().is_none();
    if !usable {
        return WindowLook { catalog: catalog_for(None), style: BarStyle::Premium, palette: Palette::CORRIDOR };
    }
    let config_file = match default_config_path() {
        Some(path) => load(&path).0,
        None => ConfigFile::default(),
    };
    let context = BarContext {
        system_uses_light: system_uses_light_theme(),
        ..BarContext::default()
    };
    let resolved = resolve_with(store.look(), &config_file, &[], context, THEME_RULES);
    let look = &resolved.settings.look;
    WindowLook {
        catalog: catalog_for(resolved.settings.language.tag()),
        style: look.start_style,
        palette: palette_for(look),
    }
}
