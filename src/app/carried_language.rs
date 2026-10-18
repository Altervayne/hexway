//! The language the person chose in Setup, carried into Hexway's first run:
//! Setup writes it in `install.ini` only when it differs from the one Windows
//! shows; the installed Hexway reads it there when no `settings.ini` exists
//! yet, and writes it as the setting with the first-run file unless the
//! person set the language before then. A copy Setup did not install
//! carries nothing, and a tag Hexway has no text for is left.

// -- Crate Imports --
use crate::app::uninstall::{installed_record, is_installed_copy};
use crate::locale::{Catalog, is_language_tag};

/// The language Setup carried, when this is the installed copy and the
/// record names one Hexway has text for.
pub(in crate::app) fn carried_language() -> Option<&'static str> {
    if !is_installed_copy() {
        return None;
    }
    let tag = installed_record()?.language.filter(|tag| is_language_tag(tag))?;
    Catalog::bundled(&tag).map(Catalog::tag)
}
