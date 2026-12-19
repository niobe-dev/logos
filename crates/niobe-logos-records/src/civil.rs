// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A moment as the date and time of day it falls on in UTC, and back, for
//! the years a TOML date-time can hold.
//!
//! The day count is the proleptic Gregorian calendar's, by Howard Hinnant's
//! `days_from_civil` and `civil_from_days`, which hold for every year here
//! without a table.

use niobe_logos_core::Timestamp;

/// Milliseconds in a day.
const DAY: i64 = 86_400_000;

/// The last year a TOML date-time can write: it holds four digits.
pub(crate) const LAST_YEAR: i64 = 9999;

/// A moment as UTC writes it, to the millisecond.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Civil {
    pub(crate) year: i64,
    pub(crate) month: i64,
    pub(crate) day: i64,
    pub(crate) hour: i64,
    pub(crate) minute: i64,
    pub(crate) second: i64,
    pub(crate) milli: i64,
}

impl Civil {
    /// The date and time `at` falls on, or `None` outside the years 0 to
    /// [`LAST_YEAR`].
    pub(crate) fn of(at: Timestamp) -> Option<Self> {
        let millis = at.millis();
        let days = millis.div_euclid(DAY);
        let of_day = millis.rem_euclid(DAY);
        let (year, month, day) = from_days(days);
        if !(0..=LAST_YEAR).contains(&year) {
            return None;
        }
        Some(Self {
            year,
            month,
            day,
            hour: of_day / 3_600_000,
            minute: of_day / 60_000 % 60,
            second: of_day / 1_000 % 60,
            milli: of_day % 1_000,
        })
    }

    /// The moment this date and time names, or `None` where a field is out
    /// of its range: a day past its month's end, an hour past 23, a leap
    /// second.
    pub(crate) fn moment(self) -> Option<Timestamp> {
        let fields = (0..=LAST_YEAR).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=days_in(self.year, self.month)).contains(&self.day)
            && (0..24).contains(&self.hour)
            && (0..60).contains(&self.minute)
            && (0..60).contains(&self.second)
            && (0..1_000).contains(&self.milli);
        if !fields {
            return None;
        }
        let days = to_days(self.year, self.month, self.day);
        let of_day = ((self.hour * 60 + self.minute) * 60 + self.second) * 1_000 + self.milli;
        Some(Timestamp::from_millis(days * DAY + of_day))
    }
}

/// Days from 1970-01-01 to `year-month-day`.
fn to_days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// The date `days` after 1970-01-01, or before it where negative.
fn from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The days in `month` of `year`.
const fn days_in(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::{Civil, Timestamp};

    #[test]
    fn known_moments_fall_on_their_dates() {
        let cases = [
            (0, (1970, 1, 1, 0, 0, 0, 0)),
            (1_797_689_520_123, (2026, 12, 19, 14, 12, 0, 123)),
            (951_782_400_000, (2000, 2, 29, 0, 0, 0, 0)),
            (-1, (1969, 12, 31, 23, 59, 59, 999)),
            (-62_167_219_200_000, (0, 1, 1, 0, 0, 0, 0)),
            (253_402_300_799_999, (9999, 12, 31, 23, 59, 59, 999)),
        ];
        for (millis, (year, month, day, hour, minute, second, milli)) in cases {
            let civil = Civil {
                year,
                month,
                day,
                hour,
                minute,
                second,
                milli,
            };
            assert_eq!(Civil::of(Timestamp::from_millis(millis)), Some(civil));
            assert_eq!(civil.moment(), Some(Timestamp::from_millis(millis)));
        }
    }

    #[test]
    fn every_day_of_the_years_held_reads_back_as_itself() {
        let first = -62_167_219_200_000_i64 / 86_400_000;
        let last = 253_402_300_799_999_i64 / 86_400_000;
        for day in first..=last {
            let at = Timestamp::from_millis(day * 86_400_000 + 45_296_789);
            let civil = Civil::of(at).expect("inside the years held");
            assert_eq!(civil.moment(), Some(at), "day {day}");
        }
    }

    #[test]
    fn a_moment_outside_the_years_held_has_no_date() {
        assert_eq!(Civil::of(Timestamp::from_millis(253_402_300_800_000)), None);
        assert_eq!(Civil::of(Timestamp::from_millis(-62_167_219_200_001)), None);
        assert_eq!(Civil::of(Timestamp::from_millis(i64::MIN)), None);
        assert_eq!(Civil::of(Timestamp::from_millis(i64::MAX)), None);
    }

    #[test]
    fn a_field_out_of_its_range_names_no_moment() {
        let valid = Civil {
            year: 2026,
            month: 2,
            day: 28,
            hour: 23,
            minute: 59,
            second: 59,
            milli: 999,
        };
        assert!(valid.moment().is_some());
        for broken in [
            Civil { day: 29, ..valid },
            Civil { month: 13, ..valid },
            Civil { hour: 24, ..valid },
            Civil {
                second: 60,
                ..valid
            },
            Civil { day: 0, ..valid },
        ] {
            assert_eq!(broken.moment(), None, "{broken:?}");
        }
    }
}
