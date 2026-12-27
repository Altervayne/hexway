//! The words every surface of an update shares: its buttons, and how a
//! moment, a day and a size read.

// -- Crate Imports --
use super::facts::UpdateMoment;
use crate::calendar::CivilDate;
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::copy::clock_time;
use crate::ui::widgets::{DAY, MONTHS};

const DATE: TemplateKey<3> = TemplateKey::new("update.date", ["day", "month", "year"]);
const TODAY_AT: TemplateKey<1> = TemplateKey::new("update.today_at", ["time"]);
const ON_DATE: TemplateKey<1> = TemplateKey::new("update.on_date", ["date"]);
pub(in crate::ui) const LATER: TextKey = TextKey::new("update.later");
pub(in crate::ui) const UPDATE: TextKey = TextKey::new("update.update");
pub(in crate::ui) const DETAILS: TextKey = TextKey::new("update.details");
pub(super) const CANCEL: TextKey = TextKey::new("update.cancel");
pub(super) const TRY_AGAIN: TextKey = TextKey::new("update.try_again");
pub(in crate::ui) const DOWNLOAD_PAGE: TextKey = TextKey::new("update.download_page");
pub(super) const SHOW_EDITOR: TextKey = TextKey::new("update.show_editor");
pub(in crate::ui) const CLOSE: TextKey = TextKey::new("update.close");
pub(in crate::ui) const WHAT_IS_NEW: TextKey = TextKey::new("update.what_is_new");

const MEGABYTE: f64 = (1u64 << 20) as f64;

/// "12 January 2027", the year as plain digits.
pub(in crate::ui) fn day_words(catalog: &Catalog, day: CivilDate) -> String {
    let month = catalog.text(MONTHS[usize::from(day.month.clamp(1, 12) - 1)]);
    catalog.fill(DATE, [&catalog.count(DAY, usize::from(day.day), []), month, &day.year.to_string()])
}

/// "today at 14:20", or "on 3 January 2027" once it is another day.
pub(in crate::ui) fn moment_words(catalog: &Catalog, moment: UpdateMoment, today: CivilDate) -> String {
    if moment.day == today {
        catalog.fill(TODAY_AT, [&clock_time((moment.hour, moment.minute))])
    } else {
        catalog.fill(ON_DATE, [&day_words(catalog, moment.day)])
    }
}

/// `YYYY-MM-DD` as a day, when it is one.
pub(in crate::ui) fn read_day(text: &str) -> Option<CivilDate> {
    let mut parts = text.split('-').map(|part| part.parse::<u16>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let real = parts.next().is_none() && (1..=12).contains(&month) && (1..=31).contains(&day);
    real.then_some(CivilDate { year: year.into(), month: month as u8, day: day as u8 })
}

/// A size in megabytes to a tenth, "14.0", without its unit.
pub(super) fn megabytes(catalog: &Catalog, bytes: u64) -> String {
    catalog.decimal_text(&format!("{:.1}", bytes as f64 / MEGABYTE))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{megabytes, moment_words, read_day};
    use crate::calendar::CivilDate;
    use crate::locale::Catalog;
    use crate::ui::update::UpdateMoment;

    #[test]
    fn a_moment_reads_by_its_time_today_and_by_its_day_after() {
        let day = CivilDate { year: 2027, month: 1, day: 3 };
        let moment = UpdateMoment { day, hour: 9, minute: 5 };
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(moment_words(Catalog::english(), moment, day), "today at 09:05");
        let after = CivilDate { day: 4, ..day };
        assert_eq!(moment_words(Catalog::english(), moment, after), "on 3 January 2027");
        assert_eq!(moment_words(french, moment, after), "le 3 janvier 2027");
    }

    #[test]
    fn a_release_day_reads_only_when_it_is_one() {
        assert_eq!(read_day("2027-01-12"), Some(CivilDate { year: 2027, month: 1, day: 12 }));
        for bad in ["", "2027-13-01", "2027-01-00", "2027-01", "2027-01-12-1", "soon"] {
            assert_eq!(read_day(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_size_reads_to_a_tenth_with_the_language_s_mark() {
        assert_eq!(megabytes(Catalog::english(), 14 << 20), "14.0");
        assert_eq!(megabytes(Catalog::bundled("fr").expect("bundled"), 6_396_314), "6,1");
    }
}
