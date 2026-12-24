//! Weather from open-meteo.com.

use chrono::{DateTime, FixedOffset, Local};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// What was typed in the settings.
    pub query: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Weather {
    pub place: Place,
    /// When it was read; sunrise and sunset, all in Unix time.
    pub at: i64,
    pub code: i64,
    pub temp: f64,
    pub feels: f64,
    pub wind: f64,
    pub sunrise: i64,
    pub sunset: i64,
    /// Seconds the clocks at the place are ahead of UTC. Missing in old state files.
    #[serde(default)]
    pub utc_offset: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Clear,
    Partly,
    Cloud,
    Fog,
    Rain,
    Snow,
    Storm,
}

/// What a WMO weather code means.
pub fn describe(code: i64) -> (Icon, &'static str) {
    match code {
        0 => (Icon::Clear, "clear"),
        1 => (Icon::Clear, "mostly clear"),
        2 => (Icon::Partly, "partly cloudy"),
        3 => (Icon::Cloud, "overcast"),
        45 | 48 => (Icon::Fog, "fog"),
        51..=57 => (Icon::Rain, "drizzle"),
        61..=67 => (Icon::Rain, "rain"),
        71..=77 => (Icon::Snow, "snow"),
        80..=82 => (Icon::Rain, "showers"),
        85 | 86 => (Icon::Snow, "snow showers"),
        95..=99 => (Icon::Storm, "thunderstorm"),
        _ => (Icon::Cloud, "unknown"),
    }
}

/// How much rain or snow falls for a WMO weather code.
pub fn heaviness(code: i64) -> f32 {
    match code {
        51 | 56 => 0.4,
        53 | 61 | 66 | 71 => 0.6,
        55 | 57 | 85 => 0.8,
        63 | 73 => 1.0,
        65 | 75 => 1.7,
        67 => 1.5,
        77 => 0.5,
        80 => 0.7,
        81 => 1.1,
        82 => 1.8,
        86 | 96 => 1.6,
        95 => 1.4,
        99 => 1.9,
        _ => 0.0,
    }
}

impl Weather {
    /// The hour of the day where the weather is from, which can be far away from this computer.
    pub fn hour(weather: Option<&Weather>, time: &DateTime<Local>) -> f64 {
        match weather.and_then(|w| FixedOffset::east_opt(w.utc_offset?)) {
            Some(there) => crate::times::hour(&time.with_timezone(&there)),
            None => crate::times::hour(time),
        }
    }

    /// Sunrise and sunset as hours of the day at that place; 6:30 and 19:00 until the weather is known.
    pub fn sun(weather: Option<&Weather>) -> (f64, f64) {
        let hour = |at: i64| DateTime::from_timestamp(at, 0).map(|t| Self::hour(weather, &t.with_timezone(&Local)));
        weather.and_then(|w| Some((hour(w.sunrise)?, hour(w.sunset)?))).filter(|(up, down)| up < down).unwrap_or((6.5, 19.0))
    }
}

/// `Err` holds a text for the settings app.
pub fn fetch(city: &str, known: Option<Place>) -> Result<Weather, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
    let get = |url: &str, query: &[(&str, String)]| -> Result<Value, String> {
        let mut request = agent.get(url);
        for (key, value) in query {
            request = request.query(key, value);
        }
        let read = request.call().and_then(|mut answer| answer.body_mut().read_json());
        read.map_err(|e| {
            eprintln!("weather: {e}");
            "weather service not reachable".to_owned()
        })
    };
    let place = match known.filter(|p| p.query == city) {
        Some(place) => place,
        None => {
            let found = get("https://geocoding-api.open-meteo.com/v1/search", &[("name", city.into()), ("count", "1".into())])?;
            let hit = &found["results"][0];
            let (Some(lat), Some(lon)) = (hit["latitude"].as_f64(), hit["longitude"].as_f64()) else {
                return Err(format!("city not found: {city}"));
            };
            Place { query: city.into(), name: hit["name"].as_str().unwrap_or(city).into(), lat, lon }
        }
    };
    let query = [
        ("latitude", place.lat.to_string()),
        ("longitude", place.lon.to_string()),
        ("current", "temperature_2m,apparent_temperature,weather_code,wind_speed_10m".into()),
        ("daily", "sunrise,sunset".into()),
        ("forecast_days", "1".into()),
        ("timezone", "auto".into()),
        ("timeformat", "unixtime".into()),
    ];
    let answer = get("https://api.open-meteo.com/v1/forecast", &query)?;
    let read = |place: Place| {
        let now = &answer["current"];
        Some(Weather {
            place,
            at: Local::now().timestamp(),
            code: now["weather_code"].as_i64()?,
            temp: now["temperature_2m"].as_f64()?,
            feels: now["apparent_temperature"].as_f64()?,
            wind: now["wind_speed_10m"].as_f64()?,
            sunrise: answer["daily"]["sunrise"][0].as_i64()?,
            sunset: answer["daily"]["sunset"][0].as_i64()?,
            utc_offset: answer["utc_offset_seconds"].as_i64().map(|v| v as i32),
        })
    };
    read(place).ok_or_else(|| "the weather service sent an unknown answer".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_far_city_has_its_own_day() {
        let at = |text: &str| DateTime::parse_from_rfc3339(text).unwrap();
        let (up, down) = (at("2026-12-24T06:47:00+09:00"), at("2026-12-24T16:32:00+09:00"));
        let tokyo = Weather { sunrise: up.timestamp(), sunset: down.timestamp(), utc_offset: Some(9 * 3600), ..Weather::default() };
        let (sunrise, sunset) = Weather::sun(Some(&tokyo));
        assert!((sunrise - 6.783).abs() < 0.01 && (sunset - 16.533).abs() < 0.01, "{sunrise} {sunset}");
        let noon = at("2026-12-24T12:00:00+09:00").with_timezone(&Local);
        assert_eq!(Weather::hour(Some(&tokyo), &noon), 12.0);
        assert_eq!(Weather::sun(None), (6.5, 19.0));
        // A state file from an older version can still be read.
        let mut old = serde_json::to_value(&tokyo).unwrap();
        old.as_object_mut().unwrap().remove("utc_offset");
        assert_eq!(serde_json::from_value::<Weather>(old).unwrap().utc_offset, None);
    }

    /// Asks the real service: cargo test -- --ignored
    #[test]
    #[ignore = "needs the internet"]
    fn asks_the_service() {
        let w = fetch("Vienna", None).unwrap();
        assert!((w.place.lat - 48.2).abs() < 0.5 && (-40.0..50.0).contains(&w.temp) && w.sunrise < w.sunset && matches!(w.utc_offset, Some(3600 | 7200)), "{w:?}");
        assert_eq!(fetch("Vienna", Some(w.place.clone())).unwrap().place, w.place);
        assert!(fetch("Qqqqzzzzxx", None).unwrap_err().contains("not found"));
    }
}
