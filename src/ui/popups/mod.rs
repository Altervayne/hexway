//! The window list's surfaces off the bar: the preview and the picker (an
//! app's windows, as cards with live thumbnails or as a list), a hive's card
//! (its members live in their zones), the menus, and the overflow list. A
//! preview never takes the focus; the others take it after the click or key
//! that opens them, and close on Esc, on a click away, or on any bar.

// Submodules.
mod access_keys;
mod action_row_draw;
mod app_menu;
mod app_menu_lines;
#[cfg(test)]
mod app_menu_lines_tests;
#[cfg(test)]
mod app_menu_tests;
#[cfg(test)]
mod badge_budget_tests;
mod badge_rows;
mod card_miniature;
mod card_draw;
mod card_toolbar;
mod cards;
#[cfg(test)]
mod copy_budget_tests;
mod flyout;
mod flyout_choose;
mod flyout_draw;
mod flyout_events;
mod flyout_fit;
mod flyout_glass;
mod flyout_icon_draw;
mod flyout_input;
mod flyout_kind;
mod flyout_levels;
mod flyout_submenu;
mod flyout_painter;
mod flyout_row_draw;
mod form_draw;
mod form_field_draw;
mod form_input;
mod form_sections;
#[cfg(test)]
mod glass_picture_tests;
#[cfg(test)]
mod glass_tests;
mod jump_row_draw;
mod menu_action;
mod name_field;
mod name_input;
mod placement_outlines;
mod preview_mode;
mod preview_sources;
mod quick_link;
#[cfg(test)]
mod quick_link_tests;
mod row_boxes;
mod rows;
mod thumbnail_holes;
mod volume_chip;
#[cfg(test)]
mod watch_budget_tests;

pub use app_menu::{AppMenuFacts, OtherScreen, Side, WindowAct, WindowBar, app_menu_rows};
pub use app_menu_lines::{AppLine, MenuWalk};
pub use card_miniature::{CardMiniature, CardZone};
pub use card_toolbar::{ThumbButtonShown, ThumbPicture, WindowCard, thumb_image_key, thumb_picture_key};
pub use cards::{CardLayout, PreviewSource};
pub use placement_outlines::OutlinePainter;
pub use flyout::{FlyoutKind, WindowFlyout};
pub use flyout_events::{FlyoutChoice, FlyoutKey, FlyoutOutcome, FlyoutPointer};
pub use flyout_submenu::{HoverAt, HoverStep, hover_step};
pub use form_input::FIRST_COLOURS;
pub use jump_row_draw::JUMP_HEIGHTS;
pub use menu_action::MenuAction;
#[cfg(test)]
pub use quick_link::LINK_ROWS;
pub use quick_link::{QuickLinkFacts, QuickLinkItem, QuickLinkScope, quick_link_rows};
pub use rows::FlyoutRow;
pub use volume_chip::{VOLUME_CHIP_SIZE, VolumeChipContent, VolumeChipPainter, VolumeChipView};
