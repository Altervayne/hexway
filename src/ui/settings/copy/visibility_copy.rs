//! The words of the Screens page's Visibility rows, the pop-out ones: how
//! the selected screen's bar shows, its delays, what it leaves on the edge,
//! when it shows by itself, and how an islands bar's islands show.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

const GROUP_VISIBILITY: TextKey = TextKey::new("settings.group.visibility");

pub const SCREEN_VISIBILITY: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.screen_visibility.label"),
    TextKey::new("settings.row.screen_visibility.help"),
    TextKey::new("settings.row.screen_visibility.keywords"),
)
.with_step(TextKey::new("settings.row.screen_visibility.step"))
.with_detail(&super::sheet_copy::POP_OUT_SHEET);
pub const REVEAL_DELAY: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.reveal_delay.label"),
    TextKey::new("settings.row.reveal_delay.help"),
    TextKey::new("settings.row.reveal_delay.keywords"),
)
.with_step(TextKey::new("settings.row.reveal_delay.step"));
pub const HIDE_DELAY: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.hide_delay.label"),
    TextKey::new("settings.row.hide_delay.help"),
    TextKey::new("settings.row.hide_delay.keywords"),
)
.with_step(TextKey::new("settings.row.hide_delay.step"));
pub const HIDDEN_LOOK: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.hidden_look.label"),
    TextKey::new("settings.row.hidden_look.help"),
    TextKey::new("settings.row.hidden_look.keywords"),
)
.with_step(TextKey::new("settings.row.hidden_look.step"));
pub const CORRIDOR_ON_LINE: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.corridor_on_line.label"),
    TextKey::new("settings.row.corridor_on_line.help"),
    TextKey::new("settings.row.corridor_on_line.keywords"),
)
.with_step(TextKey::new("settings.row.corridor_on_line.step"));
pub const ATTENTION_REVEAL: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.attention_reveal.label"),
    TextKey::new("settings.row.attention_reveal.help"),
    TextKey::new("settings.row.attention_reveal.keywords"),
)
.with_step(TextKey::new("settings.row.attention_reveal.step"));
pub const ISLANDS_REVEAL: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.islands_reveal.label"),
    TextKey::new("settings.row.islands_reveal.help"),
    TextKey::new("settings.row.islands_reveal.keywords"),
)
.with_step(TextKey::new("settings.row.islands_reveal.step"));
pub const KEEP_STATUS_VISIBLE: RowCopy = copy(
    GROUP_VISIBILITY,
    TextKey::new("settings.row.keep_status_visible.label"),
    TextKey::new("settings.row.keep_status_visible.help"),
    TextKey::new("settings.row.keep_status_visible.keywords"),
)
.with_step(TextKey::new("settings.row.keep_status_visible.step"));
pub const VISIBILITY_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.visibility.always"),
    TextKey::new("settings.choice.visibility.pop_out"),
];
pub const REVEAL_DELAY_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.reveal_delay.by_edge"),
    TextKey::new("settings.choice.delay.ms_0"),
    TextKey::new("settings.choice.delay.ms_150"),
    TextKey::new("settings.choice.delay.ms_300"),
    TextKey::new("settings.choice.delay.ms_500"),
    TextKey::new("settings.choice.delay.ms_1000"),
];
pub const HIDE_DELAY_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.delay.ms_250"),
    TextKey::new("settings.choice.delay.ms_500"),
    TextKey::new("settings.choice.delay.ms_1000"),
];
pub const HIDDEN_LOOK_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.hidden_look.line"),
    TextKey::new("settings.choice.hidden_look.nothing"),
];
pub const ISLANDS_REVEAL_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.islands_reveal.together"),
    TextKey::new("settings.choice.islands_reveal.each"),
];
