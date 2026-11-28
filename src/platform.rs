//! Things that differ between Windows and the Linux/macOS test builds.

use std::path::PathBuf;
use std::process::{Child, Command};

pub use imp::*;

/// Chromium flags for DockCast's own app window. The separate profile keeps the camera
/// permission (the capture card) and doesn't touch the user's normal browser.
fn app_args(url: &str, profile: &std::path::Path) -> Vec<String> {
    vec![
        format!("--app={url}"),
        format!("--user-data-dir={}", profile.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-background-mode".into(),
        "--autoplay-policy=no-user-gesture-required".into(),
        "--window-size=1280,800".into(),
        "--disable-features=Translate".into(),
    ]
}

/// Opens DockCast's window in the first browser that starts.
pub fn launch_browser(url: &str, profile: &std::path::Path) -> Option<Child> {
    for b in browsers() {
        if let Ok(child) = Command::new(&b).args(app_args(url, profile)).spawn() {
            return Some(child);
        }
    }
    None
}

pub fn now_hms() -> String {
    let (h, m, s) = local_hms();
    format!("{h:02}:{m:02}:{s:02}")
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, IsIconic, IsWindowVisible, MessageBoxW, SetForegroundWindow,
        ShowWindow, MB_ICONERROR, MB_ICONINFORMATION, MB_TOPMOST, SW_RESTORE,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn env_path(k: &str) -> Option<PathBuf> {
        std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
    }

    pub fn browsers() -> Vec<PathBuf> {
        let locs = [
            ("ProgramFiles(x86)", r"Microsoft\Edge\Application\msedge.exe"),
            ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
            ("LOCALAPPDATA", r"Microsoft\Edge\Application\msedge.exe"),
            ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            ("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe"),
            ("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
            ("ProgramFiles", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
            ("LOCALAPPDATA", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ];
        let mut out: Vec<PathBuf> = Vec::new();
        for (env, rel) in locs {
            if let Some(base) = env_path(env) {
                let p = base.join(rel);
                if p.is_file() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }

    pub fn open_default(url: &str) {
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    pub fn open_folder(dir: &std::path::Path) {
        let _ = Command::new("explorer.exe").arg(dir).spawn();
    }

    fn message_box(text: &str, flags: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE) {
        let t = HSTRING::from(text);
        let c = HSTRING::from("DockCast");
        unsafe {
            MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), flags | MB_TOPMOST);
        }
    }
    pub fn show_error(text: &str) {
        message_box(text, MB_ICONERROR);
    }
    pub fn show_info(text: &str) {
        message_box(text, MB_ICONINFORMATION);
    }

    fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
        unsafe {
            let p: PWSTR = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
            s.filter(|s| !s.is_empty()).map(PathBuf::from)
        }
    }
    pub fn pictures_dir() -> PathBuf {
        known_folder(&FOLDERID_Pictures)
            .unwrap_or_else(|| env_path("USERPROFILE").unwrap_or_default().join("Pictures"))
    }
    pub fn videos_dir() -> PathBuf {
        known_folder(&FOLDERID_Videos).unwrap_or_else(|| env_path("USERPROFILE").unwrap_or_default().join("Videos"))
    }
    pub fn data_dir() -> PathBuf {
        env_path("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir).join("DockCast")
    }

    pub fn random_bytes(buf: &mut [u8]) {
        unsafe {
            let _ = BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
        }
    }

    pub fn local_hms() -> (u16, u16, u16) {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        (t.wHour, t.wMinute, t.wSecond)
    }

    struct Find {
        title_prefix: Vec<u16>,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let f = &mut *(lp.0 as *mut Find);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut class) as usize;
        if !String::from_utf16_lossy(&class[..n]).starts_with("Chrome_WidgetWin") {
            return BOOL(1);
        }
        let mut title = [0u16; 256];
        let n = GetWindowTextW(hwnd, &mut title) as usize;
        if title[..n].starts_with(&f.title_prefix) {
            f.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }

    /// Brings an open DockCast browser window to the front. Returns false if there isn't one.
    pub fn focus_window(title_prefix: &str) -> bool {
        let mut f = Find { title_prefix: title_prefix.encode_utf16().collect(), found: None };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut f as *mut Find as isize));
            if let Some(h) = f.found {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
                return true;
            }
        }
        false
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::io::Read;

    fn home() -> PathBuf {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
    }

    pub fn browsers() -> Vec<PathBuf> {
        let mut out = Vec::new();
        let path = std::env::var_os("PATH").unwrap_or_default();
        for b in ["microsoft-edge", "google-chrome", "chromium", "chromium-browser"] {
            for dir in std::env::split_paths(&path) {
                let p = dir.join(b);
                if p.is_file() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }
    pub fn open_default(url: &str) {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
    pub fn open_folder(dir: &std::path::Path) {
        let _ = Command::new("xdg-open").arg(dir).spawn();
    }
    pub fn show_error(text: &str) {
        eprintln!("DockCast error: {text}");
    }
    pub fn show_info(text: &str) {
        println!("{text}");
    }
    pub fn pictures_dir() -> PathBuf {
        home().join("Pictures")
    }
    pub fn videos_dir() -> PathBuf {
        home().join("Videos")
    }
    pub fn data_dir() -> PathBuf {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".cache"))
            .join("DockCast")
    }
    pub fn random_bytes(buf: &mut [u8]) {
        let ok = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf)).is_ok();
        assert!(ok, "no randomness available");
    }
    pub fn local_hms() -> (u16, u16, u16) {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        (((s / 3600) % 24) as u16, ((s / 60) % 60) as u16, (s % 60) as u16)
    }
    pub fn focus_window(_title_prefix: &str) -> bool {
        false
    }
}
