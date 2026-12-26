//! The toolbar wordmark uses the local civil date, independent of web profiles.
use gpui::{App, Global, Hsla, div, prelude::*, px, rgb, svg};
use jiff::{
    ToSpan,
    civil::{Date, Weekday},
};
use serde::Deserialize;
use std::{cmp::Reverse, collections::BTreeMap, time::Duration};
use windows::Win32::{
    Globalization::GetUserDefaultGeoName, System::SystemInformation::GetLocalTime,
};

include!(concat!(env!("OUT_DIR"), "/wordmarks.rs"));

#[derive(Deserialize)]
struct Calendar {
    events: BTreeMap<String, Event>,
}
#[derive(Deserialize)]
struct Event {
    region: Vec<String>,
    priority: u8,
    rule: Rule,
    category: Option<String>,
    #[serde(default)]
    display: Window,
}
#[derive(Default, Deserialize)]
struct Window {
    before_days: i32,
    after_days: i32,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Rule {
    Fixed {
        month_day: String,
        end_month_day: Option<String>,
    },
    NthWeekday {
        month: i8,
        weekday: String,
        nth: i8,
    },
    DayOfYear {
        day: i16,
    },
    WesternEaster {
        #[serde(default)]
        offset_days: i32,
    },
    Dated {
        dates: BTreeMap<String, Dates>,
    },
    Seasonal {
        start: String,
        end: String,
    },
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Dates {
    Day(String),
    Range([String; 2]),
}

// Gregorian computus (Meeus/Jones/Butcher).
fn easter(year: i16) -> Date {
    let y = i32::from(year);
    let a = y % 19;
    let b = y / 100;
    let c = y % 100;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - b / 4 - g + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    Date::new(year, (n / 31) as i8, (n % 31 + 1) as i8).unwrap()
}

impl Event {
    fn interval(&self, year: i16) -> Option<(Date, Date)> {
        let annual = |md: &str| format!("{year:04}-{md}").parse::<Date>().ok();
        let d = match &self.rule {
            Rule::Fixed {
                month_day,
                end_month_day,
            } => {
                let first = annual(month_day)?;
                if let Some(end) = end_month_day {
                    return Some((first, annual(end)?));
                }
                first
            }
            Rule::NthWeekday {
                month,
                weekday,
                nth,
            } => {
                let weekday = match weekday.as_str() {
                    "Sunday" => Weekday::Sunday,
                    "Thursday" => Weekday::Thursday,
                    _ => return None,
                };
                Date::new(year, *month, 1)
                    .ok()?
                    .nth_weekday_of_month(*nth, weekday)
                    .ok()?
            }
            Rule::DayOfYear { day } => Date::new(year, 1, 1)
                .ok()?
                .with()
                .day_of_year(*day)
                .build()
                .ok()?,
            Rule::WesternEaster { offset_days } => {
                easter(year).checked_add(offset_days.days()).ok()?
            }
            Rule::Dated { dates } => match dates.get(&year.to_string())? {
                Dates::Day(d) => d.parse().ok()?,
                Dates::Range([first, last]) => {
                    return Some((first.parse().ok()?, last.parse().ok()?));
                }
            },
            Rule::Seasonal { start, end } => {
                return Some((annual(start)?, annual(end)?));
            }
        };
        Some((d, d))
    }

    fn rank(&self, day: Date, region: &str) -> Option<(u8, bool, u8)> {
        let year = day.year();
        [year, year - 1, year + 1].into_iter().find_map(|y| {
            let (first, last) = self.interval(y)?;
            let start = first.checked_sub(self.display.before_days.days()).ok()?;
            let end = last.checked_add(self.display.after_days.days()).ok()?;
            if !(start..=end).contains(&day) {
                return None;
            }
            let tier = if self.category.as_deref() == Some("season") {
                0
            } else if matches!(self.rule, Rule::Seasonal { .. }) {
                1
            } else if (first..=last).contains(&day) {
                3
            } else {
                2
            };
            Some((tier, self.region.iter().any(|r| r == region), self.priority))
        })
    }
}

impl Calendar {
    fn load() -> Self {
        serde_json::from_str(include_str!("../assets/wordmarks/calendar.json"))
            .expect("bundled wordmark calendar")
    }

    fn select(&self, day: Date, region: &str) -> Option<&str> {
        self.events
            .iter()
            .filter_map(|(id, event)| Some((event.rank(day, region)?, Reverse(id.as_str()))))
            .max()
            .map(|(_, Reverse(id))| id)
    }
}

struct Today(Option<String>);
impl Global for Today {}

fn local() -> (Date, String, u64) {
    let now = unsafe { GetLocalTime() };
    let day = Date::new(now.wYear as i16, now.wMonth as i8, now.wDay as i8).unwrap();
    let mut code = [0u16; 16];
    unsafe { GetUserDefaultGeoName(&mut code) };
    let n = code.iter().position(|&c| c == 0).unwrap_or(code.len());
    (
        day,
        String::from_utf16_lossy(&code[..n]),
        60 - u64::from(now.wSecond.min(59)),
    )
}

pub fn start(app: &mut App) {
    let calendar = Calendar::load();
    let (mut day, mut region, mut delay) = local();
    app.set_global(Today(calendar.select(day, &region).map(str::to_owned)));
    // One clock for all windows. Realign at minute boundaries after sleep or a timezone change.
    app.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_secs(delay))
                .await;
            let (next, geo, seconds) = local();
            delay = seconds;
            if (next, &geo) == (day, &region) {
                continue;
            }
            day = next;
            region = geo;
            let selected = calendar.select(day, &region).map(str::to_owned);
            cx.update(|app| {
                if app.global::<Today>().0 != selected {
                    app.set_global(Today(selected));
                    app.refresh_windows();
                }
            });
        }
    })
    .detach();
}

pub fn render(ink: Hsla, cx: &App) -> impl IntoElement {
    let overlays = cx
        .global::<Today>()
        .0
        .as_deref()
        .map(layers)
        .unwrap_or_default();
    div()
        .relative()
        .flex_none()
        .w(px(72.))
        .h(px(28.))
        .child(
            svg()
                .path("icons/mugi-wordmark.svg")
                .size_full()
                .text_color(ink),
        )
        .children(overlays.iter().map(|&(data, tint)| {
            svg()
                .data(data)
                .absolute()
                .inset_0()
                .size_full()
                .text_color(rgb(tint))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_has_artwork_and_valid_dates() {
        let calendar = Calendar::load();
        assert_eq!(calendar.events.len(), 51);
        let mut count = 0;
        for (id, event) in &calendar.events {
            assert!(!layers(id).is_empty(), "{id}");
            count += layers(id).len();
            assert!(event.interval(2026).is_some(), "{id}");
        }
        assert_eq!(count, 132);
        assert!(calendar.events["spring-festival"].interval(2031).is_none());
    }

    #[test]
    fn holidays_replace_season_days_without_extending_them() {
        let calendar = Calendar::load();
        let pick = |s: &str| calendar.select(s.parse().unwrap(), "CN");
        for (month, season) in [
            (3, "season-spring"),
            (6, "season-summer"),
            (9, "season-autumn"),
            (12, "season-winter"),
        ] {
            for day in 1..=3 {
                let expected = if (month, day) == (6, 1) {
                    "childrens-day"
                } else {
                    season
                };
                assert_eq!(pick(&format!("2028-{month:02}-{day:02}")), Some(expected));
            }
            assert_eq!(pick(&format!("2028-{month:02}-04")), None);
        }
        assert_eq!(pick("2026-03-03"), Some("lantern-festival"));
    }

    #[test]
    fn movable_dates_overlaps_and_display_windows() {
        let calendar = Calendar::load();
        for (date, expected) in [
            ("2026-09-25", "mid-autumn"),
            ("2026-04-05", "qingming"),
            ("2027-03-28", "easter"),
            ("2028-02-29", "carnival"),
            ("2026-11-26", "thanksgiving"),
            ("2026-05-10", "mothers-day"),
            ("2026-06-21", "fathers-day"),
            ("2028-09-12", "programmers-day"),
            ("2026-09-13", "programmers-day"),
            ("2026-10-01", "china-national-day"),
            ("2026-12-24", "christmas"),
            ("2026-12-26", "christmas"),
            ("2028-01-01", "new-year"),
        ] {
            assert_eq!(
                calendar.select(date.parse().unwrap(), "CN"),
                Some(expected),
                "{date}"
            );
        }
        assert_eq!(
            calendar.select("2026-09-25".parse().unwrap(), "KR"),
            Some("chuseok")
        );
        assert_eq!(calendar.select("2026-12-27".parse().unwrap(), "CN"), None);
    }
}
