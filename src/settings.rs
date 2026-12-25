//! Everything you can tweak about Byte. Saved as plain `key=value` lines in
//! %APPDATA%\Byte\settings.ini, so it is easy to read, back up or edit by hand.

use eframe::egui::Color32;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    /// Color follows the mood (green, yellow, orange, red, blue).
    Mood,
    /// One color you pick; the face and effects still show the mood.
    Fixed,
    /// Slowly cycles through the rainbow.
    Rainbow,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    // ----- Look -----
    pub size: f32,
    pub opacity: f32,
    pub color_mode: ColorMode,
    pub fixed_color: Color32,
    pub rainbow_speed: f32,
    pub antenna: bool,
    pub cheeks: bool,
    pub shadow: bool,
    pub shine: bool,
    pub eyes_follow: bool,
    pub blinking: bool,
    pub effects: bool,
    pub smooth_60fps: bool,

    // ----- Fur -----
    pub fur_amount: f32,
    pub fur_length: f32,
    pub fur_thickness: f32,
    pub fur_sway: f32,
    pub fur_speed: f32,
    pub head_tuft: bool,
    pub body_fuzz: bool,
    pub fur_contrast: f32,

    // ----- Behavior -----
    pub walk: bool,
    pub walk_speed: f32,
    pub walk_range: f32,
    pub walk_pause: f32,
    pub on_top: bool,
    pub bounce: f32,
    pub jump_height: f32,
    pub hearts: bool,
    pub sleep: bool,
    pub sleep_after_min: f32,
    pub wake_on_hover: bool,

    // ----- Talking -----
    pub chattiness: u8,
    pub bubble_time: f32,
    pub text_size: f32,
    pub greet: bool,
    pub react_to_moods: bool,
    pub ride_comments: bool,
    pub voice: bool,
    /// Byte was just installed: get the voice without being asked, until it is there.
    pub voice_auto: bool,
    /// Speak every bubble, not only the important ones.
    pub voice_all: bool,
    pub voice_cute: bool,
    pub voice_volume: f32,
    pub sfx: bool,
    pub sfx_volume: f32,

    // ----- Moods -----
    pub busy_cpu: f32,
    pub stressed_cpu: f32,
    pub overheat_cpu: f32,
    pub overheat_secs: f32,
    pub stuffed_ram: f32,
    pub cpu_smoothing: f32,

    // ----- Alerts -----
    pub disk_alert: bool,
    pub disk_drive: String,
    pub disk_alert_gb: f32,
    pub disk_alert_pct: f32,
    pub disk_alert_every_min: f32,
    pub ram_alert: bool,
    pub ram_alert_pct: f32,
    pub water_every_min: f32,
    pub break_every_min: f32,
    pub weather: bool,
    /// The city as picked from the list, empty for none.
    pub weather_place: String,
    pub weather_lat: f32,
    pub weather_lon: f32,
    pub weather_every_h: f32,
    /// When it was last told, in seconds since 1970.
    pub weather_last: u64,

    // ----- App -----
    pub update_check: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 1.0,
            opacity: 1.0,
            color_mode: ColorMode::Mood,
            fixed_color: Color32::from_rgb(170, 120, 255),
            rainbow_speed: 1.0,
            antenna: true,
            cheeks: true,
            shadow: true,
            shine: true,
            eyes_follow: true,
            blinking: true,
            effects: true,
            smooth_60fps: false,

            fur_amount: 1.0,
            fur_length: 1.0,
            fur_thickness: 1.0,
            fur_sway: 1.0,
            fur_speed: 1.0,
            head_tuft: true,
            body_fuzz: true,
            fur_contrast: 1.0,

            walk: true,
            walk_speed: 1.0,
            walk_range: 520.0,
            walk_pause: 13.0,
            on_top: true,
            bounce: 1.0,
            jump_height: 1.0,
            hearts: true,
            sleep: true,
            sleep_after_min: 2.0,
            wake_on_hover: true,

            chattiness: 2,
            bubble_time: 1.0,
            text_size: 14.0,
            greet: true,
            react_to_moods: true,
            ride_comments: true,
            voice: true, // only heard once the voice is installed
            voice_auto: false, // switched on by installing Byte
            voice_all: false,
            voice_cute: true,
            voice_volume: 0.8,
            sfx: true,
            sfx_volume: 0.5,

            busy_cpu: 35.0,
            stressed_cpu: 70.0,
            overheat_cpu: 90.0,
            overheat_secs: 3.0,
            stuffed_ram: 85.0,
            cpu_smoothing: 0.5,

            disk_alert: true,
            disk_drive: "C:\\".into(),
            disk_alert_gb: 15.0,
            disk_alert_pct: 10.0,
            disk_alert_every_min: 45.0,
            ram_alert: false,
            ram_alert_pct: 92.0,
            water_every_min: 0.0,
            break_every_min: 0.0,
            weather: false, // switched on by picking a city
            weather_place: String::new(),
            weather_lat: 0.0,
            weather_lon: 0.0,
            weather_every_h: 6.0,
            weather_last: 0,

            update_check: true,
        }
    }
}

/// How each kind of setting is written to / read from the file.
trait Value: Sized {
    fn to_text(&self) -> String;
    fn from_text(s: &str) -> Option<Self>;
}
impl Value for f32 {
    fn to_text(&self) -> String {
        format!("{self}")
    }
    fn from_text(s: &str) -> Option<Self> {
        s.parse().ok().filter(|v: &f32| v.is_finite())
    }
}
impl Value for bool {
    fn to_text(&self) -> String {
        if *self { "true" } else { "false" }.into()
    }
    fn from_text(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        }
    }
}
impl Value for u8 {
    fn to_text(&self) -> String {
        format!("{self}")
    }
    fn from_text(s: &str) -> Option<Self> {
        s.parse().ok()
    }
}
impl Value for u64 {
    fn to_text(&self) -> String {
        format!("{self}")
    }
    fn from_text(s: &str) -> Option<Self> {
        s.parse().ok()
    }
}
impl Value for String {
    fn to_text(&self) -> String {
        self.replace(['\r', '\n'], " ")
    }
    fn from_text(s: &str) -> Option<Self> {
        Some(s.to_string())
    }
}
impl Value for Color32 {
    fn to_text(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r(), self.g(), self.b())
    }
    fn from_text(s: &str) -> Option<Self> {
        let h = s.trim_start_matches('#');
        if h.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}
impl Value for ColorMode {
    fn to_text(&self) -> String {
        format!("{self:?}").to_lowercase()
    }
    fn from_text(s: &str) -> Option<Self> {
        match s {
            "mood" => Some(ColorMode::Mood),
            "fixed" => Some(ColorMode::Fixed),
            "rainbow" => Some(ColorMode::Rainbow),
            _ => None,
        }
    }
}

macro_rules! fields {
    ($($f:ident),* $(,)?) => {
        impl Settings {
            fn write_fields(&self, out: &mut String) {
                $( out.push_str(&format!("{}={}\n", stringify!($f), Value::to_text(&self.$f))); )*
            }
            fn read_field(&mut self, key: &str, val: &str) {
                match key {
                    $( stringify!($f) => if let Some(v) = Value::from_text(val) { self.$f = v; }, )*
                    _ => {}
                }
            }
        }
    };
}

fields!(
    size, opacity, color_mode, fixed_color, rainbow_speed, antenna, cheeks, shadow, shine,
    eyes_follow, blinking, effects, smooth_60fps, fur_amount, fur_length, fur_thickness, fur_sway,
    fur_speed, head_tuft, body_fuzz, fur_contrast, walk, walk_speed, walk_range, walk_pause, on_top,
    bounce, jump_height, hearts, sleep, sleep_after_min, wake_on_hover, chattiness, bubble_time,
    text_size, greet, react_to_moods, ride_comments, voice, voice_auto, voice_all, voice_cute, voice_volume, sfx, sfx_volume, busy_cpu, stressed_cpu, overheat_cpu,
    overheat_secs, stuffed_ram, cpu_smoothing, disk_alert, disk_drive, disk_alert_gb,
    disk_alert_pct, disk_alert_every_min, ram_alert, ram_alert_pct, water_every_min,
    break_every_min, weather, weather_place, weather_lat, weather_lon, weather_every_h, weather_last,
    update_check,
);

impl Settings {
    pub fn dir() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Byte"))
    }

    pub fn path() -> Option<PathBuf> {
        Self::dir().map(|d| d.join("settings.ini"))
    }

    pub fn load() -> Self {
        let mut s = Self::default();
        if let Some(text) = Self::path().and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('#') || line.starts_with(';') {
                    continue;
                }
                if let Some((k, v)) = line.split_once('=') {
                    s.read_field(k.trim(), v.trim());
                }
            }
        }
        s.fix_up();
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = String::from("# Byte desktop pet settings. Edit in Byte (right-click > Settings) or here.\n");
        self.write_fields(&mut out);
        std::fs::write(path, out)
    }

    /// Keep values sane even if the file was edited by hand.
    pub fn fix_up(&mut self) {
        self.size = self.size.clamp(0.5, 2.5);
        self.opacity = self.opacity.clamp(0.2, 1.0);
        self.chattiness = self.chattiness.min(3);
        self.text_size = self.text_size.clamp(10.0, 24.0);
        self.cpu_smoothing = self.cpu_smoothing.clamp(0.0, 0.95);
        self.voice_volume = self.voice_volume.clamp(0.0, 1.0);
        self.sfx_volume = self.sfx_volume.clamp(0.0, 1.0);
        self.weather_every_h = self.weather_every_h.clamp(1.0, 24.0);
        self.stressed_cpu = self.stressed_cpu.max(self.busy_cpu + 1.0);
        self.overheat_cpu = self.overheat_cpu.max(self.stressed_cpu + 1.0);
        self.sleep_after_min = self.sleep_after_min.max(0.25);
    }
}
