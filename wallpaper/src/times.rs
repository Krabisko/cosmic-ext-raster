//! Season, time of day and moon.

use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Timelike};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Winter, Season::Spring, Season::Summer, Season::Autumn];

    pub fn name(self) -> &'static str {
        ["winter", "spring", "summer", "autumn"][self as usize]
    }

    /// `lat`: seasons are the other way round in the south.
    pub fn of(month: u32, lat: f64) -> Self {
        Self::ALL[(month as usize % 12 / 3 + if lat >= 0.0 { 0 } else { 2 }) % 4]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Night,
    Dawn,
    Day,
    Dusk,
}

impl Phase {
    #[cfg(test)]
    pub const ALL: [Phase; 4] = [Phase::Night, Phase::Dawn, Phase::Day, Phase::Dusk];

    pub fn of(hour: f64, (sunrise, sunset): (f64, f64)) -> Self {
        if (hour - sunrise).abs() <= 0.75 {
            Phase::Dawn
        } else if (hour - sunset).abs() <= 0.75 {
            Phase::Dusk
        } else if sunrise < hour && hour < sunset {
            Phase::Day
        } else {
            Phase::Night
        }
    }
}

pub fn hour<Z: TimeZone>(time: &DateTime<Z>) -> f64 {
    time.hour() as f64 + time.minute() as f64 / 60.0
}

/// 0 = new, 0.5 = full.
pub fn moon(day: NaiveDate) -> f64 {
    let known = NaiveDate::from_ymd_opt(2000, 1, 6).unwrap();
    ((day - known).num_days() as f64).rem_euclid(29.530588) / 29.530588
}

pub fn ordinal(day: NaiveDate) -> u64 {
    day.num_days_from_ce() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasons() {
        assert_eq!((Season::of(12, 48.0), Season::of(4, 48.0), Season::of(12, -33.0)), (Season::Winter, Season::Spring, Season::Summer));
    }

    #[test]
    fn day_phases() {
        let phase = |h| Phase::of(h, (7.0, 18.0));
        assert_eq!([3.0, 7.5, 12.0, 18.5, 23.0].map(phase), [Phase::Night, Phase::Dawn, Phase::Day, Phase::Dusk, Phase::Night]);
    }

    #[test]
    fn moons() {
        let full = moon(NaiveDate::from_ymd_opt(2026, 1, 3).unwrap());
        assert!((full - 0.5).abs() < 0.05, "{full}");
    }
}
