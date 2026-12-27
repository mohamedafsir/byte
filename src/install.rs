//! One-click install: when you open the downloaded .exe, Byte copies itself to
//! %LOCALAPPDATA%\Programs\Byte\Byte.exe, adds a Start menu shortcut, an entry in
//! Settings > Apps (so it can be uninstalled like any app) and, the first time,
//! starts with Windows. No admin rights needed: everything is per-user.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MessageBoxW,
};

pub const EXE_NAME: &str = "Byte.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\BytePet";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Byte";
const NO_WINDOW: u32 = 0x0800_0000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("Byte"))
}

pub fn installed_exe() -> Option<PathBuf> {
    install_dir().map(|d| d.join(EXE_NAME))
}

fn start_menu_shortcut() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs\Byte.lnk"))
}

pub fn desktop_shortcut() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|d| PathBuf::from(d).join("Desktop").join("Byte.lnk"))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
        _ => false,
    }
}

/// True when this process is the installed copy.
pub fn is_installed_copy() -> bool {
    match (std::env::current_exe(), installed_exe()) {
        (Ok(me), Some(inst)) => same_file(&me, &inst),
        _ => false,
    }
}

pub fn is_installed() -> bool {
    installed_exe().is_some_and(|p| p.exists())
}

/// Copies a file, but not the "came from the internet" mark that browsers put on downloads. Windows
/// already asked about the download when it was opened; with the mark on the installed copy it would
/// ask again every time Byte starts with Windows.
fn put_file(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    let mut mark = to.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    let _ = std::fs::remove_file(mark); // usually there is none
    Ok(())
}

/// Copies this .exe into place and registers it. Returns the installed exe's path.
pub fn install() -> Result<PathBuf, String> {
    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = install_dir().ok_or("LOCALAPPDATA is not set")?;
    let dst = dir.join(EXE_NAME);
    let first_time = !key_exists(UNINSTALL_KEY);
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;

    // An older Byte may be running from the install folder: stop it so the file can be replaced.
    stop_other_bytes();
    let mut last_err = String::new();
    let copied = (0..20).any(|_| match put_file(&src, &dst) {
        Ok(()) => true,
        Err(e) => {
            last_err = e.to_string();
            std::thread::sleep(std::time::Duration::from_millis(250));
            false
        }
    });
    if !copied {
        return Err(format!("could not copy Byte to {}: {last_err}", dst.display()));
    }

    // The voice, if it came along. Without it Byte works the same, just silently.
    let voice = dir.join(crate::voice::HELPER);
    let new_voice = src.with_file_name(crate::voice::HELPER);
    if new_voice.exists() {
        // The old one leaves by itself right after Byte does.
        let copied = (0..20).any(|_| {
            let ok = put_file(&new_voice, &voice).is_ok();
            if !ok {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            ok
        });
        if !copied {
            return Err(format!("could not copy the voice to {}", voice.display()));
        }
    }

    // Settings > Apps entry.
    let exe = dst.to_string_lossy().into_owned();
    let key = RegKey::create(UNINSTALL_KEY).ok_or("could not write the uninstall entry")?;
    key.set_str("DisplayName", "Byte (desktop pet)");
    key.set_str("DisplayIcon", &format!("{exe},0"));
    key.set_str("DisplayVersion", VERSION);
    key.set_str("Publisher", crate::AUTHOR_NAME);
    key.set_str("InstallLocation", &dir.to_string_lossy());
    key.set_str("UninstallString", &format!("\"{exe}\" --uninstall"));
    key.set_str("QuietUninstallString", &format!("\"{exe}\" --uninstall --quiet"));
    key.set_dword("EstimatedSize", size_kb(&dir));
    key.set_dword("NoModify", 1);
    key.set_dword("NoRepair", 1);
    drop(key);

    // Start with Windows: on by default the first time; afterwards keep the user's choice.
    if first_time || autostart_enabled() {
        set_autostart(true);
    }
    if let Some(lnk) = start_menu_shortcut() {
        let _ = create_shortcut(&lnk, &dst);
    }
    Ok(dst)
}

fn size_kb(dir: &Path) -> u32 {
    [EXE_NAME, crate::voice::HELPER].iter().filter_map(|f| std::fs::metadata(dir.join(f)).ok()).map(|m| (m.len() / 1024) as u32).sum()
}

/// Corrects the size shown in Settings > Apps after the voice was added.
pub fn update_size() {
    if let (true, Some(dir), Some(key)) = (is_installed_copy(), install_dir(), RegKey::open(UNINSTALL_KEY, KEY_SET_VALUE)) {
        key.set_dword("EstimatedSize", size_kb(&dir));
    }
}

/// Removes Byte completely (asks first unless `quiet`).
pub fn uninstall(quiet: bool) {
    if !quiet
        && message(
            "Uninstall Byte?\n\nThis removes Byte, its Start menu and desktop shortcuts, its settings, and stops it from starting with Windows.",
            "Uninstall Byte",
            MB_YESNO | MB_ICONQUESTION,
        ) != IDYES
    {
        return;
    }
    stop_other_bytes();
    set_autostart(false);
    delete_tree(UNINSTALL_KEY);
    for lnk in [start_menu_shortcut(), desktop_shortcut()].into_iter().flatten() {
        let _ = std::fs::remove_file(lnk);
    }
    if let Some(dir) = crate::settings::Settings::dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
    // The running exe can't delete itself: let cmd remove the folder a moment after we exit.
    if let Some(dir) = install_dir().filter(|d| d.exists()) {
        let _ = Command::new("cmd")
            .raw_arg(format!("/C ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display()))
            .creation_flags(NO_WINDOW)
            .spawn();
    }
    if !quiet {
        message("Byte has been uninstalled. Bye for now!", "Byte", MB_OK | MB_ICONINFORMATION);
    }
}

/// Stops every other running Byte (installed name), but never this process.
fn stop_other_bytes() {
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", EXE_NAME, "/FI"])
        .arg(format!("PID ne {}", std::process::id()))
        .creation_flags(NO_WINDOW)
        .output();
}

pub fn launch(exe: &Path, args: &[&str]) -> bool {
    Command::new(exe).args(args).spawn().is_ok()
}

pub fn autostart_enabled() -> bool {
    RegKey::open(RUN_KEY, KEY_QUERY_VALUE).is_some_and(|k| k.has_value(RUN_VALUE))
}

pub fn set_autostart(on: bool) -> bool {
    let Some(key) = RegKey::create(RUN_KEY) else { return false };
    if on {
        let exe = installed_exe().filter(|p| p.exists()).or_else(|| std::env::current_exe().ok());
        match exe {
            Some(exe) => key.set_str(RUN_VALUE, &format!("\"{}\"", exe.display())),
            None => false,
        }
    } else {
        unsafe { RegDeleteValueW(key.0, wide(RUN_VALUE).as_ptr()) };
        true
    }
}

/// Makes a .lnk via the Windows Script Host (ships with every Windows).
pub fn create_shortcut(lnk: &Path, target: &Path) -> bool {
    let q = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let dir = target.parent().map(q).unwrap_or_default();
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.IconLocation='{},0'; $s.Description='Byte, your desktop pet'; $s.Save()",
        q(lnk), q(target), dir, q(target)
    );
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .creation_flags(NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

/// Holds a named mutex so only one Byte runs at a time. None if another is already running.
pub fn single_instance() -> Option<isize> {
    let name = wide("Local\\BytePetSingleInstance");
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return None;
    }
    Some(handle as isize) // kept alive (and owned) for the life of the process
}

/// "Open Settings" signal between a second launch (e.g. from the Start menu) and the running Byte.
pub struct ShowSignal(HANDLE);

impl ShowSignal {
    pub fn new() -> Option<Self> {
        let name = wide("Local\\BytePetShowSettings");
        let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        (!h.is_null()).then_some(Self(h))
    }

    /// Ask the running Byte to open its Settings window.
    pub fn raise(&self) {
        unsafe { SetEvent(self.0) };
    }

    /// True once per raise().
    pub fn take(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

// The handle is only used through thread-safe kernel calls.
unsafe impl Send for ShowSignal {}

pub fn message(text: &str, title: &str, style: u32) -> i32 {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), style) }
}

pub fn error(text: &str) {
    message(text, "Byte", MB_OK | MB_ICONERROR);
}

// ----- tiny registry wrapper (HKEY_CURRENT_USER only) -----

struct RegKey(HKEY);

impl RegKey {
    fn create(path: &str) -> Option<Self> {
        let mut h: HKEY = std::ptr::null_mut();
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_QUERY_VALUE,
                std::ptr::null(),
                &mut h,
                std::ptr::null_mut(),
            )
        };
        (r == 0).then_some(Self(h))
    }

    fn open(path: &str, access: u32) -> Option<Self> {
        let mut h: HKEY = std::ptr::null_mut();
        let r = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, access, &mut h) };
        (r == 0).then_some(Self(h))
    }

    fn set_str(&self, name: &str, value: &str) -> bool {
        let data = wide(value);
        let r = unsafe {
            RegSetValueExW(self.0, wide(name).as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
        };
        r == 0
    }

    fn set_dword(&self, name: &str, value: u32) -> bool {
        let r = unsafe {
            RegSetValueExW(self.0, wide(name).as_ptr(), 0, REG_DWORD, (&raw const value).cast(), 4)
        };
        r == 0
    }

    fn has_value(&self, name: &str) -> bool {
        let r = unsafe {
            RegQueryValueExW(
                self.0,
                wide(name).as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        r == 0
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn key_exists(path: &str) -> bool {
    RegKey::open(path, KEY_QUERY_VALUE).is_some()
}

fn delete_tree(path: &str) {
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(path).as_ptr()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_copy_has_no_internet_mark() {
        let dir = std::env::temp_dir().join(format!("byte-mark-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("download.exe"), dir.join("installed.exe"));
        let mark = |p: &Path| PathBuf::from(format!("{}:Zone.Identifier", p.display()));
        std::fs::write(&from, b"MZ new").unwrap();
        std::fs::write(mark(&from), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        // Once into an empty folder, and once over an older copy that still has the mark.
        for old in [false, true] {
            if old {
                std::fs::write(&to, b"MZ old").unwrap();
                std::fs::write(mark(&to), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
            }
            put_file(&from, &to).unwrap();
            assert_eq!(std::fs::read(&to).unwrap(), b"MZ new");
            assert!(std::fs::read(mark(&to)).is_err());
        }
        // The download itself keeps its mark.
        assert!(std::fs::read(mark(&from)).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
