//! The words of a made-up app's menus in both languages, for the pictures of
//! its entries on a top bar.

/// An app's words in one language: its name, its menu bar, a menu as label,
/// shortcut and what it is, and that menu's submenu.
pub(super) struct Words {
    pub(super) app: &'static str,
    pub(super) entries: [&'static str; 9],
    pub(super) menu: [(&'static str, &'static str, Kind); 9],
    pub(super) submenu: [&'static str; 3],
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Line,
    Ruled,
    Ticked,
    Dimmed,
    Opens,
}

pub(super) const ENGLISH: Words = Words {
    app: "Notepad++",
    entries: ["File", "Edit", "Search", "View", "Encoding", "Language", "Settings", "Tools", "Help"],
    menu: [
        ("Always on top", "", Kind::Ticked),
        ("Full screen", "F11", Kind::Line),
        ("Post-it", "F12", Kind::Dimmed),
        ("Zoom", "", Kind::Opens),
        ("Word wrap", "Ctrl+Alt+W", Kind::Ticked),
        ("Hide lines", "Alt+H", Kind::Ruled),
        ("Fold all", "Alt+0", Kind::Line),
        ("Document map", "", Kind::Line),
        ("Monitoring", "", Kind::Dimmed),
    ],
    submenu: ["Zoom in", "Zoom out", "Restore default zoom"],
};

pub(super) const FRENCH: Words = Words {
    app: "Notepad++",
    entries: ["Fichier", "\u{c9}dition", "Recherche", "Affichage", "Encodage", "Langage", "Param\u{e8}tres", "Outils", "Aide"],
    menu: [
        ("Toujours au premier plan", "", Kind::Ticked),
        ("Plein \u{e9}cran", "F11", Kind::Line),
        ("Post-it", "F12", Kind::Dimmed),
        ("Zoom", "", Kind::Opens),
        ("Retour \u{e0} la ligne", "Ctrl+Alt+W", Kind::Ticked),
        ("Masquer les lignes", "Alt+H", Kind::Ruled),
        ("Replier tout", "Alt+0", Kind::Line),
        ("Carte du document", "", Kind::Line),
        ("Surveillance", "", Kind::Dimmed),
    ],
    submenu: ["Zoom avant", "Zoom arri\u{e8}re", "Zoom par d\u{e9}faut"],
};
