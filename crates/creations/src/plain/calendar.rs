use crate::read::DAYS;

pub(super) struct Civil {
    pub(super) year: i64,
    pub(super) month: usize,
    pub(super) date: i64,
}

pub(super) fn civil(day: i64) -> Civil {
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = (shifted_month + 2) % 12;
    let year = year_of_era + era * 400 + i64::from(month <= 1);
    Civil {
        year,
        month: usize::try_from(month).unwrap_or(0),
        date,
    }
}

pub(super) fn weekday(day: i64) -> &'static str {
    let index = usize::try_from((day + 3).rem_euclid(7)).unwrap_or(0);
    DAYS.get(index).copied().unwrap_or_default()
}

pub(super) enum Roughly {
    Minutes(i64),
    Hours { hours: i64, half: bool },
}

pub(super) fn roughly(minutes: i64) -> Roughly {
    if minutes < 58 {
        return Roughly::Minutes(((minutes + 2) / 5 * 5).max(5));
    }
    let halves = (minutes + 15) / 30;
    Roughly::Hours {
        hours: halves / 2,
        half: halves % 2 == 1,
    }
}
