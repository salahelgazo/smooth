//! Local prayer calculations for Egypt, with adjustable civil Hijri date.
use crate::date::{Date, DAY};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum City {
    #[default]
    Alexandria,
    Cairo,
    Mansoura,
    Aswan,
}

impl City {
    pub fn name(self) -> &'static str {
        match self {
            Self::Alexandria => "Alexandria",
            Self::Cairo => "Cairo",
            Self::Mansoura => "Mansoura",
            Self::Aswan => "Aswan",
        }
    }
    fn coordinates(self) -> (f64, f64) {
        match self {
            Self::Alexandria => (31.20, 29.92),
            Self::Cairo => (30.04, 31.24),
            Self::Mansoura => (31.04, 31.38),
            Self::Aswan => (24.09, 32.90),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HijriLanguage {
    #[default]
    English,
    Arabic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub city: City,
    pub show_hijri: bool,
    pub hijri_language: HijriLanguage,
    pub hijri_adjustment: i32,
    /// Minute corrections for Fajr, Dhuhr, Asr, Maghrib, Isha.
    pub adjustments: [i64; 5],
}
impl Default for Settings {
    fn default() -> Self {
        Self { city: City::Alexandria, show_hijri: true, hijri_language: HijriLanguage::English, hijri_adjustment: 0, adjustments: [0; 5] }
    }
}

/// Egypt's civil-time rule since 2023 (UTC+2, summer UTC+3).
fn offset(utc: i64) -> i64 {
    let y = Date::of(utc).y;
    if y < 2023 {
        return 2 * 3600;
    }
    let last = |m, weekday: usize| {
        let end = Date::new(y, m, if m == 4 { 30 } else { 31 });
        end.add(-(((end.weekday() + 7 - weekday) % 7) as i64))
    };
    let start = last(4, 4).days() * DAY - 2 * 3600;
    let end = (last(10, 3).days() + 1) * DAY - 3 * 3600;
    if (start..end).contains(&utc) { 3 * 3600 } else { 2 * 3600 }
}

pub fn egypt_date(utc: i64) -> Date {
    Date::of(utc + offset(utc))
}

pub fn local_clock(utc: i64) -> String {
    let m = (utc + offset(utc)).rem_euclid(DAY) / 60;
    format!("{:02}:{:02}", m / 60, m % 60)
}

pub const NAMES: [&str; 5] = ["الفجر", "الظهر", "العصر", "المغرب", "العشاء"];

impl Settings {
    /// Approximate solar positions, Egyptian twilight angles (19.5/17.5 degrees),
    /// standard Asr shadow length and atmospheric sunset. Values are UTC seconds.
    pub fn schedule(&self, date: Date) -> [(usize, i64); 5] {
        let (lat, lon) = self.city.coordinates();
        let n = (date.days() - Date::new(date.y, 1, 1).days()) as f64;
        let year = (Date::new(date.y + 1, 1, 1).days() - Date::new(date.y, 1, 1).days()) as f64;
        let g = std::f64::consts::TAU * n / year;
        let eq = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
        let dec = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin() - 0.002697 * (3.0 * g).cos() + 0.00148 * (3.0 * g).sin();
        let lat = lat.to_radians();
        let noon = 720.0 - 4.0 * lon - eq;
        let angle = |alt: f64| ((alt.sin() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos())).clamp(-1.0, 1.0).acos().to_degrees() * 4.0;
        let asr = (1.0 / (1.0 + (lat - dec).abs().tan())).atan();
        let times = [noon - angle((-19.5_f64).to_radians()), noon, noon + angle(asr), noon + angle((-0.833_f64).to_radians()), noon + angle((-17.5_f64).to_radians())];
        std::array::from_fn(|i| (i, date.days() * DAY + (times[i].round() as i64 + self.adjustments[i].clamp(-30, 30)) * 60))
    }
    pub fn next(&self, utc: i64) -> (usize, i64) {
        let today = egypt_date(utc);
        [today, today.add(1)].into_iter().flat_map(|d| self.schedule(d)).filter(|&(_, t)| t > utc).min_by_key(|&(_, t)| t).unwrap_or((0, self.schedule(today.add(2))[0].1))
    }
}

pub fn remaining(seconds: i64) -> String {
    let s = seconds.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Arithmetic Hijri date, not an official moon-sighting calendar.
pub fn hijri(date: Date, adjustment: i32) -> String {
    hijri_in(date, adjustment, HijriLanguage::English)
}

pub fn hijri_in(date: Date, adjustment: i32, language: HijriLanguage) -> String {
    let n = date.days() - Date::new(622, 7, 19).days() + adjustment.clamp(-2, 2) as i64;
    if n < 0 {
        return "—".into();
    }
    let y = (30 * n + 10646) / 10631;
    let mut d = n - (354 * (y - 1) + (3 + 11 * y) / 30);
    let mut m = 1;
    while m < 12 {
        let length = if m % 2 == 1 { 30 } else { 29 };
        if d < length {
            break;
        }
        d -= length;
        m += 1;
    }
    let number = format!("{:02}/{:02}/{y}", d + 1, m);
    match language {
        HijriLanguage::English => format!("{number} AH"),
        HijriLanguage::Arabic => {
            let digits: String = number.chars().map(|c| match c {
                '0'..='9' => char::from_u32('٠' as u32 + c as u32 - '0' as u32).unwrap_or(c),
                _ => c,
            }).collect();
            format!("{digits} هـ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hijri_epoch_and_month_rollover() {
        assert_eq!(hijri_in(Date::new(2024, 7, 8), 0, HijriLanguage::Arabic), "٠١/٠١/١٤٤٦ هـ");
        assert_eq!(serde_json::from_str::<Settings>(r#"{"city":"cairo","show_hijri":true}"#).unwrap().hijri_language, HijriLanguage::English);
        assert_eq!(hijri(Date::new(622, 7, 19), 0), "01/01/1 AH");
        assert_eq!(hijri(Date::new(622, 8, 18), 0), "01/02/1 AH");
        assert_eq!(hijri(Date::new(2024, 7, 8), 0), "01/01/1446 AH");
        assert_eq!(hijri(Date::new(2024, 7, 8), 1), "02/01/1446 AH");
    }
    #[test]
    fn egypt_summer_clock() {
        let spring = Date::new(2026, 4, 23).days() * DAY + 22 * 3600;
        let autumn = Date::new(2026, 10, 29).days() * DAY + 21 * 3600;
        assert_eq!((offset(spring - 1), offset(spring)), (7200, 10800));
        assert_eq!((offset(autumn - 1), offset(autumn)), (10800, 7200));
    }
    #[test]
    fn next_prayer_rolls_over() {
        for city in [City::Alexandria, City::Cairo, City::Mansoura, City::Aswan] {
            let s = Settings { city, ..Default::default() };
            for d in [Date::new(2026, 12, 28), Date::new(2026, 4, 24), Date::new(2026, 7, 1)] {
                let times = s.schedule(d);
                assert!(times.windows(2).all(|w| w[0].1 < w[1].1));
                assert_eq!(s.next(times[0].1 - 1), times[0]);
                assert_eq!(s.next(times[4].1), s.schedule(d.add(1))[0]);
                assert_eq!(egypt_date(times[2].1), d);
            }
        }
        assert_eq!(remaining(3601), "01:00:01");
        assert_eq!(remaining(59), "00:00:59");
        assert_eq!(remaining(-1), "00:00:00");
    }
}
