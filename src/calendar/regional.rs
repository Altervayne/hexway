//! A regional format's calendar habits: how its weeks count and the order a
//! short numeric date is written in, so "03/04" reads as the person's own
//! Windows writes it.

// -- Crate Imports --
use super::weeks::WeekRule;

/// The order of a short date's day, month and year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOrder {
    DayMonthYear,
    MonthDayYear,
    YearMonthDay,
}

impl DateOrder {
    /// The order a short-date pattern such as `dd/MM/yyyy` writes: whichever
    /// of day, month and year comes first, then day before month unless the
    /// pattern says otherwise.
    pub fn of_pattern(pattern: &str) -> Option<DateOrder> {
        let first = |letter: char| pattern.find(letter);
        match (first('d'), first('M'), first('y')) {
            (Some(day), Some(month), Some(year)) if year < day && year < month => {
                Some(DateOrder::YearMonthDay)
            }
            (Some(day), Some(month), _) if day < month => Some(DateOrder::DayMonthYear),
            (Some(_), Some(_), _) => Some(DateOrder::MonthDayYear),
            _ => None,
        }
    }
}

/// How the person's regional format writes dates and counts weeks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionalFormat {
    pub weeks: WeekRule,
    pub date_order: DateOrder,
}

impl RegionalFormat {
    /// ISO 8601 weeks with day-first dates: what stands in when Windows
    /// cannot be read.
    pub const FALLBACK: RegionalFormat = RegionalFormat {
        weeks: WeekRule::ISO,
        date_order: DateOrder::DayMonthYear,
    };
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::DateOrder;

    #[test]
    fn a_short_date_pattern_gives_its_order() {
        assert_eq!(DateOrder::of_pattern("dd/MM/yyyy"), Some(DateOrder::DayMonthYear));
        assert_eq!(DateOrder::of_pattern("M/d/yyyy"), Some(DateOrder::MonthDayYear));
        assert_eq!(DateOrder::of_pattern("yyyy-MM-dd"), Some(DateOrder::YearMonthDay));
        assert_eq!(DateOrder::of_pattern("yy.M.d"), Some(DateOrder::YearMonthDay));
        assert_eq!(DateOrder::of_pattern("garbage"), None);
    }
}
