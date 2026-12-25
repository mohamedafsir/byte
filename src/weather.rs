//! The weather, told every few hours. It comes from open-meteo.com, which is free and needs no
//! account. Only the place you picked is sent, and nothing at all while the weather is off.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use crate::settings::Settings;
use crate::update::http_get;

const MAX_ANSWER: usize = 1 << 20;
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);
/// How long you must stop typing before the city is looked up.
const TYPING: Duration = Duration::from_millis(500);

#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    /// "Kandy, Central Province, Sri Lanka"
    pub name: String,
    pub lat: f32,
    pub lon: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Search {
    Nothing,
    Busy,
    Found(Vec<Place>),
    Failed,
}

#[derive(Clone, PartialEq, Debug)]
enum State {
    Idle,
    Busy,
    Ready(String),
    Failed,
}

pub struct Weather {
    /// What is typed in the city box.
    pub query: String,
    typed: Option<Instant>,
    search: Arc<Mutex<Search>>,
    state: Arc<Mutex<State>>,
    /// The button was pressed, so tell it now, also when it fails.
    asked: bool,
    retry: Instant,
}

impl Weather {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            typed: None,
            search: Arc::new(Mutex::new(Search::Nothing)),
            state: Arc::new(Mutex::new(State::Idle)),
            asked: false,
            // Not in the same moment as everything else at start.
            retry: Instant::now() + Duration::from_secs(45),
        }
    }

    pub fn search(&self) -> Search {
        get(&self.search)
    }

    /// The city box changed.
    pub fn typed(&mut self) {
        self.typed = Some(Instant::now());
        // The old list doesn't belong to the new text, so it must not be clickable.
        self.search = Arc::new(Mutex::new(Search::Nothing));
    }

    pub fn clear_search(&mut self) {
        self.query.clear();
        self.typed = None;
        // A new box, so a late answer to the old question goes nowhere.
        self.search = Arc::new(Mutex::new(Search::Nothing));
    }

    pub fn is_busy(&self) -> bool {
        get(&self.state) == State::Busy
    }

    /// Tell the weather now.
    pub fn ask(&mut self, s: &Settings) {
        self.asked = true;
        self.start(s);
    }

    /// Call every frame. `awake` is false while nobody is there to hear it.
    pub fn tick(&mut self, s: &Settings, awake: bool) {
        if self.typed.is_some_and(|t| t.elapsed() > TYPING) {
            self.typed = None;
            self.find_city();
        }
        if s.weather && awake && now() >= next_time(s) && Instant::now() >= self.retry {
            self.retry = Instant::now() + RETRY_AFTER;
            self.start(s);
        }
    }

    /// The report once it is there, and whether it is one: an error is only worth mentioning if
    /// you asked.
    pub fn take(&mut self) -> Option<(String, bool)> {
        let text = match get(&self.state) {
            State::Ready(text) => Some((text, true)),
            State::Failed if self.asked => Some(("I couldn't get the weather. Is the internet working?".into(), false)),
            State::Failed => None,
            State::Idle | State::Busy => return None,
        };
        set(&self.state, State::Idle);
        self.asked = false;
        text
    }

    fn start(&mut self, s: &Settings) {
        if s.weather_place.is_empty() || self.is_busy() {
            return;
        }
        set(&self.state, State::Busy);
        let (state, place) = (self.state.clone(), Place { name: s.weather_place.clone(), lat: s.weather_lat, lon: s.weather_lon });
        std::thread::spawn(move || {
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code&daily=temperature_2m_max,precipitation_probability_max&forecast_days=1&timezone=auto",
                place.lat, place.lon
            );
            let text = ask_service(&url).and_then(|answer| report(&answer, &place.name));
            set(&state, text.map_or(State::Failed, State::Ready));
        });
    }

    fn find_city(&mut self) {
        let query = self.query.trim().to_string();
        self.search = Arc::new(Mutex::new(Search::Nothing));
        if query.chars().count() < 2 {
            return;
        }
        set(&self.search, Search::Busy);
        let search = self.search.clone();
        std::thread::spawn(move || {
            let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=5&language=en&format=json", encode(&query));
            set(&search, ask_service(&url).map_or(Search::Failed, |answer| Search::Found(places(&answer))));
        });
    }
}

fn get<T: Clone>(m: &Mutex<T>) -> T {
    m.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set<T>(m: &Mutex<T>, value: T) {
    *m.lock().unwrap_or_else(|e| e.into_inner()) = value;
}

/// Seconds since 1970, which also counts while the PC is off.
pub fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn next_time(s: &Settings) -> u64 {
    // A time in the future means the clock was changed: don't wait for it.
    let last = if s.weather_last > now() { 0 } else { s.weather_last };
    last + (s.weather_every_h * 3600.0) as u64
}

fn ask_service(url: &str) -> Option<Value> {
    let (status, body) = http_get(url, MAX_ANSWER, |_| {}).ok()?;
    if status == 200 { serde_json::from_slice(&body).ok() } else { None }
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn places(answer: &Value) -> Vec<Place> {
    let list = answer["results"].as_array().map_or(&[][..], |l| l);
    list.iter()
        .filter_map(|r| {
            let mut name: Vec<&str> = Vec::new();
            for part in [&r["name"], &r["admin1"], &r["country"]] {
                if let Some(p) = part.as_str().filter(|p| !p.is_empty() && !name.contains(p)) {
                    name.push(p);
                }
            }
            Some(Place { name: name.join(", "), lat: r["latitude"].as_f64()? as f32, lon: r["longitude"].as_f64()? as f32 })
        })
        .collect()
}

/// "It's 29°C with some clouds in Kandy. Up to 31°C today. ..."
fn report(answer: &Value, place: &str) -> Option<String> {
    let now = answer["current"]["temperature_2m"].as_f64()?.round() as i32;
    let sky = sky(answer["current"]["weather_code"].as_u64()?);
    let city = place.split(',').next().unwrap_or(place);
    let mut text = format!("It's {now}°C {sky} in {city}.");
    if let Some(top) = answer["daily"]["temperature_2m_max"][0].as_f64().map(|t| t.round() as i32).filter(|t| *t > now) {
        text += &format!(" Up to {top}°C today.");
    }
    match answer["daily"]["precipitation_probability_max"][0].as_u64() {
        Some(60..) => text += " Rain is likely, so take an umbrella!",
        Some(30..60) => text += " It might rain later.",
        _ => {}
    }
    Some(text)
}

/// The weather codes of the World Meteorological Organization.
fn sky(code: u64) -> &'static str {
    match code {
        0 => "and clear",
        1 | 2 => "with some clouds",
        3 => "and cloudy",
        45 | 48 => "and foggy",
        51..=57 => "with light drizzle",
        61..=67 => "and raining",
        71..=77 | 85 | 86 => "and snowing",
        80..=82 => "with rain showers",
        95..=99 => "with thunderstorms",
        _ => "outside",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn day(now: f64, code: u32, top: f64, rain: Value) -> Value {
        json!({"current": {"temperature_2m": now, "weather_code": code}, "daily": {"temperature_2m_max": [top], "precipitation_probability_max": [rain]}})
    }

    #[test]
    fn tells_the_weather() {
        let kandy = "Kandy, Central Province, Sri Lanka";
        assert_eq!(report(&day(28.6, 2, 31.2, json!(75)), kandy).unwrap(), "It's 29°C with some clouds in Kandy. Up to 31°C today. Rain is likely, so take an umbrella!");
        assert_eq!(report(&day(-0.4, 71, -1.0, json!(40)), "Oslo, Norway").unwrap(), "It's 0°C and snowing in Oslo. It might rain later.");
        assert_eq!(report(&day(20.0, 0, 20.4, json!(null)), "Rome").unwrap(), "It's 20°C and clear in Rome.");
        assert_eq!(report(&json!({"error": true}), kandy), None);
    }

    #[test]
    fn lists_cities() {
        let answer = json!({"results": [
            {"name": "Kandy", "admin1": "Central Province", "country": "Sri Lanka", "latitude": 7.29, "longitude": 80.64},
            {"name": "Singapore", "country": "Singapore", "latitude": 1.29, "longitude": 103.85},
            {"name": "Nowhere"}
        ]});
        let names: Vec<String> = places(&answer).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Kandy, Central Province, Sri Lanka", "Singapore"]);
        assert!(places(&json!({})).is_empty());
    }

    #[test]
    fn typing_removes_the_old_list() {
        let mut w = Weather::new();
        set(&w.search, Search::Found(places(&json!({"results": [{"name": "Donetsk", "latitude": 48.0, "longitude": 37.8}]}))));
        assert_ne!(w.search(), Search::Nothing);
        w.typed();
        assert_eq!(w.search(), Search::Nothing);
    }

    #[test]
    fn safe_in_a_web_address() {
        assert_eq!(encode("São Paulo&x=1"), "S%C3%A3o%20Paulo%26x%3D1");
    }

    #[test]
    fn every_six_hours() {
        let mut s = Settings::default();
        s.weather_last = now() - 5 * 3600;
        assert!(next_time(&s) > now());
        s.weather_last = now() - 6 * 3600;
        assert!(next_time(&s) <= now());
        s.weather_last = now() + 90_000; // the clock was wrong
        assert!(next_time(&s) <= now());
    }
}
