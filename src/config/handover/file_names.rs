//! The name `config.ini` takes when it is handed over: the plain one, else
//! the date added when that name is taken, else a number after the date.
//! The date is the UTC day the handover ran.

// -- Crate Imports --
use crate::config::utc_stamp;

/// The name the file takes first.
pub const BEFORE_HANDOVER: &str = "config.before-handover.ini";

/// The name with the date `seconds` since 1970 falls on, in UTC.
pub fn dated_name(seconds: u64) -> String {
    let stamp = utc_stamp(seconds);
    let date = stamp.split('T').next().unwrap_or_default();
    format!("config.before-handover-{date}.ini")
}

/// The dated name with `number` after the date, for when that name is
/// taken too.
pub fn numbered_name(seconds: u64, number: u32) -> String {
    let dated = dated_name(seconds);
    let stem = dated.trim_end_matches(".ini");
    format!("{stem}-{number}.ini")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{dated_name, numbered_name};

    #[test]
    fn a_taken_name_gets_the_date_then_a_number() {
        let seconds = 20_735 * 86_400 + 3_600;
        assert_eq!(dated_name(seconds), "config.before-handover-2026-10-09.ini");
        assert_eq!(
            numbered_name(seconds, 2),
            "config.before-handover-2026-10-09-2.ini"
        );
    }
}
