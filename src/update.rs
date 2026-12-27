//! Updates: asks GitHub whether a newer Byte has been released, and installs it when the user
//! says so. To publish an update: raise `version` in Cargo.toml, build, and create a GitHub
//! release tagged with that version (like v2.0.0) with the built file attached as Byte.exe, and the
//! voice (see voice/) in two parts, made with voice/tools/split.py.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::install;

/// The GitHub repository whose releases are checked.
pub const REPO: &str = "mohamedafsir/byte";
const ASSET: &str = "Byte.exe";
/// Byte-voice.exe, cut in two so that each upload stays small.
const VOICE_PARTS: [&str; 2] = ["Byte-voice.1.bin", "Byte-voice.2.bin"];
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);
/// Opening Settings looks again, unless the last check was more recent than this.
const STILL_FRESH: Duration = Duration::from_secs(5 * 60);
/// Until the user updates, Byte brings it up again after this long.
const REMIND_EVERY: Duration = Duration::from_secs(4 * 60 * 60);
const MAX_INFO: usize = 4 << 20;
const MAX_EXE: usize = 200 << 20;
const DAMAGED: &str = "The download was damaged, so it was not installed.";

#[derive(Clone, PartialEq, Debug)]
pub struct Release {
    pub version: String,
    pub page: String,
    file: Asset,
}

/// A file attached to a release.
#[derive(Clone, PartialEq, Debug)]
struct Asset {
    url: String,
    size: usize,
    sha256: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    /// Fraction downloaded so far, 0 to 1.
    Downloading(Release, f32),
    /// The new version is taking over; this Byte is about to be closed.
    Installing(Release),
    Failed(String),
}

pub struct Updater {
    state: Arc<Mutex<State>>,
    next_check: Instant,
    last_check: Option<Instant>,
    /// The version Byte last spoke about, and when.
    announced: Option<(String, Instant)>,
    /// The user pressed Update, so tell them if it fails.
    updating: bool,
}

/// Something Byte should say out loud.
pub enum News {
    Available(String),
    Failed(String),
}

impl Updater {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(State::Idle)),
            next_check: Instant::now() + Duration::from_secs(8),
            last_check: None,
            announced: None,
            updating: false,
        }
    }

    pub fn state(&self) -> State {
        lock(&self.state).clone()
    }

    /// The release waiting to be installed, if any.
    pub fn available(&self) -> Option<Release> {
        match self.state() {
            State::Available(r) => Some(r),
            _ => None,
        }
    }

    /// Call every frame: runs the automatic check when it's due.
    pub fn tick(&mut self, automatic: bool) {
        if automatic && Instant::now() >= self.next_check {
            self.check();
        }
    }

    /// For when Settings opens: looks again unless it only just did.
    pub fn check_if_old(&mut self) {
        if self.last_check.is_none_or(|t| t.elapsed() >= STILL_FRESH) {
            self.check();
        }
    }

    /// Looks for a newer release in the background.
    pub fn check(&mut self) {
        self.next_check = Instant::now() + check_every();
        self.last_check = Some(Instant::now());
        {
            let mut state = lock(&self.state);
            if matches!(*state, State::Checking | State::Available(_) | State::Downloading(..) | State::Installing(_)) {
                return;
            }
            *state = State::Checking;
        }
        let state = self.state.clone();
        std::thread::spawn(move || {
            let _ = std::fs::remove_dir_all(download_dir()); // left over from the last update
            let result = match latest_release() {
                Ok(Some(r)) if is_newer(&r.version, install::VERSION) => State::Available(r),
                Ok(_) => State::UpToDate,
                Err(e) => State::Failed(e),
            };
            *lock(&state) = result;
        });
    }

    /// Downloads and installs the available release. Byte closes and comes back as the new version.
    pub fn install_now(&mut self) {
        let release = {
            let mut state = lock(&self.state);
            let State::Available(r) = state.clone() else { return };
            *state = State::Downloading(r.clone(), 0.0);
            r
        };
        self.updating = true;
        let state = self.state.clone();
        std::thread::spawn(move || {
            let progress = |f: f32| *lock(&state) = State::Downloading(release.clone(), f);
            let result = download(&release, progress).and_then(|exe| {
                *lock(&state) = State::Installing(release.clone());
                // The downloaded Byte stops this one, replaces it and starts again.
                if install::launch(&exe, &["--updated"]) { Ok(()) } else { Err("The new version could not start.".to_string()) }
            });
            if let Err(e) = result {
                *lock(&state) = State::Failed(e);
            }
        });
    }

    /// Returns each piece of news once. A waiting update comes up again after a while.
    pub fn take_news(&mut self) -> Option<News> {
        match self.state() {
            State::Available(r) if worth_saying(&self.announced, &r.version, Instant::now()) => {
                self.announced = Some((r.version.clone(), Instant::now()));
                Some(News::Available(r.version))
            }
            State::Failed(e) => {
                self.next_check = self.next_check.min(Instant::now() + RETRY_AFTER);
                std::mem::take(&mut self.updating).then_some(News::Failed(e))
            }
            _ => None,
        }
    }
}

fn worth_saying(announced: &Option<(String, Instant)>, version: &str, now: Instant) -> bool {
    announced.as_ref().is_none_or(|(v, at)| v != version || now.duration_since(*at) >= REMIND_EVERY)
}

fn check_every() -> Duration {
    #[cfg(feature = "dev")]
    if let Some(secs) = std::env::var("BYTE_CHECK_EVERY").ok().and_then(|s| s.parse().ok()) {
        return Duration::from_secs(secs);
    }
    CHECK_EVERY
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

fn download_dir() -> PathBuf {
    std::env::temp_dir().join("Byte-update")
}

/// "v1.2.3" -> (1, 2, 3). None for anything that isn't a plain version number.
fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.trim().trim_start_matches(['v', 'V']).split('.').map(|p| p.parse::<u32>().ok());
    let version = (parts.next()??, parts.next().unwrap_or(Some(0))?, parts.next().unwrap_or(Some(0))?);
    parts.next().is_none().then_some(version)
}

fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

fn api_url() -> String {
    #[cfg(feature = "dev")]
    if let Ok(url) = std::env::var("BYTE_UPDATE_URL") {
        return url;
    }
    format!("https://api.github.com/repos/{REPO}/releases/latest")
}

fn latest_release() -> Result<Option<Release>, String> {
    let (status, body) = http_get(&api_url(), MAX_INFO, |_| {})?;
    match status {
        200 => parse_release(&body).map(Some),
        404 => Ok(None), // nothing released yet
        403 | 429 => Err("GitHub is busy. Try again later.".into()),
        _ => Err(format!("GitHub answered with error {status}.")),
    }
}

fn parse_release(body: &[u8]) -> Result<Release, String> {
    let json: serde_json::Value = serde_json::from_slice(body).map_err(|_| "GitHub sent an unexpected answer.")?;
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let version = text(&json["tag_name"]).trim_start_matches(['v', 'V']).to_string();
    let file = find_asset(&json, ASSET)?.ok_or(format!("The latest release has no {ASSET}."))?;
    Ok(Release { version, page: format!("https://github.com/{REPO}/releases/latest"), file })
}

fn find_asset(release: &serde_json::Value, name: &str) -> Result<Option<Asset>, String> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let list = release["assets"].as_array();
    let Some(asset) = list.and_then(|l| l.iter().find(|a| a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))) else {
        return Ok(None);
    };
    let url = text(&asset["browser_download_url"]);
    let from_repo = url.to_lowercase().starts_with(&format!("https://github.com/{REPO}/releases/download/").to_lowercase());
    if !from_repo && !cfg!(feature = "dev") {
        return Err("The download has an unexpected address.".into());
    }
    let sha256 = text(&asset["digest"]).strip_prefix("sha256:").map(str::to_lowercase).ok_or("The download has no checksum.")?;
    let size = asset["size"].as_u64().unwrap_or(0) as usize;
    Ok(Some(Asset { url, size, sha256 }))
}

/// The voice that belongs to this version of Byte.
pub fn download_voice(progress: impl Fn(f32)) -> Result<Vec<u8>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/tags/v{}", install::VERSION);
    #[cfg(feature = "dev")]
    let url = std::env::var("BYTE_VOICE_URL").unwrap_or(url);
    let (status, body) = http_get(&url, MAX_INFO, |_| {})?;
    let release = match status {
        200 => serde_json::from_slice(&body).map_err(|_| "GitHub sent an unexpected answer.")?,
        404 => serde_json::Value::Null,
        403 | 429 => return Err("GitHub is busy. Try again later.".into()),
        _ => return Err(format!("GitHub answered with error {status}.")),
    };
    let mut parts = Vec::new();
    for name in VOICE_PARTS {
        parts.push(find_asset(&release, name)?.ok_or("The voice for this version isn't on GitHub yet.")?);
    }
    let total = parts.iter().map(|p| p.size).sum::<usize>().max(1) as f32;
    let mut voice = Vec::new();
    for part in &parts {
        let before = voice.len() as f32;
        let data = fetch(part, |f| progress((before + f * part.size as f32) / total))?;
        voice.extend_from_slice(&data);
    }
    program(voice)
}

fn download(release: &Release, progress: impl Fn(f32)) -> Result<PathBuf, String> {
    let data = program(fetch(&release.file, progress)?)?;
    let dir = download_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save the update: {e}"))?;
    let exe = dir.join(ASSET);
    std::fs::write(&exe, &data).map_err(|e| format!("Could not save the update: {e}"))?;
    Ok(exe)
}

fn fetch(file: &Asset, progress: impl Fn(f32)) -> Result<Vec<u8>, String> {
    let total = file.size.max(1) as f32;
    let (status, data) = http_get(&file.url, MAX_EXE, |got| progress((got as f32 / total).min(1.0)))?;
    if status != 200 {
        return Err(format!("The download failed (error {status})."));
    }
    // Never run anything that isn't byte for byte the file GitHub lists.
    if data.len() != file.size || sha256_hex(&data).as_ref() != Some(&file.sha256) {
        return Err(DAMAGED.into());
    }
    Ok(data)
}

/// Only lets a Windows program through.
fn program(data: Vec<u8>) -> Result<Vec<u8>, String> {
    if data.starts_with(b"MZ") { Ok(data) } else { Err(DAMAGED.into()) }
}

fn sha256_hex(data: &[u8]) -> Option<String> {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let len = u32::try_from(data.len()).ok()?;
    let mut out = [0u8; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), len, out.as_mut_ptr(), 32) };
    (status == 0).then(|| out.iter().map(|b| format!("{b:02x}")).collect())
}

/// A WinHTTP handle that closes itself.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Self, String> {
        if h.is_null() { Err(offline()) } else { Ok(Self(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0) };
    }
}

fn offline() -> String {
    "Could not reach GitHub. Check your internet connection.".into()
}

/// Plain GET using Windows' own HTTPS (system proxy and certificates, follows redirects).
pub fn http_get(url: &str, max: usize, progress: impl Fn(usize)) -> Result<(u32, Vec<u8>), String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::*;

    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (secure, rest) = match url.split_once("://") {
        Some(("https", rest)) => (true, rest),
        Some(("http", rest)) if cfg!(feature = "dev") => (false, rest),
        _ => return Err("The update has an unexpected address.".into()),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| offline())?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let (agent, host, path, verb) = (wide("Byte-desktop-pet"), wide(host), wide(&format!("/{path}")), wide("GET"));

    unsafe {
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = Handle::new(WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), flags))?;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(offline());
        }
        let (mut status, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut len,
            null_mut(),
        );
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0u32;
            if WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut got) == 0 {
                return Err("The connection was lost.".into());
            }
            if got == 0 {
                return Ok((status, body));
            }
            body.extend_from_slice(&buf[..got as usize]);
            if body.len() > max {
                return Err("The download is larger than expected.".into());
            }
            progress(body.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waiting_update_is_mentioned_again_after_a_while() {
        let said = Instant::now();
        let before = Some(("2.1.2".to_string(), said));
        assert!(worth_saying(&None, "2.1.2", said));
        assert!(!worth_saying(&before, "2.1.2", said + Duration::from_secs(60)));
        assert!(worth_saying(&before, "2.1.2", said + REMIND_EVERY));
        // A newer one is news right away.
        assert!(worth_saying(&before, "2.1.3", said + Duration::from_secs(60)));
    }
}
