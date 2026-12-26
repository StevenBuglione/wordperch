use wordperch_core::java::{Zone, day_of_week, zone, zone_of};
use wordperch_creations_api::format::{Creation, Every, Piece, Point, When};
use wordperch_creations_api::library::Value;
use wordperch_helpers_api::{Chosen, Due, Fate, First, limits};

pub(crate) const DAY: i64 = 86_400;
const WEEK: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Timed {
    pub(crate) rule: String,
    pub(crate) nth: i64,
    pub(crate) weekday: Option<i64>,
    pub(crate) seconds: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Next {
    pub(crate) at: i64,
    pub(crate) day: i64,
}

fn seconds(clock: &str) -> Option<i64> {
    let (hour, minute) = clock.split_once(':')?;
    Some(hour.parse::<i64>().ok()? * 3_600 + minute.parse::<i64>().ok()? * 60)
}

fn weekday(day: Option<&Point>, chosen: &Chosen) -> Option<i64> {
    let name = match day? {
        Point::Words(pieces) => match pieces.first()? {
            Piece::Said(day) => day,
            Piece::Slot(_) => return None,
        },
        Point::Choice(id) => match chosen.get(id)? {
            Value::Text(day) => day,
            Value::Number(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => return None,
        },
        Point::Number(_)
        | Point::YesNo(_)
        | Point::Event(_)
        | Point::Row(_)
        | Point::Typed(_)
        | Point::Value(_)
        | Point::Today
        | Point::DaysFromToday(_)
        | Point::OpenBook => return None,
    };
    let at = WEEK.iter().position(|day| day == name)?;
    i64::try_from(at + 1).ok()
}

pub(crate) fn times(creation: &Creation, chosen: &Chosen) -> Vec<Timed> {
    let mut all = Vec::new();
    for rule in &creation.rules {
        for (nth, when) in (0..).zip(&rule.when) {
            let When::Time { every, day, at } = when else {
                continue;
            };
            let weekday = match every {
                Every::Day => None,
                Every::Week => match weekday(day.as_ref(), chosen) {
                    Some(day) => Some(day),
                    None => continue,
                },
            };
            if let Some(seconds) = seconds(at) {
                all.push(Timed {
                    rule: rule.id.clone(),
                    nth,
                    weekday,
                    seconds,
                });
            }
        }
    }
    all
}

pub(crate) fn clock(zone_name: Option<&str>) -> Zone {
    zone_name
        .and_then(|name| zone_of(name).ok())
        .unwrap_or_else(|| zone(None))
}

fn instant(zone: &Zone, day: i64, seconds: i64) -> i64 {
    let local = day * DAY + seconds;
    let first = (0..=DAY / 60).find_map(|minute| zone.instant_of(local + minute * 60));
    first.unwrap_or(local)
}

fn fits(timed: &Timed, day: i64) -> bool {
    timed.weekday.is_none_or(|weekday| day_of_week(day) == weekday)
}

pub(crate) fn on_or_after(timed: &Timed, zone: &Zone, day: i64) -> Next {
    let day = (day..day + 7).find(|day| fits(timed, *day)).unwrap_or(day);
    Next {
        at: instant(zone, day, timed.seconds),
        day,
    }
}

pub(crate) fn after(timed: &Timed, zone: &Zone, now: i64) -> Next {
    let next = on_or_after(timed, zone, zone.day_of(now));
    if next.at > now {
        next
    } else {
        on_or_after(timed, zone, next.day + 1)
    }
}

pub(crate) fn first(creation: &Creation, chosen: &Chosen, zone: &Zone, now: i64) -> Option<First> {
    let all = times(creation, chosen).into_iter().map(|timed| {
        let next = after(&timed, zone, now);
        First {
            rule: timed.rule,
            at: next.at,
            day: next.day,
        }
    });
    all.min_by_key(|first| first.at)
}

pub(crate) fn fate(due: &Due, zone: &Zone, now: i64) -> Fate {
    if zone.day_of(now) <= due.day || now - due.at <= limits::LATE {
        Fate::Run
    } else {
        Fate::Missed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW_YORK: &str = "America/New_York";
    const SPRING: i64 = 20_520;
    const AUTUMN: i64 = 20_758;

    fn at(clock: &str, weekday: Option<i64>) -> Timed {
        Timed {
            rule: "pick".to_owned(),
            nth: 0,
            weekday,
            seconds: seconds(clock).unwrap(),
        }
    }

    fn said(zone: &Zone, next: Next) -> String {
        zone.date_time(next.at)
    }

    #[test]
    fn the_clock_change_moves_a_time_that_does_not_exist_and_repeats_none() {
        let zone = clock(Some(NEW_YORK));
        let spring = on_or_after(&at("02:30", None), &zone, SPRING);
        assert_eq!(said(&zone, spring), "2026-03-08T03:00-04:00[America/New_York]");
        let after_it = on_or_after(&at("02:30", None), &zone, spring.day + 1);
        assert_eq!(said(&zone, after_it), "2026-03-09T02:30-04:00[America/New_York]");
        let autumn = on_or_after(&at("01:30", None), &zone, AUTUMN);
        assert_eq!(said(&zone, autumn), "2026-11-01T01:30-04:00[America/New_York]");
        let once = after(&at("01:30", None), &zone, autumn.at);
        assert_eq!(said(&zone, once), "2026-11-02T01:30-05:00[America/New_York]");
    }

    #[test]
    fn four_in_the_afternoon_stays_four_in_the_afternoon() {
        let zone = clock(Some(NEW_YORK));
        let mut next = on_or_after(&at("16:00", Some(7)), &zone, SPRING - 8);
        let mut said_times = Vec::new();
        for _ in 0..3 {
            said_times.push(said(&zone, next));
            next = after(&at("16:00", Some(7)), &zone, next.at);
        }
        assert_eq!(
            said_times,
            [
                "2026-03-01T16:00-05:00[America/New_York]",
                "2026-03-08T16:00-04:00[America/New_York]",
                "2026-03-15T16:00-04:00[America/New_York]",
            ]
        );
    }

    #[test]
    fn late_is_fine_the_same_day_and_just_past_midnight() {
        let zone = clock(Some(NEW_YORK));
        let due = |clock: &str| {
            let next = on_or_after(&at(clock, None), &zone, AUTUMN);
            Due {
                helper: String::new(),
                principal: String::new(),
                rule: String::new(),
                nth: 0,
                at: next.at,
                day: next.day,
            }
        };
        let morning = due("07:30");
        assert_eq!(fate(&morning, &zone, morning.at + 15 * 3_600), Fate::Run);
        assert_eq!(fate(&morning, &zone, morning.at + 17 * 3_600), Fate::Missed);
        let night = due("23:50");
        assert_eq!(fate(&night, &zone, night.at + 1_200), Fate::Run);
        assert_eq!(fate(&night, &zone, night.at + 4_000), Fate::Missed);
    }
}
