//! Only in testing builds: draws Byte frame by frame for the pictures on GitHub, so they are sharp
//! and smooth however busy the PC is.
//!
//! `byte-pet --clip out.mkv` records the little story below (needs ffmpeg), and
//! `byte-pet --clip out.png` draws the five moods in a row. `byte-pet --clip busy.mkv` (or another
//! mood) records only Byte in that mood, for the website.

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align2, Color32, FontId, Rect, ViewportCommand, pos2, vec2};

use crate::{Bubble, Heart, Hello, JUMP_TIME, MOODS, Mood, Pet, WIN_H, WIN_W};
use crate::settings::Settings;

const FPS: f32 = 20.0;
const LENGTH: f32 = 16.4;
const MOOD_LENGTH: f32 = 4.5;
const BACK: Color32 = Color32::from_rgb(0x1f, 0x22, 0x30);

/// From this second on: how busy the PC is, what Byte says and the caption.
const STORY: [(f32, f32, &str, &str); 10] = [
    (0.0, 12.0, "", "A furry pet for your desktop"),
    (2.4, 12.0, "Hi, I'm Byte!", "A furry pet for your desktop"),
    (4.4, 52.0, "", "Shows how your PC feels"),
    (5.7, 82.0, "So much work! Maybe close something?", "Shows how your PC feels"),
    (7.7, 97.0, "I'M MELTING! CPU 97%!", "Shows how your PC feels"),
    (9.5, 14.0, "Ahh, much better.", "Shows how your PC feels"),
    (11.2, 12.0, "It's 29°C with some clouds in Colombo. It might rain later.", "Tells you the weather, out loud"),
    (14.0, 4.0, "", "Naps when you're away"),
    (16.0, 4.0, "", "Naps when you're away"),
    (99.0, 0.0, "", ""),
];

pub fn run(out: String) -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Byte: recording").with_decorations(false).with_resizable(false),
        ..Default::default()
    };
    eframe::run_native(
        "Byte clip",
        options,
        Box::new(|cc| {
            let settings = Settings { voice: false, sfx: false, stuffed_ram: 200.0, ..Default::default() };
            let mut pet = Pet::new(pos2(0.0, 0.0), &cc.egui_ctx, settings, Hello::Normal, None).map_err(|e| format!("{e}"))?;
            pet.bubble = None;
            pet.next_bubble = None;
            let name = std::path::Path::new(&out).file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            let only = ["calm", "busy", "stressed", "hot", "asleep"].iter().position(|n| *n == name).map(|i| MOODS[i]);
            Ok(Box::new(Clip { pet, only, still: out.ends_with(".png"), out, warm_up: 0, frame: 0, cpu: 12.0, encoder: None, shot: Arc::default() }))
        }),
    )
}

struct Clip {
    pet: Pet,
    out: String,
    still: bool,
    /// Record just this mood.
    only: Option<Mood>,
    warm_up: u32,
    frame: u32,
    cpu: f32,
    encoder: Option<Child>,
    /// The last frame as it was drawn, once it has been read back.
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

impl Clip {
    /// Size in points, and pixels per point.
    fn canvas(&self) -> (egui::Vec2, f32) {
        match (self.still, self.only) {
            (true, _) => (vec2(600.0, 170.0), 2.0),
            (_, Some(_)) => (vec2(180.0, 180.0), 4.0),
            _ => (vec2(400.0, 240.0), 2.0),
        }
    }

    /// Hands one picture to ffmpeg. False once something went wrong.
    fn save(&mut self, image: &egui::ColorImage) -> bool {
        let [w, h] = image.resolution();
        if self.encoder.is_none() {
            let codec: &[&str] = if self.still { &["-frames:v", "1"] } else { &["-c:v", "ffv1"] };
            self.encoder = Command::new("ffmpeg")
                .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &FPS.to_string(), "-i", "-"])
                .args(codec)
                .arg(&self.out)
                .stdin(Stdio::piped())
                .spawn()
                .ok();
        }
        let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
        self.encoder.as_mut().and_then(|e| e.stdin.as_mut()).is_some_and(|i| i.write_all(&bytes).is_ok())
    }

    fn finish(&mut self) {
        if let Some(mut e) = self.encoder.take() {
            drop(e.stdin.take());
            let _ = e.wait();
        }
        std::process::exit(0);
    }

    /// Byte's state one frame later.
    fn step(&mut self) {
        let dt = 1.0 / FPS;
        let t = self.frame as f32 * dt;
        if let Some(mood) = self.only {
            self.pet.t += dt;
            (self.pet.mood, self.pet.color) = (mood, mood.color());
            self.pet.blink = if (t - 2.5).abs() < 0.06 { 0.1 } else { 0.0 };
            self.frame += 1;
            return;
        }
        let i = STORY.iter().rposition(|s| s.0 <= t).unwrap_or(0);
        let (from, cpu, line, _) = STORY[i];
        let p = &mut self.pet;
        p.t += dt;
        self.cpu += (cpu - self.cpu) * (dt * 5.0).min(1.0);
        p.mood = match self.cpu {
            _ if t >= 14.0 => Mood::Sleepy,
            c if c > p.settings.overheat_cpu => Mood::Overheated,
            c if c > p.settings.stressed_cpu => Mood::Stressed,
            c if c > p.settings.busy_cpu => Mood::Busy,
            _ => Mood::Calm,
        };
        p.color = p.color.lerp_to_gamma(p.mood.color(), (dt * 4.0).min(1.0));
        p.walking = t < 2.4;
        p.facing = 1.0;
        p.blink = if [3.3, 5.2, 10.6, 12.6].iter().any(|b| (t - b).abs() < 0.06) { 0.1 } else { 0.0 };
        // It hops when it feels better.
        p.jump = (p.jump - dt).max(0.0);
        let relieved = STORY[5].0 + 0.5;
        if t - dt < relieved && t >= relieved {
            p.jump = JUMP_TIME;
            p.hearts = [-16.0, 2.0, 20.0].iter().map(|x| Heart { offset: vec2(*x, 0.0), age: 0.0 }).collect();
        }
        for h in &mut p.hearts {
            h.age += dt;
        }
        p.hearts.retain(|h| h.age < 1.4);
        let wait = if i == 5 { 0.5 } else { 0.25 };
        p.bubble = (!line.is_empty() && t > from + wait).then(|| Bubble { text: line.into(), left: 10.0, news: false });
        self.frame += 1;
    }

    fn draw_story(&self, ui: &egui::Ui) {
        let (size, _) = self.canvas();
        let t = self.frame as f32 / FPS;
        let p = ui.painter();
        let all = Rect::from_min_size(pos2(0.0, 0.0), size);
        let floor = size.y - 10.0;
        p.rect_filled(Rect::from_min_max(pos2(0.0, floor), all.max), 0.0, Color32::from_rgb(0x2a, 0x2e, 0x40));

        let x = if t < 2.4 { -60.0 + 260.0 * t / 2.4 } else { 200.0 };
        let cell = Rect::from_min_size(pos2(x - WIN_W * 0.5, floor + 8.0 - WIN_H), vec2(WIN_W, WIN_H));
        self.pet.draw(p, cell, None, false);

        let small = FontId::proportional(12.0);
        let text = Color32::from_rgb(0xdc, 0xde, 0xeb);
        p.text(pos2(16.0, 19.0), Align2::LEFT_CENTER, "CPU", small.clone(), text);
        let bar = Rect::from_min_size(pos2(44.0, 16.0), vec2(72.0, 6.0));
        p.rect_filled(bar, 3.0, Color32::from_rgb(0x38, 0x3d, 0x54));
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * self.cpu / 100.0, 6.0)), 3.0, self.pet.color);
        p.text(pos2(123.0, 19.0), Align2::LEFT_CENTER, format!("{:.0}%", self.cpu), small.clone(), text);
        let caption = STORY.iter().rfind(|s| s.0 <= t).map_or("", |s| s.3);
        p.text(pos2(size.x - 16.0, 19.0), Align2::RIGHT_CENTER, caption, small, text);

        let fade = ((t - (LENGTH - 0.4)) / 0.4).clamp(0.0, 1.0);
        p.rect_filled(all, 0.0, BACK.gamma_multiply(fade));
    }
}

impl eframe::App for Clip {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        BACK.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (size, ppp) = self.canvas();
        ctx.request_repaint();
        if self.warm_up < 30 {
            self.warm_up += 1;
            ctx.set_pixels_per_point(ppp);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        } else {
            let shot = self.shot.lock().ok().and_then(|mut s| s.take());
            let length = if self.only.is_some() { MOOD_LENGTH } else { LENGTH };
            if let Some(image) = shot {
                if !self.save(&image) || self.still || self.frame as f32 / FPS >= length {
                    self.finish();
                }
                self.step();
            }
            let slot = self.shot.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(image);
                }
            });
        }
        if self.still {
            self.pet.t = 0.9;
            for (i, mood) in MOODS.into_iter().enumerate() {
                (self.pet.mood, self.pet.color) = (mood, mood.color());
                let x = size.x * (i as f32 + 0.5) / MOODS.len() as f32;
                let cell = Rect::from_min_size(pos2(x - WIN_W * 0.5, size.y - 4.0 - WIN_H), vec2(WIN_W, WIN_H));
                self.pet.draw(ui.painter(), cell, None, false);
            }
        } else if self.only.is_some() {
            let cell = Rect::from_min_size(pos2((size.x - WIN_W) * 0.5, size.y - 4.0 - WIN_H), vec2(WIN_W, WIN_H));
            self.pet.draw(ui.painter(), cell, None, false);
        } else {
            self.draw_story(ui);
        }
    }
}
