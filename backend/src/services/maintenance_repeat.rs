//! When recurring maintenance comes back: every week, every month on the same
//! day, or on a cron schedule. Times are worked out in the window's own
//! timezone, so 02:00 stays 02:00 when the clocks change.

use chrono::{DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

pub const KINDS: [&str; 3] = ["weekly", "monthly", "cron"];

/// A five-field cron schedule: minute, hour, day of month, month, day of week.
#[derive(Debug)]
pub struct Cron {
    minutes: Vec<bool>,
    hours: Vec<bool>,
    days: Vec<bool>,
    months: Vec<bool>,
    weekdays: Vec<bool>,
    any_day: bool,
    any_weekday: bool,
}

fn parse_field(text: &str, min: u32, max: u32) -> Result<Vec<bool>, String> {
    let mut picked = vec![false; (max + 1) as usize];
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => {
                let step: u32 = step
                    .parse()
                    .map_err(|_| format!("'{part}' has a bad step"))?;
                if step == 0 {
                    return Err(format!("'{part}' has a step of 0"));
                }
                (range, step)
            }
            None => (part, 1),
        };
        let (from, to) = if range == "*" {
            (min, max)
        } else if let Some((from, to)) = range.split_once('-') {
            let from: u32 = from
                .parse()
                .map_err(|_| format!("'{part}' is not a number"))?;
            let to: u32 = to
                .parse()
                .map_err(|_| format!("'{part}' is not a number"))?;
            (from, to)
        } else {
            let value: u32 = range
                .parse()
                .map_err(|_| format!("'{part}' is not a number"))?;
            if step > 1 {
                (value, max)
            } else {
                (value, value)
            }
        };
        if from < min || to > max || from > to {
            return Err(format!("'{part}' must be between {min} and {max}"));
        }
        let mut value = from;
        while value <= to {
            picked[value as usize] = true;
            value += step;
        }
    }
    Ok(picked)
}

impl Cron {
    pub fn parse(text: &str) -> Result<Cron, String> {
        let fields: Vec<&str> = text.split_whitespace().collect();
        if fields.len() != 5 {
            return Err(
                "A cron schedule has five parts: minute, hour, day of month, month and day of week"
                    .into(),
            );
        }
        let mut weekdays = parse_field(fields[4], 0, 7)?;
        // 7 is Sunday too.
        if weekdays[7] {
            weekdays[0] = true;
        }
        Ok(Cron {
            minutes: parse_field(fields[0], 0, 59)?,
            hours: parse_field(fields[1], 0, 23)?,
            days: parse_field(fields[2], 1, 31)?,
            months: parse_field(fields[3], 1, 12)?,
            weekdays,
            any_day: fields[2] == "*",
            any_weekday: fields[4] == "*",
        })
    }

    fn day_matches(&self, date: NaiveDate) -> bool {
        if !self.months[date.month() as usize] {
            return false;
        }
        let day = self.days[date.day() as usize];
        let weekday = self.weekdays[date.weekday().num_days_from_sunday() as usize];
        // Like cron itself: when both are set, either one is enough.
        match (self.any_day, self.any_weekday) {
            (true, true) => true,
            (true, false) => weekday,
            (false, true) => day,
            (false, false) => day || weekday,
        }
    }

    /// The first time after `after`, in `tz`.
    pub fn next_after(&self, after: DateTime<Utc>, tz: Tz) -> Option<DateTime<Utc>> {
        let start = after.with_timezone(&tz).date_naive();
        for offset in 0..(366 * 5) {
            let date = start + Duration::days(offset);
            if !self.day_matches(date) {
                continue;
            }
            for hour in 0..24u32 {
                if !self.hours[hour as usize] {
                    continue;
                }
                for minute in 0..60u32 {
                    if !self.minutes[minute as usize] {
                        continue;
                    }
                    let Some(local) = date.and_hms_opt(hour, minute, 0) else {
                        continue;
                    };
                    if let Some(time) = to_utc(local, tz) {
                        if time > after {
                            return Some(time);
                        }
                    }
                }
            }
        }
        None
    }
}

/// A local time as UTC. A time that doesn't exist (when clocks jump forward)
/// moves an hour on.
fn to_utc(local: NaiveDateTime, tz: Tz) -> Option<DateTime<Utc>> {
    match tz.from_local_datetime(&local) {
        LocalResult::Single(time) => Some(time.with_timezone(&Utc)),
        LocalResult::Ambiguous(first, _) => Some(first.with_timezone(&Utc)),
        LocalResult::None => tz
            .from_local_datetime(&(local + Duration::hours(1)))
            .earliest()
            .map(|time| time.with_timezone(&Utc)),
    }
}

/// The same day of the month `months` later, or the last day when that month
/// is shorter.
fn add_months(local: NaiveDateTime, months: u32) -> Option<NaiveDateTime> {
    let total = local.year() * 12 + local.month0() as i32 + months as i32;
    let (year, month) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
    let mut day = local.day();
    loop {
        if let Some(date) = NaiveDate::from_ymd_opt(year, month, day) {
            return Some(date.and_time(local.time()));
        }
        if day <= 28 {
            return None;
        }
        day -= 1;
    }
}

/// When the next window starts: the first time after `start` that is also
/// after `not_before`, so windows missed while the server was off are skipped.
pub fn next_start(
    kind: &str,
    cron: Option<&str>,
    tz: Tz,
    start: DateTime<Utc>,
    not_before: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    let local = start.with_timezone(&tz).naive_local();
    match kind {
        "weekly" => {
            for weeks in 1..=600 {
                let time = to_utc(local + Duration::weeks(weeks), tz)?;
                if time > not_before {
                    return Some(time);
                }
            }
            None
        }
        "monthly" => {
            for months in 1..=240 {
                let time = to_utc(add_months(local, months)?, tz)?;
                if time > not_before {
                    return Some(time);
                }
            }
            None
        }
        "cron" => Cron::parse(cron?)
            .ok()?
            .next_after(start.max(not_before), tz),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn weekly_keeps_local_time_over_daylight_saving() {
        let tz: Tz = "Europe/Amsterdam".parse().unwrap();
        // Sunday 22 March 2026 02:30 CET; a week later it is summer time.
        let start = utc("2026-03-22T01:30:00Z");
        let next = next_start("weekly", None, tz, start, start).unwrap();
        assert_eq!(next, utc("2026-03-29T01:30:00Z") + Duration::hours(0));
        let local = next.with_timezone(&tz);
        assert_eq!(local.format("%H:%M").to_string(), "03:30");
    }

    #[test]
    fn monthly_uses_last_day_of_short_months() {
        let tz: Tz = "UTC".parse().unwrap();
        let start = utc("2026-01-31T02:00:00Z");
        let next = next_start("monthly", None, tz, start, start).unwrap();
        assert_eq!(next, utc("2026-02-28T02:00:00Z"));
    }

    #[test]
    fn skips_windows_in_the_past() {
        let tz: Tz = "UTC".parse().unwrap();
        let start = utc("2026-01-01T02:00:00Z");
        let next = next_start("weekly", None, tz, start, utc("2026-01-20T00:00:00Z")).unwrap();
        assert_eq!(next, utc("2026-01-22T02:00:00Z"));
    }

    #[test]
    fn cron_first_sunday_style() {
        let tz: Tz = "UTC".parse().unwrap();
        // 03:00 on Sundays.
        let start = utc("2026-12-15T10:00:00Z");
        let next = next_start("cron", Some("0 3 * * 0"), tz, start, start).unwrap();
        assert_eq!(next, utc("2026-12-20T03:00:00Z"));
        // Every 15 minutes.
        let next = next_start("cron", Some("*/15 * * * *"), tz, start, start).unwrap();
        assert_eq!(next, utc("2026-12-15T10:15:00Z"));
    }

    #[test]
    fn cron_rejects_bad_schedules() {
        assert!(Cron::parse("0 3 * *").is_err());
        assert!(Cron::parse("61 3 * * *").is_err());
        assert!(Cron::parse("0 3 * * mon").is_err());
        assert!(Cron::parse("1-5/2 0 1,15 * *").is_ok());
    }
}
