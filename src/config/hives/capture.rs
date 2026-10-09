//! What a capture writes: a window's visible frame as a `rect` of its
//! screen's work area (edges rounded, never sizes, so neighbours that touch
//! still touch), the rule that finds the window again, and when the capture
//! happened. Pure: frames come in as numbers and text comes out, so every
//! value Hexway writes is one it reads back exactly.

// -- Crate Imports --
use crate::config::start::{PlacementRect, WHOLE};

/// The smallest side a captured rect keeps, as the reader requires.
const SMALLEST_SIDE: u16 = 200;
/// The longest title a rule holds.
const LONGEST_TITLE: usize = 260;

// ##########
// # Frames #
// ##########

/// A rectangle in physical pixels: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelBox {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// `frame` as ten-thousandths of `work`: each edge rounded on its own and
/// clamped onto the work area, the sides kept at least the smallest a rect
/// may have, so a window hanging off its screen is stored on it.
pub fn capture_rect(frame: PixelBox, work: PixelBox) -> PlacementRect {
    let along = |value: i32, start: i32, end: i32| -> u16 {
        let span = i64::from((end - start).max(1));
        let offset = i64::from(value) - i64::from(start);
        let scaled = (offset * i64::from(WHOLE) * 2 + span) / (span * 2);
        scaled.clamp(0, i64::from(WHOLE)) as u16
    };
    let (left, right) = sides(
        along(frame.left, work.left, work.right),
        along(frame.right, work.left, work.right),
    );
    let (top, bottom) = sides(
        along(frame.top, work.top, work.bottom),
        along(frame.bottom, work.top, work.bottom),
    );
    PlacementRect {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
}

/// Two edges kept the smallest side apart within the whole.
fn sides(start: u16, end: u16) -> (u16, u16) {
    let end = end.max(start.saturating_add(SMALLEST_SIDE)).min(WHOLE);
    let start = start.min(end.saturating_sub(SMALLEST_SIDE));
    (start, end)
}

/// A rect as a record writes it: `0.5, 0, 0.5, 1`.
pub fn rect_text(rect: PlacementRect) -> String {
    [rect.left, rect.top, rect.width, rect.height]
        .map(fraction_text)
        .join(", ")
}

/// Ten-thousandths as a decimal with no trailing zeros.
fn fraction_text(value: u16) -> String {
    if value >= WHOLE {
        return "1".to_owned();
    }
    if value == 0 {
        return "0".to_owned();
    }
    let digits = format!("{value:04}");
    format!("0.{}", digits.trim_end_matches('0'))
}

// ###########
// # Windows #
// ###########

/// What a capture knows of one window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedWindow {
    pub app_user_model_id: Option<String>,
    /// Its program's file name: the hosted app's for a Store frame.
    pub process_name: String,
    pub explorer_folder: Option<String>,
    pub title: String,
    /// The All apps entry it belongs to, by parsing name.
    pub app: Option<String>,
    pub place: CapturedPlace,
}

/// Where a captured window stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedPlace {
    /// The screen it stands on, by its index among the screens connected now.
    pub screen: usize,
    pub rect: PlacementRect,
    pub maximized: bool,
}

/// The lines of a member that finds `window` again, after its header, at
/// `order`. `alone` says its app has no other window among those captured:
/// then any of its titles will do, else its title exactly. An Explorer
/// window is its folder, whatever its title; a title too long for a rule is
/// kept as its start.
pub fn member_lines(window: &CapturedWindow, order: usize, alone: bool) -> Vec<String> {
    let mut lines = vec![format!("order = {order}")];
    if let Some(app) = &window.app {
        lines.push(format!("app = app:{app}"));
    }
    if let Some(id) = &window.app_user_model_id {
        lines.push(format!("match_aumid = {id}"));
    }
    lines.push(format!("match_process = {}", window.process_name));
    let title = window.title.trim();
    match &window.explorer_folder {
        Some(folder) => {
            lines.push(format!("match_explorer_folder = {folder}"));
            lines.push("title_rule = any".to_owned());
        }
        None if alone || title.is_empty() => lines.push("title_rule = any".to_owned()),
        None if title.chars().count() > LONGEST_TITLE => {
            let start: String = title.chars().take(LONGEST_TITLE).collect();
            lines.push("title_rule = starts_with".to_owned());
            lines.push(format!("title = {}", start.trim_end()));
        }
        None => {
            lines.push("title_rule = exactly".to_owned());
            lines.push(format!("title = {title}"));
        }
    }
    lines
}

/// The placement keys of `member` standing at `place` on the screen record
/// `screen`, ranked `rank`.
pub fn placement_entries(
    member: &str,
    screen: &str,
    place: &CapturedPlace,
    rank: usize,
) -> Vec<(String, String)> {
    let state = if place.maximized {
        "maximized"
    } else {
        "normal"
    };
    vec![
        (
            format!("member.{member}.screen"),
            format!("screen.{screen}"),
        ),
        (format!("member.{member}.rect"), rect_text(place.rect)),
        (format!("member.{member}.state"), state.to_owned()),
        (format!("member.{member}.rank"), rank.to_string()),
    ]
}

// ########
// # Time #
// ########

/// `unix_seconds` as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn utc_stamp(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let seconds = unix_seconds % 86_400;
    // Days since 1970-01-01 to a civil date, in 400-year eras from 0000-03-01.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}
