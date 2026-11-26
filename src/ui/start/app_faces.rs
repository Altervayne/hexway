//! What stands for an app the person chose an icon for, wherever Hexway
//! shows that app: a picture, decoded square for whatever box it is drawn
//! in, or a glyph or letters on the plate an app's initial takes. A tile
//! takes the app's icon through its own look; the rest ask here.

// -- Crate Imports --
use super::apps::StartApp;
use super::icons::IconOf;
use super::tile_face::icon_fit;
use super::tiles::TileGlyph;
use crate::config::{AppIcon, AppIconTarget, TileIcon, TileTarget, app_icon_for};
use crate::ui::ModuleLogo;
use crate::ui::copy::upper_letter;
use crate::ui::glyphs::glyph_tokens::glyph_for_token;

/// What shows for an app in place of its own icon.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum AppFace {
    /// The person's picture, as an icon to ask for and draw.
    Picture(IconOf),
    /// A glyph or letters on a plate.
    Glyph(TileGlyph),
}

/// What shows for the app or program `target`, when the person chose an
/// icon for it.
pub(super) fn app_face(icons: &[AppIcon], target: &AppIconTarget) -> Option<AppFace> {
    let held = app_icon_for(icons, target)?;
    Some(match &held.icon {
        TileIcon::Image(name) => AppFace::Picture(IconOf::AppPicture {
            name: name.clone(),
            fit: icon_fit(held.shape),
        }),
        TileIcon::Glyph(token) => AppFace::Glyph(TileGlyph::Glyph(glyph_for_token(token.as_str())?)),
        TileIcon::Letters(letters) => {
            let mut characters = letters.chars().map(upper_letter);
            let first = characters.next()?;
            AppFace::Glyph(match characters.next() {
                Some(second) => TileGlyph::Pair(first, second),
                None => TileGlyph::Letter(first),
            })
        }
    })
}

/// What shows for the app an icon is of, when the person chose one for it.
pub(super) fn face_of_icon(icons: &[AppIcon], of: &IconOf) -> Option<AppFace> {
    let target = match of {
        IconOf::App(name) => AppIconTarget::App(name.clone()),
        IconOf::Path(path) => AppIconTarget::Path(path.clone()),
        _ => return None,
    };
    app_face(icons, &target)
}

/// The module logo `app` shows in place of the shell's icon: its module's,
/// unless the person chose a face for the app, which wins.
pub(super) fn shown_module_logo(icons: &[AppIcon], app: &StartApp) -> Option<ModuleLogo> {
    let chosen = face_of_icon(icons, &IconOf::App(app.parsing_name.clone()));
    app.module.filter(|_| chosen.is_none())
}

/// The icon and the glyph an app shows: `icon` and `glyph` as they are, or
/// the person's choice in their place.
pub(super) fn shown_face(
    icons: &[AppIcon],
    icon: Option<IconOf>,
    glyph: TileGlyph,
) -> (Option<IconOf>, TileGlyph) {
    match icon.as_ref().and_then(|of| face_of_icon(icons, of)) {
        Some(AppFace::Picture(picture)) => (Some(picture), glyph),
        Some(AppFace::Glyph(chosen)) => (None, chosen),
        None => (icon, glyph),
    }
}

/// The icon a window button asks for, and the glyph or letters it shows in
/// its place when the person chose those for its app.
pub fn button_face(icons: &[AppIcon], icon: Option<IconOf>) -> (Option<IconOf>, Option<TileGlyph>) {
    match icon.as_ref().and_then(|of| face_of_icon(icons, of)) {
        Some(AppFace::Picture(picture)) => (Some(picture), None),
        Some(AppFace::Glyph(glyph)) => (None, Some(glyph)),
        None => (icon, None),
    }
}

/// The app icon target a tile target is, for the picker's "everywhere".
pub(super) fn target_of(target: Option<&TileTarget>) -> Option<AppIconTarget> {
    target.and_then(AppIconTarget::of_tile)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppFace, face_of_icon, shown_module_logo};
    use crate::config::store_from_text;
    use crate::ui::ModuleLogo;
    use crate::ui::start::apps::StartApp;
    use crate::ui::start::icons::IconOf;
    use crate::ui::start::tiles::TileGlyph;

    #[test]
    fn a_module_program_shows_its_logo_unless_the_person_chose_a_face_for_it() {
        let app = |parsing_name: &str| StartApp {
            name: "Hexpick".to_owned(),
            parsing_name: parsing_name.to_owned(),
            link_target: None,
            module: Some(ModuleLogo::Hexpick),
            is_new: false,
            jump_id: String::new(),
        };
        let store = store_from_text("[app_icon.a]\ntarget = app:Pkg!App\nicon = letters:ab\n");
        let icons = store.start().app_icons();
        assert_eq!(shown_module_logo(icons, &app("other")), Some(ModuleLogo::Hexpick));
        assert_eq!(shown_module_logo(icons, &app("pkg!app")), None, "the chosen face wins");
    }

    #[test]
    fn an_app_with_a_chosen_icon_shows_it_and_another_keeps_its_own() {
        let store = store_from_text(
            "[app_icon.a]\ntarget = app:Pkg!App\nicon = letters:ab\n\n\
             [app_icon.b]\ntarget = path:C:/x.exe\nicon = image:9f3c0a17e2b4d861.png\n",
        );
        let icons = store.start().app_icons();
        let app = face_of_icon(icons, &IconOf::App("pkg!app".to_owned()));
        assert_eq!(app, Some(AppFace::Glyph(TileGlyph::Pair('A', 'B'))));
        let path = face_of_icon(icons, &IconOf::Path("c:/X.exe".to_owned()));
        assert!(matches!(path, Some(AppFace::Picture(IconOf::AppPicture { .. }))));
        assert_eq!(face_of_icon(icons, &IconOf::App("other".to_owned())), None);
    }
}
