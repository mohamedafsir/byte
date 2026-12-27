// Byte: a desktop pet that lives above your taskbar and shows how your PC is feeling.
//   calm (green) -> busy (yellow) -> stressed (orange, sweating) -> overheated (red, steaming)
//   asleep (blue, "Zzz") when you've been away for a while.
// Drag it anywhere, click it for a status report, right-click for options and Settings.
// Opening the downloaded .exe installs Byte for the current user (see install.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
#[cfg(feature = "dev")]
mod clip;
mod controls;
mod install;
mod pages;
mod settings;
mod sfx;
mod talk;
mod update;
mod voice;
mod weather;

use std::f32::consts::PI;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};
use egui::emath::TSTransform;
use settings::{ColorMode, Settings};
use sfx::Sound;
use talk::{Kind, Remark};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

/// Window size in points at size 100%. The pet sits at the bottom; the top is room for bubbles.
const WIN_W: f32 = 270.0;
const WIN_H: f32 = 260.0;
/// Body radius.
const R: f32 = 40.0;
/// Space under the feet for the shadow.
const GROUND_PAD: f32 = 10.0;
const JUMP_TIME: f32 = 0.6;

/// The window never gets smaller than this, however small Byte is, so the right-click menu
/// always fits. The empty part is invisible and lets clicks through.
const MIN_WIN: Vec2 = Vec2 { x: 270.0, y: 360.0 };

/// Window size in points for a given Byte size. Byte stands at the bottom center of it.
fn window_size(size: f32) -> Vec2 {
    vec2(WIN_W * size, WIN_H * size).max(MIN_WIN)
}

// Who made Byte, shown on the About page.
const AUTHOR_NAME: &str = "Mohamed Afsir";
const AUTHOR_EMAIL: &str = "afsir4571@gmail.com";
const AUTHOR_GITHUB: &str = "mohamedafsir";

/// What Byte says when it starts.
enum Hello {
    Normal,
    JustInstalled,
    Updated,
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);

    #[cfg(feature = "dev")]
    if let Some(i) = args.iter().position(|a| a == "--clip") {
        return clip::run(args.get(i + 1).cloned().unwrap_or("byte.mkv".into()));
    }
    if has("--gallery") {
        return run_gallery();
    }
    if has("--uninstall") {
        install::uninstall(has("--quiet"));
        return Ok(());
    }
    // Opening the downloaded exe installs Byte and starts the installed copy.
    if !has("--no-install") && !install::is_installed_copy() {
        match install::install() {
            Ok(exe) => {
                if !install::launch(&exe, &[if has("--updated") { "--updated" } else { "--welcome" }]) {
                    install::error("Byte was installed but could not start.\nOpen it from the Start menu.");
                }
                return Ok(());
            }
            Err(e) => install::error(&format!("Byte could not install itself:\n{e}\n\nIt will run from here this time.")),
        }
    }
    let signal = install::ShowSignal::new();
    let single = install::single_instance();
    // Testing builds taking pictures may run next to the real Byte.
    if single.is_none() && !(cfg!(feature = "dev") && std::env::var_os("BYTE_BACKDROP").is_some()) {
        // Byte is already running (e.g. opened again from the Start menu): show its Settings.
        if let Some(s) = &signal {
            s.raise();
        }
        return Ok(());
    };

    let settings = Settings::load();
    let hello = if has("--updated") {
        Hello::Updated
    } else if has("--welcome") {
        Hello::JustInstalled
    } else {
        Hello::Normal
    };
    let s = settings.size;
    let start = home_position(win::system_ppp(), s).unwrap_or(pos2(200.0, 200.0));
    let level = if settings.on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Byte")
            .with_inner_size(window_size(s))
            .with_position(start)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_window_level(level)
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Byte",
        options,
        Box::new(move |cc| {
            // egui always asks winit for a drop shadow on borderless windows. winit makes that shadow
            // by moving the content down 1 px, which leaves a visible 1 px line along the top of an
            // otherwise invisible window. Byte draws its own shadow, so switch it off.
            if let Some(window) = cc.winit_window() {
                use winit::platform::windows::WindowExtWindows as _;
                window.set_undecorated_shadow(false);
            }
            win::make_frameless(win::find_own_window("Byte"));
            let pet = Pet::new(start, &cc.egui_ctx, settings, hello, signal)
                .map_err(|e| format!("Byte could not read system info: {e}"))?;
            Ok(Box::new(pet))
        }),
    )
}

fn app_icon() -> Arc<egui::IconData> {
    Arc::new(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")).unwrap_or_default())
}

/// Bottom-right corner of the desktop, just above the taskbar, in points.
fn home_position(ppp: f32, size: f32) -> Option<Pos2> {
    let (_l, _t, r, b) = win::work_area()?;
    let win = window_size(size);
    Some(pos2(r / ppp - win.x - 30.0, b / ppp - win.y))
}

// ---------------------------------------------------------------------------
// Small Windows helpers (cursor, taskbar-free desktop area, idle time, DPI).
// ---------------------------------------------------------------------------
mod win {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SPI_GETWORKAREA, SystemParametersInfoW};

    /// Mouse position on screen, in physical pixels.
    pub fn cursor_pos() -> Option<(f32, f32)> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x as f32, p.y as f32))
    }

    /// Desktop area not covered by the taskbar, in physical pixels: (left, top, right, bottom).
    pub fn work_area() -> Option<(f32, f32, f32, f32)> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) };
        (ok != 0).then_some((r.left as f32, r.top as f32, r.right as f32, r.bottom as f32))
    }

    /// Seconds since the last keyboard or mouse input anywhere in Windows.
    pub fn idle_secs() -> f32 {
        let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            return 0.0;
        }
        let now = unsafe { GetTickCount() };
        now.wrapping_sub(info.dwTime) as f32 / 1000.0
    }

    /// Display scale (1.0 = 100%, 1.25 = 125%, ...).
    pub fn system_ppp() -> f32 {
        let dpi = unsafe { GetDpiForSystem() };
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }

    /// Finds this process's top-level window with the given title (0 if it doesn't exist yet).
    pub fn find_own_window(title: &str) -> isize {
        use windows_sys::Win32::Foundation::{HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId};

        struct Find {
            pid: u32,
            title: Vec<u16>,
            found: HWND,
        }
        unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> i32 {
            let find = unsafe { &mut *(lparam as *mut Find) };
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == find.pid {
                let mut buf = [0u16; 64];
                let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
                if n > 0 && buf[..n as usize] == find.title[..] {
                    find.found = hwnd;
                    return 0; // stop
                }
            }
            1
        }
        let mut find = Find { pid: std::process::id(), title: title.encode_utf16().collect(), found: std::ptr::null_mut() };
        unsafe { EnumWindows(Some(each), (&raw mut find) as LPARAM) };
        find.found as isize
    }

    /// Opens a link in the default browser or mail app.
    pub fn open_url(url: &str) {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (open, url) = (wide("open"), wide(url));
        unsafe { ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    }

    const FRAME: u32 = {
        use windows_sys::Win32::UI::WindowsAndMessaging::{WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME};
        WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME
    };
    const EDGES: u32 = {
        use windows_sys::Win32::UI::WindowsAndMessaging::{WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_WINDOWEDGE};
        WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME | WS_EX_APPWINDOW
    };

    /// Makes Byte's window frameless for good. winit rebuilds the whole window style, title bar
    /// included, on every change (such as switching click-through when the mouse reaches Byte),
    /// which made a title bar flash. This filters the style before Windows applies it, so the
    /// title bar never exists. Call once, on the window's thread, before the window is shown.
    pub fn make_frameless(hwnd: isize) {
        use windows_sys::Win32::Graphics::Dwm::{
            DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE,
            DWMWCP_DONOTROUND, DwmSetWindowAttribute,
        };
        use windows_sys::Win32::UI::Shell::SetWindowSubclass;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
        };
        if hwnd == 0 {
            return;
        }
        let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
        unsafe {
            SetWindowSubclass(hwnd, Some(frameless_proc), 1, 0);
            // Write the current styles back once so they go through the filter.
            SetWindowLongPtrW(hwnd, GWL_STYLE, GetWindowLongPtrW(hwnd, GWL_STYLE));
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE));
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
            );
        }
        let set = |attr: i32, value: u32| unsafe {
            DwmSetWindowAttribute(hwnd, attr as u32, (&raw const value).cast(), 4);
        };
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32);
        set(DWMWA_BORDER_COLOR, 0xFFFF_FFFE); // DWMWA_COLOR_NONE
        set(DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED as u32); // no shadow
    }

    unsafe extern "system" fn frameless_proc(
        hwnd: windows_sys::Win32::Foundation::HWND,
        msg: u32,
        wparam: usize,
        lparam: isize,
        id: usize,
        _data: usize,
    ) -> isize {
        use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GWL_STYLE, STYLESTRUCT, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCPAINT,
            WM_STYLECHANGING, WS_EX_TOOLWINDOW, WS_POPUP,
        };
        match msg {
            WM_STYLECHANGING => {
                let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
                // SAFETY: for this message lparam always points to a STYLESTRUCT we may edit.
                let style = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
                if wparam as i32 == GWL_STYLE {
                    style.styleNew = (style.styleNew & !FRAME) | WS_POPUP;
                } else if wparam as i32 == GWL_EXSTYLE {
                    // A tool window never gets a taskbar button or an Alt+Tab entry.
                    style.styleNew = (style.styleNew & !EDGES) | WS_EX_TOOLWINDOW;
                }
                result
            }
            WM_NCCALCSIZE if wparam != 0 => 0, // Byte's drawing area is the whole window
            WM_NCPAINT => 0,                   // there is no frame to paint
            // lparam -1: tell Windows not to repaint a title bar when focus changes.
            WM_NCACTIVATE => unsafe { DefSubclassProc(hwnd, msg, wparam, -1) },
            WM_NCDESTROY => unsafe {
                RemoveWindowSubclass(hwnd, Some(frameless_proc), id);
                DefSubclassProc(hwnd, msg, wparam, lparam)
            },
            _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
        }
    }
}
// ---------------------------------------------------------------------------
// What the pet knows about the PC.
// ---------------------------------------------------------------------------
struct DiskInfo {
    mount: String,
    label: String,
    free: u64,
    total: u64,
}

struct Stats {
    sys: System,
    disks: Disks,
    networks: Networks,
    cores: usize,
    /// Smoothed CPU use, 0–100.
    cpu: f32,
    /// RAM in use, 0–100.
    mem: f32,
    mem_used: u64,
    mem_total: u64,
    /// Bytes per second.
    net_down: f64,
    net_up: f64,
    /// Bytes since Byte started.
    total_down: u64,
    total_up: u64,
    drives: Vec<DiskInfo>,
    /// Busiest processes: (name without .exe, share of the whole CPU, memory bytes).
    top: Vec<(String, f32, u64)>,
    last_fast: Instant,
    last_procs: Instant,
    last_disk: Instant,
}

impl Stats {
    fn new() -> Result<Self, sysinfo::Error> {
        let mut sys = System::new()?;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut stats = Self {
            cores: sys.cpus().len().max(1),
            sys,
            disks: Disks::new_with_refreshed_list()?,
            networks: Networks::new_with_refreshed_list()?,
            cpu: 0.0,
            mem: 0.0,
            mem_used: 0,
            mem_total: 0,
            net_down: 0.0,
            net_up: 0.0,
            total_down: 0,
            total_up: 0,
            drives: Vec::new(),
            top: Vec::new(),
            last_fast: Instant::now(),
            last_procs: Instant::now(),
            last_disk: Instant::now(),
        };
        stats.read_disks();
        Ok(stats)
    }

    /// Returns true when new numbers came in. `smoothing` 0 = raw, 0.95 = very smooth.
    fn tick(&mut self, smoothing: f32) -> bool {
        let elapsed = self.last_fast.elapsed();
        if elapsed < Duration::from_secs(1) {
            return false;
        }
        self.last_fast = Instant::now();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.cpu = self.cpu * smoothing + self.sys.global_cpu_usage() * (1.0 - smoothing);
        self.mem_total = self.sys.total_memory().max(1);
        self.mem_used = self.sys.used_memory();
        self.mem = self.mem_used as f32 / self.mem_total as f32 * 100.0;

        self.networks.refresh(true);
        let down: u64 = self.networks.iter().map(|(_, d)| d.received()).sum();
        let up: u64 = self.networks.iter().map(|(_, d)| d.transmitted()).sum();
        let secs = elapsed.as_secs_f64().max(0.001);
        self.net_down = down as f64 / secs;
        self.net_up = up as f64 / secs;
        self.total_down += down;
        self.total_up += up;

        if self.last_procs.elapsed() >= Duration::from_secs(3) {
            self.last_procs = Instant::now();
            self.sys.refresh_processes(ProcessesToUpdate::All, true);
            let cores = self.cores as f32;
            let mut list: Vec<(String, f32, u64)> = self
                .sys
                .processes()
                .values()
                .filter(|p| p.pid().as_u32() != 0)
                .map(|p| {
                    let name = p.name().to_string_lossy();
                    (name.trim_end_matches(".exe").to_string(), p.cpu_usage() / cores, p.memory())
                })
                .collect();
            list.sort_by(|a, b| b.1.total_cmp(&a.1));
            list.truncate(5);
            self.top = list;
        }
        if self.last_disk.elapsed() >= Duration::from_secs(60) {
            self.read_disks();
        }
        true
    }

    fn read_disks(&mut self) {
        self.last_disk = Instant::now();
        self.disks.refresh(true);
        self.drives = self
            .disks
            .iter()
            .map(|d| DiskInfo {
                mount: d.mount_point().to_string_lossy().into_owned(),
                label: d.name().to_string_lossy().into_owned(),
                free: d.available_space(),
                total: d.total_space(),
            })
            .collect();
    }

    fn drive(&self, mount: &str) -> Option<&DiskInfo> {
        self.drives
            .iter()
            .find(|d| d.mount.eq_ignore_ascii_case(mount))
            .or_else(|| self.drives.first())
    }

    fn disk_low(&self, s: &Settings) -> bool {
        self.drive(&s.disk_drive).is_some_and(|d| {
            d.total > 0
                && ((d.free as f64) < s.disk_alert_gb as f64 * 1024.0 * 1024.0 * 1024.0
                    || (d.free as f64 / d.total as f64) < s.disk_alert_pct as f64 / 100.0)
        })
    }

    fn top_name(&self) -> String {
        self.top.first().map_or_else(|| "something".to_string(), |(n, _, _)| n.clone())
    }

    fn summary(&self, drive: &str) -> String {
        let free = self.drive(drive).map_or_else(|| "?".into(), |d| format!("{} {} free", d.mount.trim_end_matches('\\'), fmt_bytes(d.free)));
        format!("CPU {:.0}%  ·  RAM {:.0}%  ·  {free}", self.cpu, self.mem)
    }
}

// ---------------------------------------------------------------------------
// The pet.
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mood {
    Sleepy,
    Calm,
    Busy,
    Stressed,
    Overheated,
}

impl Mood {
    fn name(self) -> &'static str {
        match self {
            Mood::Sleepy => "asleep",
            Mood::Calm => "calm",
            Mood::Busy => "busy",
            Mood::Stressed => "stressed",
            Mood::Overheated => "overheating",
        }
    }

    fn color(self) -> Color32 {
        match self {
            Mood::Sleepy => Color32::from_rgb(122, 146, 226),
            Mood::Calm => Color32::from_rgb(72, 205, 150),
            Mood::Busy => Color32::from_rgb(246, 199, 72),
            Mood::Stressed => Color32::from_rgb(255, 146, 72),
            Mood::Overheated => Color32::from_rgb(236, 82, 78),
        }
    }
}

struct Bubble {
    text: String,
    left: f32,
    news: bool,
}

struct Heart {
    offset: Vec2,
    age: f32,
}

struct Drag {
    cursor_start: (f32, f32),
    win_start: Pos2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Look,
    Fur,
    Behavior,
    Talking,
    Moods,
    Alerts,
    Details,
    App,
    About,
}

const TABS: [(Tab, &str); 9] = [
    (Tab::Look, "Look"),
    (Tab::Fur, "Fur"),
    (Tab::Behavior, "Behavior"),
    (Tab::Talking, "Talking"),
    (Tab::Moods, "Moods"),
    (Tab::Alerts, "Alerts"),
    (Tab::Details, "Details"),
    (Tab::App, "App"),
    (Tab::About, "About"),
];

struct Pet {
    stats: Stats,
    settings: Settings,
    saved: Settings,
    unsaved_for: f32,
    mood: Mood,
    hot_for: f32,
    t: f32,
    color: Color32,
    hue: f32,
    ppp: f32,

    /// Window top-left on screen, in points.
    pos: Pos2,
    walk_target: Option<f32>,
    next_walk_in: f32,
    walking: bool,
    facing: f32,
    drag: Option<Drag>,
    applied_size: f32,
    /// Seconds left to ignore the reported window position after a resize (it lags behind).
    resize_hold: f32,
    applied_on_top: bool,

    jump: f32,
    hearts: Vec<Heart>,
    bubble: Option<Bubble>,
    blink: f32,
    next_blink: f32,
    next_chat: f32,
    next_disk_warning: f32,
    next_ram_alert: f32,
    next_water: f32,
    next_break: f32,
    awake_until: f32,
    rng: u64,

    // Settings window.
    show_settings: bool,
    /// Where Settings opened: in the middle of the screen, never taller than it. Set once per opening.
    settings_place: Option<Rect>,
    tab: Tab,
    preview_mood: Option<Mood>,
    autostart: bool,
    note: Option<String>,
    icon: Arc<egui::IconData>,
    /// Raised when Byte is opened again while already running.
    signal: Option<install::ShowSignal>,
    /// Clicks currently go through the empty part of the window to whatever is behind it.
    passthrough: bool,
    updater: update::Updater,
    /// "Later" was pressed in the update popup; it comes back the next time Settings opens.
    update_later: bool,
    voice: voice::Voice,
    /// Seconds until Byte gets its voice by itself, after installing.
    next_voice_try: f32,
    weather: weather::Weather,
    /// Remarks waiting until Byte has finished what it is saying.
    waiting: talk::Queue,
    /// The bubble of the remark that is about to be spoken. It appears together with the voice.
    next_bubble: Option<Bubble>,
    sfx: sfx::Player,
    /// When the last sound effect started.
    sfx_at: Option<Instant>,

    // Fun numbers for the Details page.
    started: Instant,
    last_frame: Instant,
    pokes: u32,
    rides: u32,
    walked: f32,

    /// Byte's body and foot, modeled and rendered in 3D with Sculta (see sculpt/).
    body_tex: egui::TextureHandle,
    body_aspect: f32,
    foot_tex: egui::TextureHandle,
    foot_aspect: f32,
    /// Pictures for the About page.
    flag_tex: egui::TextureHandle,
    github_tex: egui::TextureHandle,
}

impl Pet {
    fn new(start: Pos2, ctx: &egui::Context, settings: Settings, hello: Hello, signal: Option<install::ShowSignal>) -> Result<Self, sysinfo::Error> {
        let (body_tex, body_aspect) = load_sprite(ctx, "byte-body", include_bytes!("../assets/body.png"));
        let (foot_tex, foot_aspect) = load_sprite(ctx, "byte-foot", include_bytes!("../assets/foot.png"));
        let (flag_tex, _) = load_sprite(ctx, "flag", include_bytes!("../assets/flag-lk.png"));
        let (github_tex, _) = load_sprite(ctx, "github", include_bytes!("../assets/github.png"));
        about::add_fonts(ctx);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9E37_79B9_7F4A_7C15, |d| d.as_nanos() as u64)
            | 1;
        let mut pet = Self {
            stats: Stats::new()?,
            saved: settings.clone(),
            applied_size: settings.size,
            resize_hold: 0.0,
            applied_on_top: settings.on_top,
            next_water: settings.water_every_min * 60.0,
            next_break: settings.break_every_min * 60.0,
            settings,
            unsaved_for: 0.0,
            mood: Mood::Calm,
            hot_for: 0.0,
            t: 0.0,
            color: Mood::Calm.color(),
            hue: 0.0,
            ppp: win::system_ppp(),
            pos: start,
            walk_target: None,
            next_walk_in: 8.0,
            walking: false,
            facing: 1.0,
            drag: None,
            jump: 0.0,
            hearts: Vec::new(),
            bubble: None,
            blink: 0.0,
            next_blink: 2.5,
            next_chat: 240.0,
            next_disk_warning: 12.0,
            next_ram_alert: 30.0,
            awake_until: 0.0,
            rng: seed,
            show_settings: false,
            settings_place: None,
            tab: Tab::Look,
            preview_mood: None,
            autostart: install::autostart_enabled(),
            note: None,
            icon: app_icon(),
            signal,
            passthrough: false,
            updater: update::Updater::new(),
            update_later: false,
            voice: voice::Voice::new(),
            next_voice_try: 10.0,
            weather: weather::Weather::new(),
            waiting: talk::Queue::default(),
            next_bubble: None,
            sfx: sfx::Player::default(),
            sfx_at: None,
            started: Instant::now(),
            last_frame: Instant::now(),
            pokes: 0,
            rides: 0,
            walked: 0.0,
            body_tex,
            body_aspect,
            foot_tex,
            foot_aspect,
            flag_tex,
            github_tex,
        };
        #[cfg(feature = "dev")]
        if let Ok(page) = std::env::var("BYTE_ABOUT") {
            let tab = TABS.iter().find(|t| t.1 == page).map_or(Tab::About, |t| t.0);
            (pet.show_settings, pet.tab) = (true, tab);
        }
        match hello {
            Hello::JustInstalled => {
                pet.settings.voice_auto = true;
                pet.say("Hi, I'm Byte! I've moved in and I'll start with Windows. Right-click me for Settings.", 9.0);
            }
            Hello::Updated => pet.say(format!("All updated! I'm version {} now.", install::VERSION), 9.0),
            Hello::Normal if pet.settings.greet => pet.say("Hi, I'm Byte! Drag me, click me, or right-click me for options.", 7.0),
            Hello::Normal => {}
        }
        pet.color = pet.target_color();
        Ok(pet)
    }

    // ----- little helpers -----

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        let i = (self.rand() * options.len() as f32) as usize;
        options[i.min(options.len() - 1)]
    }

    fn sound(&mut self, sound: Sound) {
        if self.settings.sfx && !voice::should_be_quiet() {
            self.sfx.play(sound, self.settings.sfx_volume);
            self.sfx_at = Some(Instant::now());
        }
    }

    /// Small talk: a bubble, and only out loud if everything should be.
    fn say(&mut self, text: impl Into<String>, secs: f32) {
        self.remark(Remark::new(text.into(), secs, Kind::Chat));
    }

    /// The answer to a click: a bubble, and out loud.
    fn answer(&mut self, text: impl Into<String>, secs: f32) {
        self.remark(Remark::new(text.into(), secs, Kind::Answer));
    }

    /// Something you should know: a bubble, and out loud.
    fn tell(&mut self, text: impl Into<String>, secs: f32) {
        self.remark(Remark::new(text.into(), secs, Kind::News));
    }

    fn remark(&mut self, new: Remark) {
        // Byte finishes its sentence first, and gives you time to read the news.
        if self.voice.is_talking() || (self.news_on_screen() && new.kind != Kind::Answer) {
            self.waiting.push(new);
            return;
        }
        let Remark { text, secs, kind, .. } = new;
        if self.settings.voice && (kind != Kind::Chat || self.settings.voice_all) && self.voice.installed() && !voice::should_be_quiet() {
            self.voice.say(&text, self.settings.voice_cute, self.settings.voice_volume);
        }
        let bubble = Bubble { text, left: secs * self.settings.bubble_time, news: kind == Kind::News };
        if self.voice.is_preparing() {
            self.next_bubble = Some(bubble);
        } else {
            self.show_bubble(bubble);
        }
    }

    fn news_on_screen(&self) -> bool {
        self.bubble.as_ref().is_some_and(|b| b.news)
    }

    fn show_bubble(&mut self, bubble: Bubble) {
        self.bubble = Some(bubble);
        self.next_bubble = None;
        // A pop, unless there is already a sound for what just happened, or a voice.
        if !self.voice.is_talking() && self.sfx_at.is_none_or(|t| t.elapsed() > Duration::from_millis(600)) {
            self.sound(Sound::Pop);
        }
    }

    fn fill(&self, template: &str) -> String {
        let free = self.stats.drive(&self.settings.disk_drive).map_or(0, |d| d.free);
        template
            .replace("{cpu}", &format!("{:.0}", self.stats.cpu))
            .replace("{mem}", &format!("{:.0}", self.stats.mem))
            .replace("{top}", &self.stats.top_name())
            .replace("{free}", &fmt_bytes(free))
            .replace("{drive}", self.settings.disk_drive.trim_end_matches('\\'))
    }

    /// What Byte says when you click it.
    fn reaction(&mut self) -> String {
        if self.mood != Mood::Sleepy && self.stats.mem > self.settings.stuffed_ram && self.rand() < 0.5 {
            return self.fill("RAM is {mem}% full. I'm stuffed!");
        }
        let line = match self.mood {
            Mood::Sleepy => self.pick(&["Huh? Oh! I was napping...", "Five more minutes... zzz", "*yawn* Hi there."]),
            Mood::Calm => self.pick(&[
                "Boop! CPU is only {cpu}%. Easy day!",
                "Everything's running smoothly.",
                "RAM {mem}% used. I'm comfy.",
                "Hi! Want me to keep an eye on things?",
                "Hehe, that tickles!",
                "Byte reporting for duty!",
            ]),
            Mood::Busy => self.pick(&["Working hard! CPU at {cpu}%.", "{top} is keeping me busy.", "Busy busy busy!"]),
            Mood::Stressed => self.pick(&[
                "Phew... CPU {cpu}%! {top} is making me sweat!",
                "So much work! Maybe close something?",
            ]),
            Mood::Overheated => self.pick(&["I'M MELTING! CPU {cpu}%!", "{top} is cooking me alive!"]),
        };
        self.fill(line)
    }

    fn mood_for_stats(&self) -> Mood {
        let s = &self.settings;
        let cpu = self.stats.cpu;
        let away = s.sleep && self.t > self.awake_until && win::idle_secs() > s.sleep_after_min * 60.0;
        if cpu > s.overheat_cpu && self.hot_for >= s.overheat_secs {
            Mood::Overheated
        } else if cpu > s.stressed_cpu {
            Mood::Stressed
        } else if away {
            Mood::Sleepy
        } else if cpu > s.busy_cpu {
            Mood::Busy
        } else {
            Mood::Calm
        }
    }

    fn target_color(&self) -> Color32 {
        match self.settings.color_mode {
            ColorMode::Mood => self.mood.color(),
            ColorMode::Fixed => self.settings.fixed_color,
            ColorMode::Rainbow => egui::ecolor::Hsva::new(self.hue.fract(), 0.6, 0.92, 1.0).into(),
        }
    }

    fn chat_interval(&mut self) -> f32 {
        let base = match self.settings.chattiness {
            0 => return f32::INFINITY,
            1 => 600.0,
            2 => 180.0,
            _ => 60.0,
        };
        base + self.rand() * base * 1.3
    }

    // ----- per-frame logic -----

    fn update(&mut self, dt: f32) {
        if self.stats.tick(self.settings.cpu_smoothing) {
            if self.stats.cpu > self.settings.overheat_cpu {
                self.hot_for += 1.0;
            } else {
                self.hot_for = 0.0;
            }
            self.refresh_mood();
        }
        if let Some(m) = self.preview_mood {
            self.mood = m;
        }

        self.hue += dt * 0.04 * self.settings.rainbow_speed;
        let target = self.target_color();
        self.color = self.color.lerp_to_gamma(target, (dt * 2.5).min(1.0));

        // Blinking.
        self.next_blink -= dt;
        if !self.settings.blinking {
            self.blink = 0.0;
        } else if self.blink > 0.0 {
            self.blink -= dt;
        } else if self.next_blink <= 0.0 {
            self.blink = 0.13;
            self.next_blink = 2.0 + self.rand() * 4.0;
        }

        // Reactions.
        self.jump = (self.jump - dt).max(0.0);
        for h in &mut self.hearts {
            h.age += dt;
        }
        self.hearts.retain(|h| h.age < 1.4);
        self.voice.tick();
        if self.voice.arrived() && self.settings.voice {
            if self.settings.voice_auto {
                self.tell("Hi! This is my voice. If you want me to be quiet, right-click me and untick Speak out loud.", 9.0);
            } else {
                self.tell("Hi! This is my voice. Do you like it?", 6.0);
            }
        }
        if self.settings.voice_auto {
            if self.voice.installed() {
                self.settings.voice_auto = false;
            } else if self.settings.voice {
                self.next_voice_try -= dt;
                if self.next_voice_try <= 0.0 {
                    // Without internet it tries again later.
                    self.next_voice_try = 30.0 * 60.0;
                    self.voice.start_download();
                }
            }
        }
        if !self.settings.voice {
            self.voice.stop();
        }
        if !self.voice.is_preparing() {
            if let Some(bubble) = self.next_bubble.take() {
                self.show_bubble(bubble);
            }
        }
        if !self.voice.is_talking() {
            if let Some(next) = self.waiting.next(self.news_on_screen()) {
                self.remark(next);
            }
        }
        if let Some(b) = &mut self.bubble {
            b.left -= dt;
            // Stay up until it has been said.
            if self.voice.is_talking() {
                b.left = b.left.max(0.8);
            }
            if b.left <= 0.0 {
                self.bubble = None;
            }
        }

        self.alerts(dt);
    }

    fn refresh_mood(&mut self) {
        let new_mood = self.mood_for_stats();
        if new_mood == self.mood || self.preview_mood.is_some() {
            return;
        }
        if self.mood == Mood::Sleepy {
            self.sound(Sound::Wake);
        }
        if self.settings.react_to_moods {
            let line = match (self.mood, new_mood) {
                (Mood::Sleepy, _) => Some("Oh! You're back!"),
                (_, Mood::Stressed) => Some("Phew, {top} is making me sweat!"),
                (_, Mood::Overheated) => Some("Too hot! CPU {cpu}%! {top} is cooking me!"),
                (Mood::Stressed | Mood::Overheated, Mood::Calm) => Some("Ahh, much better."),
                _ => None,
            };
            if let Some(line) = line {
                let text = self.fill(line);
                if new_mood == Mood::Overheated { self.tell(text, 5.0) } else { self.say(text, 5.0) }
            }
        }
        self.mood = new_mood;
        if new_mood == Mood::Sleepy {
            self.sound(Sound::Sleep);
        }
    }

    /// Unprompted remarks, warnings and reminders.
    fn alerts(&mut self, dt: f32) {
        let awake = self.mood != Mood::Sleepy;
        let free_to_talk = awake && self.bubble.is_none() && self.next_bubble.is_none() && self.drag.is_none();

        self.updater.tick(self.settings.update_check);
        if free_to_talk {
            match self.updater.take_news() {
                Some(update::News::Available(v)) => {
                    self.sound(Sound::Chime);
                    self.tell(format!("New update available! Byte {v} is out. Right-click me to update."), 15.0);
                    return;
                }
                Some(update::News::Failed(why)) => {
                    self.tell(format!("I couldn't update. {why}"), 8.0);
                    return;
                }
                None => {}
            }
        }

        self.weather.tick(&self.settings, awake);
        if let Some((text, worked)) = self.weather.take() {
            if worked {
                self.settings.weather_last = weather::now();
            }
            self.sound(Sound::Chime);
            self.tell(text, 9.0);
            return;
        }

        self.next_disk_warning -= dt;
        if self.next_disk_warning <= 0.0 && free_to_talk {
            self.next_disk_warning = self.settings.disk_alert_every_min * 60.0;
            if self.settings.disk_alert && self.stats.disk_low(&self.settings) {
                let text = self.fill("Psst... your {drive} drive has only {free} free.");
                self.sound(Sound::Chime);
                self.tell(text, 7.0);
                return;
            }
        }

        self.next_ram_alert -= dt;
        if self.settings.ram_alert && self.stats.mem > self.settings.ram_alert_pct && self.next_ram_alert <= 0.0 && free_to_talk {
            self.next_ram_alert = 600.0;
            let text = self.fill("RAM is {mem}% full! {top} is using a lot. Maybe close a few apps?");
            self.sound(Sound::Chime);
            self.tell(text, 7.0);
            return;
        }

        // Reminders only count time while you're at the PC.
        if awake {
            if self.settings.water_every_min > 0.0 {
                self.next_water -= dt;
                if self.next_water <= 0.0 && free_to_talk {
                    self.next_water = self.settings.water_every_min * 60.0;
                    let line = self.pick(&["Time for a sip of water!", "Hydration check! Drink some water.", "Water break? Your brain will thank you."]);
                    self.sound(Sound::Chime);
                    self.tell(line, 7.0);
                    return;
                }
            }
            if self.settings.break_every_min > 0.0 {
                self.next_break -= dt;
                if self.next_break <= 0.0 && free_to_talk {
                    self.next_break = self.settings.break_every_min * 60.0;
                    let line = self.pick(&["You've been at it a while. Stretch break?", "Look away from the screen for 20 seconds!", "Stand up, stretch, roll your shoulders!"]);
                    self.sound(Sound::Chime);
                    self.tell(line, 8.0);
                    return;
                }
            }
        }

        self.next_chat -= dt;
        if self.next_chat <= 0.0 {
            self.next_chat = self.chat_interval();
            if matches!(self.mood, Mood::Calm | Mood::Busy) && free_to_talk {
                let line = self.pick(&[
                    "All quiet. CPU {cpu}%.",
                    "*stretches* RAM at {mem}%.",
                    "I like it up here on the taskbar.",
                    "Don't forget to drink some water!",
                    "*hums a little tune*",
                    "{top} is the busiest app right now.",
                    "I'm keeping an eye on things.",
                    "Is it snack time yet?",
                ]);
                let text = self.fill(line);
                self.say(text, 5.0);
            }
        }
    }

    fn poke(&mut self) {
        self.pokes += 1;
        self.sound(Sound::Boop);
        self.jump = JUMP_TIME;
        if self.settings.hearts {
            for i in 0..3 {
                let x = (i as f32 - 1.0) * 18.0 + (self.rand() - 0.5) * 8.0;
                self.hearts.push(Heart { offset: vec2(x, -R * 0.9), age: -(i as f32) * 0.12 });
            }
        }
        let text = self.reaction();
        self.answer(text, 5.0);
        self.next_walk_in = self.next_walk_in.max(3.0);
    }

    fn start_update(&mut self) {
        self.updater.install_now();
        self.answer("Getting my update! I'll be right back.", 20.0);
    }

    fn go_home(&mut self, ctx: &egui::Context) {
        if let Some(p) = home_position(self.ppp, self.settings.size) {
            self.pos = p;
            self.walk_target = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(p));
        }
    }

    /// Apply size / always-on-top changes from Settings to the real window.
    fn apply_window_settings(&mut self, ctx: &egui::Context) {
        let s = self.settings.size;
        if (s - self.applied_size).abs() > 0.001 {
            // Keep the feet where they are: the window grows upwards and from the center.
            let shrink = window_size(self.applied_size) - window_size(s);
            self.pos += vec2(shrink.x * 0.5, shrink.y);
            self.applied_size = s;
            self.resize_hold = 0.5;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(window_size(s)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(self.pos));
        }
        if self.settings.on_top != self.applied_on_top {
            self.applied_on_top = self.settings.on_top;
            let level = if self.settings.on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        }
    }

    /// Save settings a moment after the last change (not on every slider tick).
    fn autosave(&mut self, dt: f32) {
        if self.settings == self.saved {
            self.unsaved_for = 0.0;
            return;
        }
        self.unsaved_for += dt;
        if self.unsaved_for > 0.6 {
            self.settings.fix_up();
            if let Err(e) = self.settings.save() {
                self.note = Some(format!("Could not save settings: {e}"));
            }
            self.saved = self.settings.clone();
            self.unsaved_for = 0.0;
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context, resp: &egui::Response) {
        if resp.hovered() && self.mood == Mood::Sleepy && self.settings.wake_on_hover && self.preview_mood.is_none() {
            self.awake_until = self.t + 20.0;
            self.refresh_mood();
        }
        // The mouse is on Byte, so a click may follow: warm up the voice.
        if resp.hovered() && self.settings.voice && self.voice.installed() {
            self.voice.get_ready();
        }
        // Drag: move the window ourselves so Byte keeps animating while carried.
        if resp.drag_started() {
            if let Some(c) = win::cursor_pos() {
                self.drag = Some(Drag { cursor_start: c, win_start: self.pos });
                self.walk_target = None;
                self.rides += 1;
                self.sound(Sound::Lift);
                if self.settings.ride_comments {
                    let line = self.pick(&["Wheee!", "Whoa!", "Where are we going?", "Up we go!"]);
                    self.say(line, 2.5);
                }
            }
        }
        if let Some(d) = &self.drag {
            let still_down = ctx.input(|i| i.pointer.primary_down());
            if resp.drag_stopped() || !still_down {
                self.drag = None;
                self.next_walk_in = 10.0;
                self.sound(Sound::Land);
                if self.settings.ride_comments {
                    let line = self.pick(&["Thanks for the ride!", "Nice spot.", "Phew, solid ground."]);
                    self.say(line, 3.0);
                }
            } else if let Some(c) = win::cursor_pos() {
                let delta = vec2(c.0 - d.cursor_start.0, c.1 - d.cursor_start.1) / self.ppp;
                self.pos = d.win_start + delta;
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(self.pos));
            }
        }

        if resp.clicked() {
            self.poke();
        }

        resp.context_menu(|ui| {
            ui.label(RichText::new(format!("Byte is {}", self.mood.name())).strong());
            ui.label(self.stats.summary(&self.settings.disk_drive));
            if let Some((name, cpu, _)) = self.stats.top.first() {
                ui.label(format!("Busiest app: {name} ({cpu:.0}%)"));
            }
            ui.separator();
            if let Some(r) = self.updater.available() {
                let text = RichText::new(format!("Update to {}", r.version)).strong().color(Mood::Calm.color());
                if ui.button(text).clicked() {
                    self.start_update();
                    ui.close();
                }
            }
            if ui.button("Settings...").clicked() {
                self.show_settings = true;
                if self.tab == Tab::Details {
                    self.tab = Tab::Look;
                }
                ui.close();
            }
            if ui.button("Details...").clicked() {
                self.show_settings = true;
                self.tab = Tab::Details;
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut self.settings.walk, "Walk around");
            ui.checkbox(&mut self.settings.on_top, "Stay on top");
            if self.voice.installed() || self.settings.voice_auto {
                ui.checkbox(&mut self.settings.voice, "Speak out loud");
            }
            ui.checkbox(&mut self.settings.sfx, "Sound effects");
            if ui.checkbox(&mut self.autostart, "Start with Windows").changed() {
                install::set_autostart(self.autostart);
                self.autostart = install::autostart_enabled();
            }
            ui.horizontal(|ui| {
                ui.label("Size");
                for (label, size) in [("S", 0.75), ("M", 1.0), ("L", 1.35), ("XL", 1.8)] {
                    if ui.selectable_label((self.settings.size - size).abs() < 0.01, label).clicked() {
                        self.settings.size = size;
                    }
                }
            });
            if ui.button("Say something").clicked() {
                self.poke();
                ui.close();
            }
            if ui.button("Go back to the corner").clicked() {
                self.go_home(ctx);
                ui.close();
            }
            ui.separator();
            if ui.button("Quit Byte").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    /// Wander left and right along the taskbar now and then.
    fn walk(&mut self, ctx: &egui::Context, dt: f32) {
        let can_walk = self.settings.walk
            && self.drag.is_none()
            && self.jump <= 0.0
            && matches!(self.mood, Mood::Calm | Mood::Busy);
        if !can_walk {
            self.walking = false;
            self.walk_target = None;
            return;
        }
        match self.walk_target {
            Some(target) => {
                let base = if self.mood == Mood::Busy { 60.0 } else { 38.0 };
                let speed = base * self.settings.walk_speed * self.settings.size.sqrt();
                let dx = target - self.pos.x;
                if dx.abs() < 1.0 {
                    self.walk_target = None;
                    self.walking = false;
                    self.next_walk_in = self.settings.walk_pause * (0.5 + self.rand());
                } else {
                    self.facing = dx.signum();
                    let step = dx.signum() * (speed * dt).min(dx.abs());
                    self.pos.x += step;
                    self.walked += step.abs();
                    self.walking = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(self.pos));
                }
            }
            None => {
                self.walking = false;
                self.next_walk_in -= dt;
                if self.next_walk_in <= 0.0 {
                    self.next_walk_in = 4.0;
                    if let Some((l, _t, r, _b)) = win::work_area() {
                        let (min_x, max_x) = (l / self.ppp, r / self.ppp - window_size(self.settings.size).x);
                        let range = self.settings.walk_range;
                        let target = (self.pos.x + (self.rand() - 0.5) * range).clamp(min_x, max_x.max(min_x));
                        if (target - self.pos.x).abs() > 30.0_f32.min(range * 0.2) {
                            self.walk_target = Some(target);
                        }
                    }
                }
            }
        }
    }

    /// Bounce height, body scale (squash & stretch) and sideways shake for this frame.
    fn motion(&self) -> (f32, Vec2, f32) {
        let t = self.t;
        let s = &self.settings;
        if self.drag.is_some() {
            return (8.0, vec2(0.9, 1.12), (t * 7.0).sin() * 4.0);
        }
        if self.jump > 0.0 {
            let p = 1.0 - self.jump / JUMP_TIME;
            let h = (p * PI).sin() * 38.0 * s.jump_height;
            return (h, vec2(0.94, 1.07), 0.0);
        }
        let (bounce, max, shake) = match self.mood {
            Mood::Sleepy => {
                let b = (t * 1.6).sin() * 0.035;
                return (0.0, vec2(1.0 + b, 1.0 - b), 0.0);
            }
            Mood::Calm if self.walking => ((t * 8.0).sin().abs() * 4.0, 4.0, 0.0),
            Mood::Calm => ((t * 2.4).sin().abs() * 5.0, 5.0, 0.0),
            Mood::Busy => ((t * 4.4).sin().abs() * 8.0, 8.0, 0.0),
            Mood::Stressed => ((t * 6.5).sin().abs() * 4.0, 4.0, (t * 45.0).sin() * 1.5),
            Mood::Overheated => (0.0, 1.0, (t * 60.0).sin() * 3.0),
        };
        let k = (1.0 - (bounce / max).min(1.0)) * 0.07 * s.bounce.min(1.5);
        let stuffed = if self.stats.mem > s.stuffed_ram { 0.06 } else { 0.0 };
        (bounce * s.bounce, vec2(1.0 + k + stuffed, 1.0 - k), shake)
    }

    // ----- drawing -----

    fn draw(&self, painter: &egui::Painter, rect: Rect, look_at: Option<Pos2>, hovered: bool) {
        let s = &self.settings;
        let ground = rect.bottom() - GROUND_PAD;
        let (bounce, scale, shake) = self.motion();
        let (rx, ry) = (R * scale.x, R * scale.y);
        let feet_h = 6.0;
        let c = pos2(rect.center().x + shake, ground - feet_h - ry - bounce);
        let dark = darken(self.color, 0.72);
        let carried = self.drag.is_some();

        // Shadow shrinks as Byte jumps higher.
        if s.shadow {
            let lift = (bounce / 40.0).min(1.0);
            painter.add(Shape::ellipse_filled(
                pos2(c.x - shake, ground),
                vec2(R * 0.95 * (1.0 - lift * 0.45), 6.0),
                Color32::from_black_alpha((70.0 * (1.0 - lift * 0.5)) as u8),
            ));
        }

        let tint = sprite_tint(self.color);

        // Feet (Sculta-rendered 3D sprite): swing when carried, step when walking.
        for side in [-1.0f32, 1.0] {
            let step = if self.walking { ((self.t * 8.0) + if side < 0.0 { 0.0 } else { PI }).sin().max(0.0) * 5.0 } else { 0.0 };
            let (fx, fy) = if carried {
                (c.x + side * R * 0.4 + (self.t * 7.0 + side).sin() * 4.0, c.y + ry + 6.0)
            } else {
                (c.x + side * R * 0.45, c.y + ry + 2.0 - step)
            };
            let w = R * 0.62;
            let foot = Rect::from_center_size(pos2(fx, fy), vec2(w, w * self.foot_aspect));
            painter.image(self.foot_tex.id(), foot, UV_FULL, darken(tint, 0.85));
        }

        if s.antenna {
            self.draw_antenna(painter, c, ry, dark);
        }

        // Fur strands behind the body edge, so the silhouette looks fluffy.
        self.draw_fur(painter, c, rx, ry, tint, false);

        // Body: Byte's 3D model sculpted and rendered in Sculta, tinted with the mood color.
        let w = rx * 2.06;
        let body = Rect::from_center_size(c, vec2(w, w * self.body_aspect * scale.y / scale.x));
        painter.image(self.body_tex.id(), body, UV_FULL, tint);

        // Fuzz on top of the body (sides and head), then a soft belly glow and shine.
        self.draw_fur(painter, c, rx, ry, tint, true);
        if s.shine {
            soft_ellipse(painter, c + vec2(0.0, ry * 0.36), vec2(rx * 0.55, ry * 0.4), Color32::WHITE, 0.16);
            soft_ellipse(painter, c + vec2(-rx * 0.36, -ry * 0.48), vec2(rx * 0.24, ry * 0.15), Color32::WHITE, 0.38);
        }

        // Cheeks (puffier when RAM is stuffed or when you hover).
        if s.cheeks {
            let cheek = if self.stats.mem > s.stuffed_ram { 1.35 } else if hovered { 1.15 } else { 1.0 };
            for side in [-1.0f32, 1.0] {
                painter.add(Shape::ellipse_filled(
                    c + vec2(side * rx * 0.6, ry * 0.18),
                    vec2(R * 0.13 * cheek, R * 0.08 * cheek),
                    Color32::from_rgba_unmultiplied(255, 120, 150, 110),
                ));
            }
        }

        self.draw_eyes(painter, c, rx, ry, if s.eyes_follow { look_at } else { None });
        self.draw_mouth(painter, c, ry);
        if s.effects {
            self.draw_effects(painter, c, rx, ry);
        }
        self.draw_bubble(painter, rect, c, ry);
    }

    /// Fur strands. `on_top == false`: a ring of strands poking out of the silhouette (drawn
    /// behind the body). `on_top == true`: short fuzz over the sides plus a tuft on the head.
    /// The fur sways with the mood, trails behind when walking and droops when carried.
    fn draw_fur(&self, painter: &egui::Painter, c: Pos2, rx: f32, ry: f32, tint: Color32, on_top: bool) {
        let s = &self.settings;
        let t = self.t;
        let carried = self.drag.is_some();
        let (speed, wobble) = match self.mood {
            Mood::Sleepy => (0.8, 0.06),
            Mood::Calm => (2.0, 0.16),
            Mood::Busy => (3.6, 0.22),
            Mood::Stressed => (9.0, 0.28),
            Mood::Overheated => (15.0, 0.34),
        };
        let (speed, wobble) = (speed * s.fur_speed, wobble * s.fur_sway);
        let root = darken(tint, (1.0 - 0.38 * s.fur_contrast).clamp(0.15, 1.0));
        let tip = lighten(tint, (0.12 * s.fur_contrast).min(0.6));
        let lean = if self.walking { -self.facing * 0.35 * s.fur_sway.min(1.5) } else { 0.0 };
        let flick = if self.jump > 0.0 { (self.jump / JUMP_TIME * PI).sin() * 0.6 } else { 0.0 };

        // Bend a direction by sway, walking lean, gravity (carried) and jump drag.
        let bend = |dir: Vec2, phase: f32, amount: f32| -> Vec2 {
            let mut d = rotate(dir, (t * speed + phase).sin() * wobble * amount + lean * 0.6);
            if carried {
                d = (d * 0.45 + vec2(0.0, 1.0) * 0.55).normalized();
            } else if flick > 0.0 {
                d = (d * (1.0 - flick * 0.5) + vec2(0.0, 1.0) * flick * 0.5).normalized();
            }
            d
        };

        if !on_top {
            let n = (96.0 * s.fur_amount).round() as usize;
            for i in 0..n {
                let a = (i as f32 + hash(i) * 0.6) / n as f32 * 2.0 * PI;
                let normal = vec2(a.cos(), a.sin());
                let base = c + vec2(normal.x * rx * 0.9, normal.y * ry * 0.9);
                let mut len = 5.0 + hash(i + 300) * 6.0;
                if normal.y > 0.75 {
                    len *= 0.5; // shorter where the feet are
                } else if normal.y < -0.55 {
                    len += 2.5; // a bit longer on the head
                }
                len *= s.fur_length;
                let d = bend(normal, i as f32 * 0.9, 1.0);
                let perp = vec2(-d.y, d.x) * (t * speed * 1.3 + i as f32).sin() * wobble * 3.0;
                let mid = base + d * len * 0.55 + perp;
                let end = base + d * len;
                let width = (2.4 - hash(i + 500)) * s.fur_thickness;
                painter.line_segment([base, mid], Stroke::new(width, root));
                painter.line_segment([mid, end], Stroke::new(width * 0.75, tip));
            }
            return;
        }

        // Fuzz over the sides of the body, keeping the face clear.
        if s.body_fuzz {
            let n = (70.0 * s.fur_amount).round() as usize;
            for i in 0..n {
                let u = hash(i + 700) * 2.0 - 1.0;
                let v = hash(i + 900) * 2.0 - 1.0;
                if u * u + v * v > 0.8 || (u.abs() < 0.66 && v > -0.55 && v < 0.62) {
                    continue;
                }
                let p = c + vec2(u * rx, v * ry);
                let d = bend(vec2(u, v).normalized(), i as f32, 0.6);
                let len = (3.0 + hash(i + 1100) * 3.5) * s.fur_length.sqrt();
                let col = if hash(i + 1300) > 0.5 { tip } else { root };
                painter.line_segment([p, p + d * len], Stroke::new(1.4 * s.fur_thickness, col.gamma_multiply(0.8)));
            }
        }

        // A little tuft on top of the head (left of the antenna).
        if s.head_tuft {
            for k in 0..6 {
                let spread = (k as f32 - 2.5) * 0.28;
                let base = c + vec2(-R * 0.16 + spread * 10.0, -ry * 0.9 + spread.abs() * 3.0);
                let dir = bend(rotate(vec2(0.0, -1.0), spread), k as f32 * 1.7, 1.8);
                let len = (11.0 + hash(k + 1500) * 5.0) * s.fur_length.max(0.5);
                let curl = vec2(-dir.y, dir.x) * 3.0 * if k % 2 == 0 { 1.0 } else { -1.0 };
                let pts = vec![base, base + dir * len * 0.4 + curl * 0.4, base + dir * len * 0.75 + curl, base + dir * len + curl * 0.3];
                painter.add(Shape::line(pts.clone(), Stroke::new(2.6 * s.fur_thickness, root)));
                painter.add(Shape::line(pts[1..].to_vec(), Stroke::new(1.6 * s.fur_thickness, tip)));
            }
        }
    }

    fn draw_antenna(&self, painter: &egui::Painter, c: Pos2, ry: f32, dark: Color32) {
        let base = c + vec2(R * 0.12, -ry + 2.0);
        let sway = (self.t * 3.0).sin() * 5.0 - if self.walking { self.facing * 6.0 } else { 0.0 };
        let tip = base + vec2(10.0 + sway, -R * 0.55);
        let ctrl = base + vec2(-2.0, -R * 0.35);
        let pts: Vec<Pos2> = (0..=10)
            .map(|i| {
                let s = i as f32 / 10.0;
                let a = base.lerp(ctrl, s);
                let b = ctrl.lerp(tip, s);
                a.lerp(b, s)
            })
            .collect();
        painter.add(Shape::line(pts, Stroke::new(3.0, dark)));

        // The ball glows brighter the busier the network is.
        let rate = self.stats.net_down + self.stats.net_up;
        let activity = ((rate + 1.0).log10() / 6.5).clamp(0.0, 1.0) as f32;
        let pulse = 0.75 + 0.25 * (self.t * 6.0).sin();
        let idle = Color32::from_rgb(205, 210, 230);
        let live = Color32::from_rgb(120, 255, 195);
        let ball = idle.lerp_to_gamma(live, activity);
        if activity > 0.2 {
            let glow = (activity * pulse * 90.0) as u8;
            painter.circle_filled(tip, 12.0, Color32::from_rgba_unmultiplied(120, 255, 195, glow));
        }
        painter.circle_filled(tip, 6.0, ball);
        painter.circle_stroke(tip, 6.0, Stroke::new(1.5, dark));
    }

    fn draw_eyes(&self, painter: &egui::Painter, c: Pos2, rx: f32, ry: f32, look_at: Option<Pos2>) {
        let ink = Color32::from_rgb(34, 30, 48);
        let line = Stroke::new(3.0, ink);
        let carried = self.drag.is_some();
        let walk_shift = if self.walking { self.facing * R * 0.08 } else { 0.0 };

        for side in [-1.0f32, 1.0] {
            let e = c + vec2(side * rx * 0.36 + walk_shift, -ry * 0.12);
            match self.mood {
                Mood::Sleepy if !carried => {
                    // Closed, content eyes: a soft "u" curve.
                    painter.add(Shape::line(arc(e + vec2(0.0, -3.0), R * 0.15, 0.15 * PI, 0.85 * PI, 8), line));
                    continue;
                }
                Mood::Overheated if !carried => {
                    // Squeezed "> <" eyes.
                    let d = side * -1.0;
                    let w = R * 0.14;
                    painter.add(Shape::line(
                        vec![e + vec2(-w * d, -w), e + vec2(w * d, 0.0), e + vec2(-w * d, w)],
                        line,
                    ));
                    continue;
                }
                _ => {}
            }
            if self.blink > 0.0 && !carried {
                painter.line_segment([e + vec2(-R * 0.16, 0.0), e + vec2(R * 0.16, 0.0)], line);
                continue;
            }
            let wide = if carried || self.mood == Mood::Stressed { 1.15 } else { 1.0 };
            let white = vec2(R * 0.19 * wide, R * 0.23 * wide);
            painter.add(Shape::ellipse_filled(e, white, Color32::WHITE));
            painter.add(Shape::ellipse_stroke(e, white, Stroke::new(1.5, ink)));

            // Pupils follow the mouse cursor anywhere on screen.
            let dir = look_at.map_or(Vec2::ZERO, |p| {
                let v = p - e;
                let len = v.length();
                if len < 1.0 { Vec2::ZERO } else { v / len * (len / 60.0).min(1.0) }
            });
            let pupil_r = if carried || self.mood == Mood::Stressed { R * 0.07 } else { R * 0.1 };
            let p = e + vec2(dir.x * R * 0.08, dir.y * R * 0.1);
            painter.circle_filled(p, pupil_r, ink);
            painter.circle_filled(p + vec2(-pupil_r * 0.35, -pupil_r * 0.4), pupil_r * 0.35, Color32::WHITE);

            // Eyebrows: inner ends down = focused (busy), inner ends up = worried (stressed).
            let brow_y = e.y - white.y - 5.0;
            let inner = pos2(e.x - side * R * 0.14, brow_y);
            let outer = pos2(e.x + side * R * 0.14, brow_y);
            let tilt = match self.mood {
                Mood::Busy => Some(4.0),
                Mood::Stressed => Some(-5.0),
                _ => None,
            };
            if let Some(tilt) = tilt {
                painter.line_segment(
                    [inner + vec2(0.0, tilt * 0.5), outer - vec2(0.0, tilt * 0.5)],
                    Stroke::new(2.5, ink),
                );
            }
        }
    }

    fn draw_mouth(&self, painter: &egui::Painter, c: Pos2, ry: f32) {
        let ink = Color32::from_rgb(34, 30, 48);
        let m = c + vec2(0.0, ry * 0.33);
        let w = R * 0.2;
        let happy = self.jump > 0.0 || !self.hearts.is_empty();
        let carried = self.drag.is_some();

        if carried || self.mood == Mood::Overheated {
            // Little "o" of surprise, or a big open "O" when overheating.
            let size = if carried { vec2(5.0, 6.0) } else { vec2(7.0, 9.0 + (self.t * 10.0).sin()) };
            painter.add(Shape::ellipse_filled(m, size, Color32::from_rgb(90, 30, 45)));
            return;
        }
        if happy {
            // Big open smile.
            let mut pts = arc(m + vec2(0.0, -3.0), w * 1.1, 0.0, PI, 12);
            pts.push(m + vec2(-w * 1.1, -3.0));
            painter.add(Shape::convex_polygon(pts, Color32::from_rgb(110, 35, 55), Stroke::new(2.0, ink)));
            return;
        }
        let stroke = Stroke::new(2.8, ink);
        match self.mood {
            Mood::Sleepy => {
                painter.circle_stroke(m + vec2(0.0, 2.0), 3.0 + (self.t * 1.6).sin(), Stroke::new(2.0, ink));
            }
            Mood::Calm => {
                painter.add(Shape::line(arc(m + vec2(0.0, -5.0), w, 0.15 * PI, 0.85 * PI, 10), stroke));
            }
            Mood::Busy => {
                painter.add(Shape::line(arc(m + vec2(0.0, -10.0), w * 1.6, 0.38 * PI, 0.62 * PI, 6), stroke));
            }
            Mood::Stressed => {
                let pts = (0..=12)
                    .map(|i| {
                        let s = i as f32 / 12.0;
                        pos2(m.x - w + s * w * 2.0, m.y + (s * PI * 3.0).sin() * 2.5)
                    })
                    .collect();
                painter.add(Shape::line(pts, stroke));
            }
            Mood::Overheated => {}
        }
    }

    fn draw_effects(&self, painter: &egui::Painter, c: Pos2, rx: f32, ry: f32) {
        let t = self.t;

        // Sweat drops.
        if matches!(self.mood, Mood::Stressed | Mood::Overheated) {
            for i in 0..2 {
                let phase = (t * 0.9 + i as f32 * 0.5) % 1.0;
                let side = if i == 0 { 1.0 } else { -1.0 };
                let p = c + vec2(side * rx * 0.86, -ry * 0.45 + phase * ry * 0.9);
                let a = ((1.0 - phase) * 230.0) as u8;
                let blue = Color32::from_rgba_unmultiplied(120, 190, 255, a);
                painter.circle_filled(p, 4.0, blue);
                painter.add(Shape::convex_polygon(
                    vec![p + vec2(-3.6, -1.0), p + vec2(0.0, -9.0), p + vec2(3.6, -1.0)],
                    blue,
                    Stroke::NONE,
                ));
            }
        }

        // Steam puffs.
        if self.mood == Mood::Overheated {
            for i in 0..3 {
                let phase = (t * 0.6 + i as f32 / 3.0) % 1.0;
                let p = pos2(c.x + (i as f32 - 1.0) * R * 0.5 + (phase * 6.0).sin() * 4.0, c.y - ry - phase * 45.0);
                let a = ((1.0 - phase) * 130.0) as u8;
                painter.circle_filled(p, 5.0 + phase * 9.0, Color32::from_rgba_unmultiplied(225, 225, 235, a));
            }
        }

        // Zzz.
        if self.mood == Mood::Sleepy && self.drag.is_none() {
            for i in 0..3 {
                let phase = (t * 0.32 + i as f32 / 3.0) % 1.0;
                let p = c + vec2(rx * 0.55 + phase * 34.0, -ry * 0.85 - phase * 50.0);
                let a = ((1.0 - phase) * 235.0) as u8;
                let letter = if i % 2 == 0 { "Z" } else { "z" };
                painter.text(
                    p,
                    Align2::CENTER_CENTER,
                    letter,
                    FontId::proportional(13.0 + phase * 10.0),
                    Color32::from_rgba_unmultiplied(235, 240, 255, a),
                );
            }
        }

        // Hearts after a poke.
        for h in &self.hearts {
            if h.age < 0.0 {
                continue;
            }
            let p = c + h.offset + vec2((h.age * 5.0).sin() * 6.0, -h.age * 55.0);
            let a = ((1.0 - h.age / 1.4).clamp(0.0, 1.0) * 255.0) as u8;
            heart(painter, p, 7.0, Color32::from_rgba_unmultiplied(255, 95, 130, a));
        }
    }

    fn draw_bubble(&self, painter: &egui::Painter, rect: Rect, c: Pos2, ry: f32) {
        let Some(b) = &self.bubble else { return };
        let fade = (b.left / 0.3).clamp(0.0, 1.0);
        let a = (fade * 245.0) as u8;
        let ink = Color32::from_rgba_unmultiplied(30, 30, 40, (fade * 255.0) as u8);
        let galley = painter.layout(b.text.clone(), FontId::proportional(self.settings.text_size), ink, WIN_W - 50.0);
        let pad = vec2(10.0, 7.0);
        let size = galley.size() + pad * 2.0;
        let bottom = (c.y - ry - 34.0).max(size.y + 4.0);
        let left = (c.x - size.x / 2.0).clamp(rect.left() + 4.0, rect.right() - size.x - 4.0);
        let bubble = Rect::from_min_size(pos2(left, bottom - size.y), size);

        let fill = Color32::from_rgba_unmultiplied(255, 255, 255, a);
        let edge = Stroke::new(1.5, Color32::from_rgba_unmultiplied(60, 60, 80, (fade * 120.0) as u8));
        let tail_x = c.x.clamp(bubble.left() + 14.0, bubble.right() - 14.0);
        painter.add(Shape::convex_polygon(
            vec![pos2(tail_x - 8.0, bubble.bottom() - 1.0), pos2(tail_x + 8.0, bubble.bottom() - 1.0), pos2(tail_x + 2.0, bubble.bottom() + 11.0)],
            fill,
            Stroke::NONE,
        ));
        painter.rect_filled(bubble, 10.0, fill);
        painter.rect_stroke(bubble, 10.0, edge, egui::StrokeKind::Inside);
        painter.galley(bubble.min + pad, galley, ink);
    }

    // ----- settings window -----

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            self.settings_place = None;
            self.update_later = false;
            return;
        }
        if self.settings_place.is_none() && self.settings.update_check {
            self.updater.check_if_old();
        }
        let ppp = self.ppp;
        let place = *self.settings_place.get_or_insert_with(|| {
            // Without this, Windows may open it partly below the edge of the screen.
            const TITLE_BAR: f32 = 38.0;
            let (l, t, r, b) = win::work_area().unwrap_or((0.0, 0.0, 1366.0, 728.0));
            let desk = Rect::from_min_max(pos2(l, t), pos2(r, b)) / ppp;
            let size = vec2(780.0, 690.0).min(desk.size() - vec2(20.0, TITLE_BAR + 12.0));
            Rect::from_min_size(desk.center() - (size + vec2(0.0, TITLE_BAR)) * 0.5, size)
        });
        let builder = egui::ViewportBuilder::default()
            .with_title("Byte settings")
            .with_position(place.min)
            .with_inner_size(place.size())
            .with_min_inner_size([420.0, 380.0])
            .with_icon(self.icon.clone());
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("byte-settings"), builder, |ui, _class| {
            if ui.input(|i| i.viewport().close_requested()) {
                self.show_settings = false;
            }
            about::apply_look(ui);
            egui::CentralPanel::default().frame(about::window_frame()).show(ui, |ui| self.settings_ui(ui));
            self.update_popup(ui);
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            for (tab, label) in TABS {
                if about::tab(ui, label, self.tab == tab) {
                    self.tab = tab;
                }
            }
        });
        ui.add_space(4.0);

        egui::Panel::bottom("settings-footer").show(ui, |ui| {
            ui.add_space(4.0);
            if self.tab == Tab::About {
                self.about_footer(ui);
                return;
            }
            ui.horizontal(|ui| {
                if self.tab != Tab::Details && self.tab != Tab::App && controls::small_button(ui, "Reset this page").clicked() {
                    reset_page(&mut self.settings, self.tab);
                }
                if controls::small_button(ui, "Reset everything").on_hover_text("Puts every setting back to how Byte came.").clicked() {
                    self.settings = Settings::default();
                    self.preview_mood = None;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let saved = self.settings == self.saved;
                    about::status(ui, if saved { "All changes saved" } else { "Saving..." }, saved);
                });
            });
            if let Some(note) = &self.note {
                ui.colored_label(Color32::from_rgb(255, 140, 120), note);
            }
            ui.add_space(2.0);
        });

        // Byte stays in view on top while the page scrolls, unless the window is too low for that.
        let head = self.tab != Tab::About;
        let pinned = head && ui.available_height() > 400.0;
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        if pinned {
            ui.add_space(4.0);
            self.page_head(ui);
        }
        let area = egui::ScrollArea::vertical().id_salt(self.tab as u8).auto_shrink([false, false]);
        #[cfg(feature = "dev")]
        let area = match std::env::var("BYTE_SCROLL").ok().and_then(|v| v.parse().ok()) {
            Some(y) => area.vertical_scroll_offset(y),
            None => area,
        };
        area.show(ui, |ui| {
            about::page_enters(ui, self.tab as u8);
            if head && !pinned {
                self.page_head(ui);
            }
            match self.tab {
                Tab::Look => self.page_look(ui),
                Tab::Fur => self.page_fur(ui),
                Tab::Behavior => self.page_behavior(ui),
                Tab::Talking => self.page_talking(ui),
                Tab::Moods => self.page_moods(ui),
                Tab::Alerts => self.page_alerts(ui),
                Tab::Details => self.page_details(ui),
                Tab::App => self.page_app(ui),
                Tab::About => self.page_about(ui),
            }
            ui.add_space(10.0);
        });
    }
}

/// Puts one page's settings back to their defaults.
fn reset_page(s: &mut Settings, tab: Tab) {
    let d = Settings::default();
    match tab {
        Tab::Look => {
            (s.size, s.opacity, s.color_mode, s.fixed_color, s.rainbow_speed) = (d.size, d.opacity, d.color_mode, d.fixed_color, d.rainbow_speed);
            (s.antenna, s.cheeks, s.shadow, s.shine, s.eyes_follow, s.blinking, s.effects, s.smooth_60fps) =
                (d.antenna, d.cheeks, d.shadow, d.shine, d.eyes_follow, d.blinking, d.effects, d.smooth_60fps);
        }
        Tab::Fur => {
            (s.fur_amount, s.fur_length, s.fur_thickness, s.fur_sway, s.fur_speed, s.fur_contrast) =
                (d.fur_amount, d.fur_length, d.fur_thickness, d.fur_sway, d.fur_speed, d.fur_contrast);
            (s.head_tuft, s.body_fuzz) = (d.head_tuft, d.body_fuzz);
        }
        Tab::Behavior => {
            (s.on_top, s.walk, s.walk_speed, s.walk_range, s.walk_pause) = (d.on_top, d.walk, d.walk_speed, d.walk_range, d.walk_pause);
            (s.bounce, s.jump_height, s.hearts, s.sleep, s.sleep_after_min, s.wake_on_hover) =
                (d.bounce, d.jump_height, d.hearts, d.sleep, d.sleep_after_min, d.wake_on_hover);
        }
        Tab::Talking => {
            (s.chattiness, s.bubble_time, s.text_size, s.greet, s.react_to_moods, s.ride_comments) =
                (d.chattiness, d.bubble_time, d.text_size, d.greet, d.react_to_moods, d.ride_comments);
            (s.voice, s.voice_all, s.voice_cute, s.voice_volume) = (d.voice, d.voice_all, d.voice_cute, d.voice_volume);
            (s.sfx, s.sfx_volume) = (d.sfx, d.sfx_volume);
        }
        Tab::Moods => {
            (s.busy_cpu, s.stressed_cpu, s.overheat_cpu, s.overheat_secs, s.stuffed_ram, s.cpu_smoothing) =
                (d.busy_cpu, d.stressed_cpu, d.overheat_cpu, d.overheat_secs, d.stuffed_ram, d.cpu_smoothing);
        }
        Tab::Alerts => {
            (s.disk_alert, s.disk_alert_gb, s.disk_alert_pct, s.disk_alert_every_min) = (d.disk_alert, d.disk_alert_gb, d.disk_alert_pct, d.disk_alert_every_min);
            (s.ram_alert, s.ram_alert_pct, s.water_every_min, s.break_every_min) = (d.ram_alert, d.ram_alert_pct, d.water_every_min, d.break_every_min);
            (s.weather, s.weather_every_h) = (d.weather, d.weather_every_h);
        }
        Tab::Details | Tab::App | Tab::About => {}
    }
}

impl eframe::App for Pet {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        #[cfg(feature = "dev")]
        if let Some(rgb) = std::env::var("BYTE_BACKDROP").ok().and_then(|h| u32::from_str_radix(&h, 16).ok()) {
            return Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8).to_normalized_gamma_f32();
        }
        [0.0, 0.0, 0.0, 0.0] // fully transparent window: only Byte is visible
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Real time since the last frame. (egui's stable_dt assumes 60 fps when frames are scheduled
        // with request_repaint_after, which made every timer here run at half speed.)
        let dt = self.last_frame.elapsed().as_secs_f32().min(0.25);
        self.last_frame = Instant::now();
        self.t += dt;
        if let Some(ppp) = ctx.input(|i| i.viewport().native_pixels_per_point) {
            self.ppp = ppp;
        }
        // Follow the real window position unless we are the ones moving it.
        if self.resize_hold > 0.0 {
            self.resize_hold -= dt;
        } else if self.drag.is_none() && !self.walking {
            if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
                self.pos = r.min;
            }
        }

        if self.signal.as_ref().is_some_and(|s| s.take()) {
            self.show_settings = true;
            self.say("I'm already here! My settings are open.", 4.0);
        }
        self.update(dt);
        self.apply_window_settings(&ctx);

        // Byte is drawn at 100% size on its own layer; the layer is scaled to the chosen size.
        let size = self.applied_size;
        let win = window_size(size);
        let to_screen = TSTransform::new(vec2((win.x - WIN_W * size) * 0.5, win.y - WIN_H * size), size);
        let layer = egui::LayerId::new(egui::Order::Middle, ui.scope_id().with("byte-layer"));
        ctx.set_transform_layer(layer, to_screen);
        let local = Rect::from_min_size(Pos2::ZERO, vec2(WIN_W, WIN_H));
        // The painter starts out clipped to the window in *unscaled* units, which would cut Byte off
        // at sizes below 100%. Replace that with the whole window in Byte's own units.
        let mut painter = ctx.layer_painter(layer);
        painter.set_clip_rect(to_screen.inverse() * Rect::from_min_size(Pos2::ZERO, win));
        painter.set_opacity(self.settings.opacity);

        let (bounce, scale, _) = self.motion();
        let body_c = pos2(local.center().x, local.bottom() - GROUND_PAD - 6.0 - R * scale.y - bounce);
        let hit = to_screen * Rect::from_center_size(body_c + vec2(0.0, -6.0), vec2(R * 2.4, R * 2.6));
        let resp = ui.interact(hit, ui.scope_id().with("byte"), Sense::click_and_drag());
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        self.handle_input(&ctx, &resp);
        self.walk(&ctx, dt);

        // Only Byte itself catches the mouse; the rest of the window lets clicks through
        // to the desktop and apps behind it.
        let over_byte = win::cursor_pos().is_some_and(|(x, y)| hit.expand(6.0).contains(pos2(x / self.ppp - self.pos.x, y / self.ppp - self.pos.y)));
        let pass = !(over_byte || resp.context_menu_opened() || self.drag.is_some());
        if pass != self.passthrough {
            self.passthrough = pass;
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(pass));
        }

        // Where the mouse is, in Byte's own (unscaled) coordinates; works outside the window too.
        let look_at = win::cursor_pos().map(|(x, y)| to_screen.inverse() * pos2(x / self.ppp - self.pos.x, y / self.ppp - self.pos.y));
        self.draw(&painter, local, look_at, resp.hovered());

        self.settings_window(&ctx);
        self.autosave(dt);

        let fps = if self.show_settings || self.settings.smooth_60fps {
            if self.settings.smooth_60fps { 60.0 } else { 30.0 }
        } else if self.mood == Mood::Sleepy && self.bubble.is_none() {
            12.0
        } else {
            30.0
        };
        ctx.request_repaint_after(Duration::from_secs_f32(1.0 / fps));
    }
}

// ---------------------------------------------------------------------------
// Gallery: `byte-pet.exe --gallery` shows every mood side by side (design preview).
// ---------------------------------------------------------------------------
const MOODS: [Mood; 5] = [Mood::Calm, Mood::Busy, Mood::Stressed, Mood::Overheated, Mood::Sleepy];

fn run_gallery() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Byte: mood gallery")
            .with_inner_size([WIN_W * MOODS.len() as f32, WIN_H + 40.0])
            .with_resizable(false)
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Byte gallery",
        options,
        Box::new(|cc| {
            let mut pet = Pet::new(pos2(0.0, 0.0), &cc.egui_ctx, Settings { voice: false, sfx: false, ..Default::default() }, Hello::Normal, None).map_err(|e| format!("{e}"))?;
            pet.bubble = None;
            Ok(Box::new(Gallery { pet }))
        }),
    )
}

struct Gallery {
    pet: Pet,
}

impl eframe::App for Gallery {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        Color32::from_rgb(38, 40, 52).to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dt = ui.input(|i| i.stable_dt).clamp(0.0, 0.1);
        self.pet.t += dt;
        self.pet.blink = 0.0;
        let full = ui.max_rect();
        let look_at = ui.input(|i| i.pointer.hover_pos());
        for (i, mood) in MOODS.into_iter().enumerate() {
            let cell = Rect::from_min_size(pos2(full.left() + i as f32 * WIN_W, full.top()), vec2(WIN_W, WIN_H));
            self.pet.mood = mood;
            self.pet.color = mood.color();
            // Show the speech bubble on the calm one so its style is visible too.
            self.pet.bubble = (mood == Mood::Calm).then(|| Bubble { text: "Boop! CPU is only 12%. Easy day!".into(), left: 10.0, news: false });
            self.pet.draw(ui.painter(), cell, look_at, false);
            ui.painter().text(
                pos2(cell.center().x, cell.bottom() + 20.0),
                Align2::CENTER_CENTER,
                mood.name(),
                FontId::proportional(18.0),
                Color32::from_rgb(220, 222, 235),
            );
        }
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}

// ---------------------------------------------------------------------------
// Drawing helpers.
// ---------------------------------------------------------------------------

/// Points along a circular arc (angles in radians, 0 = right, PI/2 = down).
fn arc(center: Pos2, radius: f32, from: f32, to: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect()
}

fn heart(painter: &egui::Painter, p: Pos2, s: f32, color: Color32) {
    painter.circle_filled(p + vec2(-s * 0.5, 0.0), s * 0.55, color);
    painter.circle_filled(p + vec2(s * 0.5, 0.0), s * 0.55, color);
    painter.add(Shape::convex_polygon(
        vec![p + vec2(-s * 1.02, s * 0.2), p + vec2(s * 1.02, s * 0.2), p + vec2(0.0, s * 1.3)],
        color,
        Stroke::NONE,
    ));
}

const UV_FULL: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };

/// Loads an embedded PNG as a GPU texture; returns it with its height / width ratio.
fn load_sprite(ctx: &egui::Context, name: &str, png: &[u8]) -> (egui::TextureHandle, f32) {
    let icon = eframe::icon_data::from_png_bytes(png).unwrap_or_default();
    let (w, h) = (icon.width as usize, icon.height as usize);
    let image = if w > 0 && h > 0 && icon.rgba.len() == w * h * 4 {
        egui::ColorImage::from_rgba_unmultiplied([w, h], &icon.rgba)
    } else {
        egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0, 0, 0, 0])
    };
    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    let ratio = if w > 0 { h as f32 / w as f32 } else { 1.0 };
    (ctx.load_texture(name, image, options), ratio)
}

/// Colour used to tint the gray Sculta render. The sprite's lit areas are near white,
/// so multiplying by the mood colour keeps the colour true and the 3D shading intact.
fn sprite_tint(c: Color32) -> Color32 {
    lighten(c, 0.08)
}

/// Fake radial gradient: stacked ellipses fading out towards the edge.
fn soft_ellipse(painter: &egui::Painter, center: Pos2, radius: Vec2, color: Color32, strength: f32) {
    let layers = 6;
    for i in 0..layers {
        let k = 1.0 - i as f32 / layers as f32;
        let a = (strength / layers as f32 * 255.0) as u8;
        painter.add(Shape::ellipse_filled(
            center,
            radius * k,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a),
        ));
    }
}

fn rotate(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Stable pseudo-random number in 0..1 for strand number `i`.
fn hash(i: usize) -> f32 {
    let x = (i as f32 * 12.9898 + 78.233).sin() * 43_758.547;
    x - x.floor()
}

fn lighten(c: Color32, k: f32) -> Color32 {
    let up = |v: u8| (v as f32 + (255.0 - v as f32) * k) as u8;
    Color32::from_rgb(up(c.r()), up(c.g()), up(c.b()))
}

fn darken(c: Color32, k: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 * k) as u8, (c.g() as f32 * k) as u8, (c.b() as f32 * k) as u8)
}

fn fmt_bytes(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

fn fmt_duration(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    if d > 0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m {}s", secs % 60)
    }
}
