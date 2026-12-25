//! The settings pages (all but About, which has its own file).

use eframe::egui::{self, Align2, Color32, Rect, Ui, pos2, vec2};
use sysinfo::System;

use crate::about::{BLUE, GRAY, Icon, NARROW, RED, bold, button, button_width, card, font, full_row, one_line, DIM, TEXT};
use crate::controls::{Unit, group};
use crate::settings::{ColorMode, Settings};
use crate::sfx::Sound;
use crate::voice::Download;
use crate::weather::Search;
use crate::{MOODS, Mood, Pet, Tab, fmt_bytes, fmt_duration, home_position, install, update, win};

const SWATCHES: [(Color32, &str); 6] = [
    (Color32::from_rgb(170, 120, 255), "Violet"),
    (Color32::from_rgb(255, 130, 190), "Pink"),
    (Color32::from_rgb(90, 190, 255), "Sky"),
    (Color32::from_rgb(255, 210, 90), "Gold"),
    (Color32::from_rgb(240, 240, 245), "Snow"),
    (Color32::from_rgb(70, 70, 85), "Night"),
];

/// Name, amount, length, sway and thickness of the ready-made coats.
const COATS: [(&str, f32, f32, f32, f32); 5] = [
    ("Smooth", 0.0, 1.0, 1.0, 1.0),
    ("Fuzzy", 0.6, 0.6, 0.8, 0.8),
    ("Fluffy", 1.0, 1.0, 1.0, 1.0),
    ("Shaggy", 1.6, 1.7, 1.3, 1.1),
    ("Wild", 2.0, 2.3, 2.6, 1.3),
];

/// The computer's name and Windows version. Asking Windows is slow, so only once.
fn computer() -> &'static (String, String) {
    static FACTS: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
    FACTS.get_or_init(|| (System::host_name().unwrap_or_default(), System::long_os_version().unwrap_or_default()))
}

impl Pet {
    /// The card on top of a page: the live Byte, so every change shows at once, and what the page is for.
    pub fn page_head(&mut self, ui: &mut Ui) {
        let mood = format!("Byte is {} right now.", self.mood.name());
        let (title, about, now, action) = match self.tab {
            Tab::Look => ("Look", "Size, color and face. Changes show right away.", mood, ""),
            Tab::Fur => ("Fur", "From smooth to wild. Changes show right away.", mood, ""),
            Tab::Behavior => ("Behavior", "How Byte walks, bounces and sleeps.", mood, "Back to the corner"),
            Tab::Talking => ("Talking", "What Byte says, and how it sounds.", mood, "Say something"),
            Tab::Moods => ("Moods", "What makes Byte busy, stressed or hot.", mood, ""),
            Tab::Alerts => ("Alerts", "Warnings, reminders and the weather.", self.fill("{drive} has {free} free."), "Check the drive"),
            Tab::Details => ("Details", "Your PC in numbers, updated every second.", mood, ""),
            Tab::App | Tab::About => ("App", "Updates, startup and removing Byte.", format!("Version {}", install::VERSION), "Quit Byte"),
        };
        let below = ui.available_width() < NARROW && !action.is_empty();
        let rect = full_row(ui, if below { 160.0 } else { 122.0 });
        card(ui, rect);
        self.about_pet(ui, rect.min + vec2(58.0, 113.0));
        let bw = if action.is_empty() { 0.0 } else { button_width(ui, action, false) };
        let p = ui.painter();
        let x = rect.left() + 113.0;
        let width = rect.right() - x - 17.0 - if below || action.is_empty() { 0.0 } else { bw + 24.0 };
        p.text(pos2(x, rect.top() + 34.0), Align2::LEFT_CENTER, title, bold(23.0), TEXT);
        one_line(p, pos2(x, rect.top() + 63.0), about, font(14.0), TEXT, width);
        p.circle_filled(pos2(x + 4.0, rect.top() + 86.5), 4.0, self.mood.color());
        one_line(p, pos2(x + 15.0, rect.top() + 86.0), &now, font(13.0), DIM, width - 15.0);
        if action.is_empty() {
            return;
        }
        let at = if below { pos2(x, rect.top() + 110.0) } else { pos2(rect.right() - 21.0 - bw, rect.center().y - 16.0) };
        if button(ui, Rect::from_min_size(at, vec2(bw, 32.0)), "head", action, None, false) {
            match self.tab {
                Tab::Behavior => {
                    // The Settings window has its own viewport; send to the pet's window.
                    self.pos = home_position(self.ppp, self.settings.size).unwrap_or(self.pos);
                    self.walk_target = None;
                    ui.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::OuterPosition(self.pos));
                }
                Tab::Talking => self.poke(),
                Tab::Alerts => {
                    self.stats.read_disks();
                    let low = self.stats.disk_low(&self.settings);
                    let text = self.fill(if low { "Your {drive} drive has only {free} free. Time to clean up!" } else { "Your {drive} drive is fine: {free} free." });
                    self.answer(text, 6.0);
                }
                _ => ui.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close),
            }
        }
    }

    pub fn page_look(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        group(ui, "Size and color", |r| {
            r.slider(Icon::Resize, "Size", "How big Byte is on your desktop.", &mut s.size, 0.5..=2.5, Unit::Percent);
            r.slider(Icon::Eye, "Opacity", "Make Byte see-through so it never blocks what's behind it.", &mut s.opacity, 0.2..=1.0, Unit::Percent);
            const MODES: [ColorMode; 3] = [ColorMode::Mood, ColorMode::Fixed, ColorMode::Rainbow];
            let hint = match s.color_mode {
                ColorMode::Mood => "The color shows how your PC feels.",
                ColorMode::Fixed => "Your favorite color. The face still shows the mood.",
                ColorMode::Rainbow => "Slowly cycles through all colors.",
            };
            let chosen = MODES.iter().position(|m| *m == s.color_mode);
            if let Some(i) = r.choice(Icon::Drop, "Body color", hint, chosen, &["By mood", "Fixed", "Rainbow"]) {
                s.color_mode = MODES[i];
            }
            match s.color_mode {
                ColorMode::Fixed => r.colors(Icon::Smile, "Pick a color", "Choose one of these or make your own.", &mut s.fixed_color, &SWATCHES),
                ColorMode::Rainbow => r.slider(Icon::Bolt, "Rainbow speed", "How fast the colors change.", &mut s.rainbow_speed, 0.1..=5.0, Unit::Plain("×")),
                ColorMode::Mood => {}
            }
        });

        group(ui, "Try a mood", |r| {
            let chosen = self.preview_mood.map_or(Some(0), |m| MOODS.iter().position(|x| *x == m).map(|i| i + 1));
            let names = ["Auto", "Calm", "Busy", "Stressed", "Hot", "Asleep"];
            if let Some(i) = r.choice(Icon::Smile, "Mood", "See each one without stressing your PC. Auto is live.", chosen, &names) {
                self.preview_mood = i.checked_sub(1).map(|i| MOODS[i]);
            }
        });

        group(ui, "Face and body", |r| {
            r.switch(Icon::Antenna, "Antenna", "Its ball glows brighter when the network is busy.", &mut s.antenna);
            r.switch(Icon::Heart, "Rosy cheeks", "They puff up when memory is nearly full or when you hover.", &mut s.cheeks);
            r.switch(Icon::Moon, "Shadow", "A soft shadow that shrinks when Byte jumps.", &mut s.shadow);
            r.switch(Icon::Sun, "Belly glow and shine", "Soft highlights that make the 3D body pop.", &mut s.shine);
            r.switch(Icon::Eye, "Eyes follow the mouse", "Byte looks at your cursor anywhere on screen.", &mut s.eyes_follow);
            r.switch(Icon::Smile, "Blinking", "Byte blinks every few seconds.", &mut s.blinking);
            r.switch(Icon::Drop, "Mood effects", "Sweat drops, steam, Zzz and hearts.", &mut s.effects);
            r.switch(Icon::Bolt, "Smooth animation (60 fps)", "Silkier motion, but uses a little more CPU and battery.", &mut s.smooth_60fps);
        });
    }

    pub fn page_fur(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        group(ui, "Coat", |r| {
            let same = |a: f32, b: f32| (a - b).abs() < 0.005;
            let chosen = COATS.iter().position(|c| same(s.fur_amount, c.1) && same(s.fur_length, c.2) && same(s.fur_sway, c.3) && same(s.fur_thickness, c.4));
            if let Some(i) = r.choice(Icon::Fur, "Style", "Start here, then fine-tune below.", chosen, &COATS.map(|c| c.0)) {
                (_, s.fur_amount, s.fur_length, s.fur_sway, s.fur_thickness) = COATS[i];
                s.body_fuzz = s.fur_amount > 0.0;
                s.head_tuft = s.fur_amount > 0.0;
            }
        });
        group(ui, "Strands", |r| {
            r.slider(Icon::Boxes, "Amount", "How many strands. 0% is smooth, no fur.", &mut s.fur_amount, 0.0..=2.0, Unit::Percent);
            r.slider(Icon::Resize, "Length", "How far the fur sticks out.", &mut s.fur_length, 0.3..=2.5, Unit::Percent);
            r.slider(Icon::Fur, "Thickness", "Thin wisps or thick tufts.", &mut s.fur_thickness, 0.4..=2.0, Unit::Percent);
            r.slider(Icon::Sun, "Contrast", "How much darker the roots are than the tips.", &mut s.fur_contrast, 0.0..=2.0, Unit::Percent);
        });
        group(ui, "Movement", |r| {
            r.slider(Icon::Wave, "Sway", "How much the fur waves. More when Byte is stressed.", &mut s.fur_sway, 0.0..=3.0, Unit::Percent);
            r.slider(Icon::Bolt, "Sway speed", "How fast the fur waves.", &mut s.fur_speed, 0.2..=3.0, Unit::Percent);
        });
        group(ui, "Extras", |r| {
            r.switch(Icon::Fur, "Head tuft", "A curly tuft of hair on top of the head.", &mut s.head_tuft);
            r.switch(Icon::Smile, "Body fuzz", "Short fuzz over the sides of the body.", &mut s.body_fuzz);
        });
    }

    pub fn page_behavior(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        group(ui, "Window", |r| {
            r.switch(Icon::Layers, "Stay on top", "Keep Byte above other windows.", &mut s.on_top);
        });
        group(ui, "Walking", |r| {
            r.switch(Icon::Walk, "Walk around", "Byte strolls along the taskbar when it's calm or busy.", &mut s.walk);
            r.slider(Icon::Bolt, "Walking speed", "How fast Byte walks.", &mut s.walk_speed, 0.2..=3.0, Unit::Percent);
            r.slider(Icon::Resize, "Walk distance", "How far Byte wanders in one go.", &mut s.walk_range, 60.0..=2000.0, Unit::Plain(" px"));
            r.slider(Icon::Clock, "Rest between walks", "The average pause between strolls.", &mut s.walk_pause, 2.0..=180.0, Unit::Plain(" s"));
        });
        group(ui, "Bouncing", |r| {
            r.slider(Icon::Wave, "Idle bounce", "How much Byte bobs while standing. 0% stands still.", &mut s.bounce, 0.0..=2.5, Unit::Percent);
            r.slider(Icon::Jump, "Jump height", "How high Byte jumps when clicked.", &mut s.jump_height, 0.0..=2.5, Unit::Percent);
            r.switch(Icon::Heart, "Hearts when clicked", "Little hearts float up when you poke Byte.", &mut s.hearts);
        });
        group(ui, "Sleeping", |r| {
            r.switch(Icon::Moon, "Fall asleep when you're away", "Byte naps when the mouse and keyboard rest for a while.", &mut s.sleep);
            r.slider(Icon::Clock, "Fall asleep after", "Minutes without input before Byte naps.", &mut s.sleep_after_min, 0.25..=60.0, Unit::Plain(" min"));
            r.switch(Icon::Sun, "Wake up when you hover", "Moving the mouse over Byte wakes it.", &mut s.wake_on_hover);
        });
    }

    pub fn page_talking(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        group(ui, "How much Byte talks", |r| {
            let hint = match s.chattiness {
                0 => "Only when you click it, and for alerts you turned on.",
                1 => "A remark every 10 to 25 minutes.",
                2 => "A remark every 3 to 7 minutes.",
                _ => "A remark every 1 to 2 minutes.",
            };
            if let Some(i) = r.choice(Icon::Chat, "Chattiness", hint, Some(s.chattiness as usize), &["Silent", "Quiet", "Normal", "Chatty"]) {
                s.chattiness = i as u8;
            }
        });
        if self.voice.installed() {
            group(ui, "Voice", |r| {
                r.switch(Icon::Chat, "Speak out loud", "Byte talks to you. It stays quiet while a full-screen app is open.", &mut s.voice);
                let hint = if s.voice_all { "Every speech bubble." } else { "Warnings, reminders, weather, updates, and when you click Byte." };
                if let Some(i) = r.choice(Icon::Bell, "What to say", hint, Some(s.voice_all as usize), &["Important only", "Everything"]) {
                    s.voice_all = i == 1;
                }
                if let Some(i) = r.choice(Icon::Smile, "Style", "How the voice sounds. Press Say something to hear it.", Some(s.voice_cute as usize), &["Natural", "Cute"]) {
                    s.voice_cute = i == 1;
                }
                r.slider(Icon::Wave, "Volume", "How loud Byte speaks.", &mut s.voice_volume, 0.0..=1.0, Unit::Percent);
            });
        } else {
            group(ui, "Voice", |r| {
                let state = self.voice.download();
                if let Download::Getting(f) = state {
                    r.meter(Icon::Download, "Downloading the voice", &format!("{:.0}%", f * 100.0), f, crate::about::ACCENT);
                    return;
                }
                let (hint, text) = match &state {
                    Download::Failed(why) => (why.as_str(), "Try again"),
                    _ => ("Byte can speak out loud. 15 MB from GitHub, then it works without internet.", "Download voice"),
                };
                if r.action(Icon::Download, "Give Byte a voice", hint, text, BLUE) {
                    s.voice = true;
                    self.voice.start_download();
                }
            });
        }
        let mut try_sound = false;
        group(ui, "Sound effects", |r| {
            try_sound = r.switch(Icon::Bell, "Cute little sounds", "Boops, pops and chimes. They work with or without the voice.", &mut s.sfx) && s.sfx;
            r.slider(Icon::Wave, "Effects volume", "How loud the little sounds are.", &mut s.sfx_volume, 0.0..=1.0, Unit::Percent);
        });
        group(ui, "Speech bubbles", |r| {
            r.slider(Icon::Clock, "Bubble time", "How long speech bubbles stay up.", &mut s.bubble_time, 0.4..=3.0, Unit::Percent);
            r.slider(Icon::Letter, "Text size", "The size of the letters in speech bubbles.", &mut s.text_size, 10.0..=24.0, Unit::Plain(" pt"));
        });
        group(ui, "When to speak up", |r| {
            r.switch(Icon::Smile, "Say hello at start", "A greeting when Byte starts.", &mut s.greet);
            r.switch(Icon::Chip, "React to mood changes", "\"Phew, Chrome is making me sweat!\" and \"Oh, you're back!\"", &mut s.react_to_moods);
            r.switch(Icon::Walk, "Comment when carried", "\"Wheee!\" when you drag Byte around.", &mut s.ride_comments);
        });
        if try_sound {
            self.sound(Sound::Boop);
        }
    }

    pub fn page_moods(&mut self, ui: &mut Ui) {
        let (cpu, mem) = (self.stats.cpu, self.stats.mem);
        let s = &mut self.settings;
        group(ui, "Right now", |r| {
            r.mood_scale(
                cpu,
                [
                    (0.0, Mood::Calm.color(), "Calm"),
                    (s.busy_cpu, Mood::Busy.color(), "Busy"),
                    (s.stressed_cpu, Mood::Stressed.color(), "Stressed"),
                    (s.overheat_cpu, Mood::Overheated.color(), "Hot"),
                ],
            );
            r.meter(Icon::Memory, "Memory", &format!("{mem:.0}%"), mem / 100.0, Mood::Sleepy.color());
        });
        group(ui, "CPU level for each mood", |r| {
            r.slider(Icon::Chip, "Busy above", "Yellow, with focused eyebrows.", &mut s.busy_cpu, 5.0..=95.0, Unit::Plain("%"));
            r.slider(Icon::Drop, "Stressed above", "Orange, sweating and worried.", &mut s.stressed_cpu, 10.0..=98.0, Unit::Plain("%"));
            r.slider(Icon::Sun, "Overheating above", "Red and steaming, eyes shut.", &mut s.overheat_cpu, 15.0..=99.0, Unit::Plain("%"));
            r.slider(Icon::Clock, "Overheats after", "How long the CPU must stay that high.", &mut s.overheat_secs, 1.0..=60.0, Unit::Plain(" s"));
        });
        group(ui, "Other signals", |r| {
            r.slider(Icon::Memory, "Stuffed cheeks above", "Byte puffs out its cheeks when memory is this full.", &mut s.stuffed_ram, 40.0..=99.0, Unit::Plain("%"));
            r.slider(Icon::Wave, "Calmness", "Higher ignores short CPU spikes. Lower reacts at once.", &mut s.cpu_smoothing, 0.0..=0.95, Unit::Percent);
        });
        // Keep the levels in order.
        s.stressed_cpu = s.stressed_cpu.max(s.busy_cpu + 1.0);
        s.overheat_cpu = s.overheat_cpu.max(s.stressed_cpu + 1.0);
    }

    pub fn page_alerts(&mut self, ui: &mut Ui) {
        let drives: Vec<(String, String)> =
            self.stats.drives.iter().map(|d| (d.mount.clone(), format!("{} {} ({} free)", d.mount.trim_end_matches('\\'), d.label, fmt_bytes(d.free)))).collect();
        let s = &mut self.settings;
        group(ui, "Low disk space", |r| {
            r.switch(Icon::Bell, "Warn me", "Byte tells you when the drive is getting full.", &mut s.disk_alert);
            r.list(Icon::Disk, "Drive to watch", "The drive Byte keeps an eye on.", &mut s.disk_drive, &drives);
            r.slider(Icon::Disk, "When free space is below", "Warns under this many GB...", &mut s.disk_alert_gb, 1.0..=500.0, Unit::Plain(" GB"));
            r.slider(Icon::Disk, "Or below", "...or under this share of the drive.", &mut s.disk_alert_pct, 1.0..=50.0, Unit::Plain("%"));
            r.slider(Icon::Clock, "Remind every", "How often to repeat the warning.", &mut s.disk_alert_every_min, 5.0..=480.0, Unit::Plain(" min"));
        });
        group(ui, "Memory", |r| {
            r.switch(Icon::Bell, "Warn when memory is high", "Names the app that uses the most, at most every 10 minutes.", &mut s.ram_alert);
            r.slider(Icon::Memory, "Memory above", "Warns when more than this is in use.", &mut s.ram_alert_pct, 50.0..=99.0, Unit::Plain("%"));
        });
        let next = |every: f32, left: f32, what: &str| {
            if every > 0.0 {
                format!("Next one in about {:.0} min of PC time.", (left.min(every * 60.0) / 60.0).max(0.0).ceil())
            } else {
                format!("{what} Off at 0.")
            }
        };
        let water = next(s.water_every_min, self.next_water, "A friendly nudge while you're at the PC.");
        let rest = next(s.break_every_min, self.next_break, "Stretch and rest your eyes.");
        group(ui, "Healthy reminders", |r| {
            r.slider(Icon::Drop, "Drink water every", &water, &mut s.water_every_min, 0.0..=180.0, Unit::Plain(" min"));
            r.slider(Icon::Cup, "Take a break every", &rest, &mut s.break_every_min, 0.0..=180.0, Unit::Plain(" min"));
        });
        let mut ask = false;
        group(ui, "Weather", |r| {
            let place = if s.weather_place.is_empty() { "Pick your city below first.".to_string() } else { format!("For {}.", s.weather_place) };
            r.switch(Icon::Sun, "Tell me the weather", &place, &mut s.weather);
            s.weather &= !s.weather_place.is_empty();
            if r.text(Icon::Page, "Your city", "Type its name, then pick it from the list.", &mut self.weather.query, "Search a city") {
                self.weather.typed();
            }
            match self.weather.search() {
                Search::Nothing => {}
                Search::Busy => r.note("Searching..."),
                Search::Failed => r.note("Could not search. Is the internet working?"),
                Search::Found(list) if list.is_empty() => r.note("No city found with that name."),
                Search::Found(list) => {
                    for p in list {
                        if r.pick(&p.name) {
                            (s.weather_place, s.weather_lat, s.weather_lon, s.weather) = (p.name, p.lat, p.lon, true);
                            self.weather.clear_search();
                            ask = true;
                        }
                    }
                }
            }
            r.slider(Icon::Clock, "Tell it every", "Only while you're at the PC.", &mut s.weather_every_h, 1.0..=24.0, Unit::Plain(" h"));
            if !s.weather_place.is_empty() {
                let text = if self.weather.is_busy() { "Looking..." } else { "Tell me now" };
                ask |= r.action(Icon::Chat, "Weather now", "From open-meteo.com. Only your city is sent.", text, GRAY);
            }
        });
        if ask {
            self.weather.ask(s);
        }
        // Restart the countdowns when the interval changes a lot.
        self.next_water = self.next_water.min(s.water_every_min * 60.0);
        self.next_break = self.next_break.min(s.break_every_min * 60.0);
    }

    pub fn page_details(&mut self, ui: &mut Ui) {
        let st = &self.stats;
        group(ui, "Your PC", |r| {
            let load = if st.cpu >= self.settings.overheat_cpu {
                Mood::Overheated
            } else if st.cpu >= self.settings.stressed_cpu {
                Mood::Stressed
            } else if st.cpu >= self.settings.busy_cpu {
                Mood::Busy
            } else {
                Mood::Calm
            };
            r.meter(Icon::Chip, "Processor", &format!("{:.0}% of {} cores", st.cpu, st.cores), st.cpu / 100.0, load.color());
            r.meter(Icon::Memory, "Memory", &format!("{} of {} ({:.0}%)", fmt_bytes(st.mem_used), fmt_bytes(st.mem_total), st.mem), st.mem / 100.0, Mood::Sleepy.color());
            for d in &st.drives {
                let used = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                let color = if used > 0.9 { Mood::Overheated.color() } else { Mood::Calm.color() };
                let name = format!("Drive {} {}", d.mount.trim_end_matches('\\'), d.label);
                r.meter(Icon::Disk, name.trim_end(), &format!("{} free of {}", fmt_bytes(d.free), fmt_bytes(d.total)), used, color);
            }
        });
        group(ui, "Network", |r| {
            r.fact(Icon::Download, "Download", &format!("{}/s", fmt_bytes(st.net_down as u64)));
            r.fact(Icon::Jump, "Upload", &format!("{}/s", fmt_bytes(st.net_up as u64)));
            r.fact(Icon::Clock, "Since Byte started", &format!("{} down, {} up", fmt_bytes(st.total_down), fmt_bytes(st.total_up)));
        });
        group(ui, "Busiest apps", |r| {
            r.table(["App", "CPU", "Memory"], st.top.iter().map(|(name, cpu, mem)| [name.to_string(), format!("{cpu:.1}%"), fmt_bytes(*mem)]));
        });
        group(ui, "Byte's day", |r| {
            r.fact(Icon::Smile, "Mood", self.mood.name());
            r.fact(Icon::Clock, "Awake for", &fmt_duration(self.started.elapsed().as_secs()));
            r.fact(Icon::Heart, "Pokes", &self.pokes.to_string());
            r.fact(Icon::Jump, "Rides", &self.rides.to_string());
            r.fact(Icon::Walk, "Walked", &format!("{:.1} m", self.walked / 96.0 * 0.0254));
        });
        group(ui, "This computer", |r| {
            r.fact(Icon::Monitor, "Name", &computer().0);
            r.fact(Icon::Boxes, "Windows", &computer().1);
            r.fact(Icon::Clock, "Up for", &fmt_duration(System::uptime().unwrap_or_default()));
        });
    }

    pub fn page_app(&mut self, ui: &mut Ui) {
        use update::State;
        let state = self.updater.state();
        let (text, action, blue) = self.update_status();
        let mut pressed = false;
        group(ui, "Updates", |r| {
            if let State::Downloading(new, f) = &state {
                r.meter(Icon::Download, &format!("Downloading Byte {}", new.version), &format!("{:.0}%", f * 100.0), *f, crate::about::ACCENT);
            } else {
                pressed = r.action(Icon::Refresh, "Byte updates", &text, action, if blue { BLUE } else { GRAY });
            }
            if let State::Available(new) = &state {
                if r.action(Icon::Page, "What's new", &format!("Read about Byte {} on GitHub.", new.version), "Open page", GRAY) {
                    win::open_url(&new.page);
                }
            }
            r.switch(Icon::Clock, "Check automatically", "At start and twice a day. Nothing is installed until you say so.", &mut self.settings.update_check);
        });
        if pressed {
            self.press_update(action);
        }

        group(ui, "Startup and shortcuts", |r| {
            if r.switch(Icon::Power, "Start with Windows", "Byte appears by itself every time you sign in.", &mut self.autostart) {
                install::set_autostart(self.autostart);
                self.autostart = install::autostart_enabled();
            }
            if r.action(Icon::External, "Desktop shortcut", "Puts Byte's icon on your desktop.", "Add shortcut", GRAY) {
                let target = install::installed_exe().filter(|p| p.exists()).or_else(|| std::env::current_exe().ok());
                let ok = match (install::desktop_shortcut(), target) {
                    (Some(lnk), Some(exe)) => install::create_shortcut(&lnk, &exe),
                    _ => false,
                };
                self.note = Some(if ok { "Desktop shortcut created.".into() } else { "Could not create the shortcut.".into() });
            }
        });

        group(ui, "Installation", |r| {
            r.fact(Icon::Tag, "Version", install::VERSION);
            let place = install::installed_exe().filter(|_| install::is_installed()).map_or("Not installed".to_string(), |p| p.display().to_string());
            r.fact(Icon::Disk, "Installed at", &place);
            r.fact(Icon::Page, "Settings file", &Settings::path().map_or("-".to_string(), |p| p.display().to_string()));
            if r.action(Icon::Folder, "Settings folder", "Where Byte keeps your choices.", "Open folder", GRAY) {
                if let Some(dir) = Settings::dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(dir).spawn();
                }
            }
        });

        group(ui, "Remove", |r| {
            let hint = "Removes Byte, its shortcuts and settings. You'll be asked to confirm. Windows Settings > Apps works too.";
            if r.action(Icon::Trash, "Uninstall Byte", hint, "Uninstall...", RED) {
                if let Ok(me) = std::env::current_exe() {
                    let _ = std::process::Command::new(me).arg("--uninstall").spawn();
                }
            }
        });
    }
}
