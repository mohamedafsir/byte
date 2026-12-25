//! Byte's voice. The talking itself happens in a helper program, Byte-voice.exe (see voice/), that
//! sits next to Byte.exe. It is started when Byte has something to say and closed again after a
//! while, so its memory is only used when needed. Byte gets the helper by itself
//! after installing. Without it Byte simply stays silent, and the Talking page offers to download it.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{
    Arc,
    Mutex,
    atomic::{AtomicU8, Ordering::Relaxed},
};
use std::time::{Duration, Instant};

pub const HELPER: &str = "Byte-voice.exe";
/// How long the helper stays ready after the last remark.
const KEEP_READY: Duration = Duration::from_secs(30);
/// A bubble never waits longer than this for the voice.
const LONGEST: Duration = Duration::from_secs(25);
/// Show the bubble by then, even if the voice still isn't ready.
const SLOWEST_START: Duration = Duration::from_secs(4);
const NO_WINDOW: u32 = 0x0800_0000;

const IDLE: u8 = 0;
const PREPARING: u8 = 1;
const SPEAKING: u8 = 2;

struct Helper {
    input: ChildStdin,
    doing: Arc<AtomicU8>,
}

pub struct Voice {
    exe: Option<PathBuf>,
    helper: Option<Helper>,
    used: Instant,
    download: Arc<Mutex<Download>>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Download {
    No,
    /// Fraction downloaded so far, 0 to 1.
    Getting(f32),
    Done,
    Failed(String),
}

impl Voice {
    pub fn new() -> Self {
        let exe = place().filter(|e| e.exists());
        Self { exe, helper: None, used: Instant::now(), download: Arc::new(Mutex::new(Download::No)) }
    }

    /// The helper is there, so Byte can talk.
    pub fn installed(&self) -> bool {
        self.exe.is_some()
    }

    /// Starts the helper ahead of time, because it needs a moment.
    pub fn get_ready(&mut self) {
        self.used = Instant::now();
        if self.helper.is_none() {
            self.helper = self.exe.as_ref().and_then(start);
        }
    }

    /// Says something, instead of whatever is being said now.
    pub fn say(&mut self, text: &str, cute: bool, volume: f32) {
        if volume <= 0.0 {
            return;
        }
        let line = request(text, cute, volume);
        // The second try is for when the helper was closed by someone else.
        for _ in 0..2 {
            self.get_ready();
            let Some(h) = &mut self.helper else { return };
            h.doing.store(PREPARING, Relaxed);
            if h.input.write_all(line.as_bytes()).is_ok() {
                return;
            }
            self.helper = None;
        }
    }

    /// Getting a remark ready or saying it.
    pub fn is_talking(&self) -> bool {
        self.used.elapsed() < LONGEST && self.helper.as_ref().is_some_and(|h| h.doing.load(Relaxed) != IDLE)
    }

    /// Still silent, but about to speak.
    pub fn is_preparing(&self) -> bool {
        self.used.elapsed() < SLOWEST_START && self.helper.as_ref().is_some_and(|h| h.doing.load(Relaxed) == PREPARING)
    }

    /// Stops talking at once. The helper leaves when its input closes.
    pub fn stop(&mut self) {
        self.helper = None;
    }

    pub fn download(&self) -> Download {
        self.download.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Gets the voice from GitHub in the background.
    pub fn start_download(&mut self) {
        if self.installed() || matches!(self.download(), Download::Getting(_)) {
            return;
        }
        let state = self.download.clone();
        let set = move |to| *state.lock().unwrap_or_else(|e| e.into_inner()) = to;
        set(Download::Getting(0.0));
        std::thread::spawn(move || {
            let result = crate::update::download_voice(|f| set(Download::Getting(f))).and_then(|data| save(&data));
            set(match result {
                Ok(()) => Download::Done,
                Err(e) => Download::Failed(e),
            });
        });
    }

    /// Returns true once, when the voice has just arrived.
    pub fn arrived(&mut self) -> bool {
        if self.installed() || self.download() != Download::Done {
            return false;
        }
        self.exe = place();
        crate::install::update_size();
        true
    }

    /// Call every frame.
    pub fn tick(&mut self) {
        if self.helper.is_some() && self.used.elapsed() > KEEP_READY {
            self.stop();
        }
    }
}

/// Next to Byte.exe.
fn place() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|e| e.with_file_name(HELPER))
}

/// Writes the voice under another name first, so a half-written file is never used.
fn save(data: &[u8]) -> Result<(), String> {
    let exe = place().ok_or("Could not find Byte's folder.")?;
    let part = exe.with_extension("part");
    std::fs::write(&part, data).and_then(|()| std::fs::rename(&part, &exe)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("Could not save the voice: {e}")
    })
}

fn start(exe: &PathBuf) -> Option<Helper> {
    let mut child = Command::new(exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().ok()?;
    let (input, output) = (child.stdin.take()?, child.stdout.take()?);
    let doing = Arc::new(AtomicU8::new(IDLE));
    let seen = doing.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            seen.store(if line == "busy" { SPEAKING } else { IDLE }, Relaxed);
        }
        seen.store(IDLE, Relaxed);
        let _ = child.wait();
    });
    Some(Helper { input, doing })
}

/// One line for the helper: pitch, volume and text.
fn request(text: &str, cute: bool, volume: f32) -> String {
    let text = text.replace(['\r', '\n', '\t'], " ");
    format!("{}\t{:.2}\t{text}\n", if cute { "1.1" } else { "1.0" }, volume.clamp(0.0, 1.0))
}

/// A full-screen app, game or presentation is open: not the time to talk out loud.
pub fn should_be_quiet() -> bool {
    use windows_sys::Win32::UI::Shell::{QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    let mut state = 0;
    let ok = unsafe { SHQueryUserNotificationState(&mut state) } == 0;
    ok && [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_per_remark() {
        assert_eq!(request("Hi\nthere\tyou", true, 0.5), "1.1\t0.50\tHi there you\n");
        assert_eq!(request("Hi", false, 7.0), "1.0\t1.00\tHi\n");
    }

    #[test]
    fn silent_without_the_helper() {
        let mut v = Voice::new();
        v.exe = None;
        v.say("Hello", true, 1.0);
        assert!(!v.installed() && !v.is_talking());
        // A program that isn't there, or that leaves at once, must not hold anything up.
        v.exe = Some("C:\\nothing\\here.exe".into());
        v.say("Hello", true, 1.0);
        assert!(!v.is_talking());
        v.exe = Some("C:\\Windows\\System32\\whoami.exe".into());
        v.say("Hello", true, 1.0);
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!v.is_talking());
        v.stop();
    }
}
