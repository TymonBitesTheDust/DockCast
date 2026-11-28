// DockCast: show any HDMI device (Switch, Switch 2, Samsung Galaxy, consoles, cameras) on this PC
// through a USB capture card, and connect Nintendo Switch controllers to it over Bluetooth.
//
// The exe embeds the DockCast page, serves it on 127.0.0.1 only and opens it in a chromeless
// Edge / Chrome "app" window with its own profile (so the capture card's camera permission is
// remembered). The controller part is Switch Controller Connector's Bluetooth and battery engine.
#![cfg_attr(windows, windows_subsystem = "windows")]
// The Linux/macOS build (for testing) leaves the Windows-only battery helpers unused.
#![cfg_attr(any(not(windows), feature = "demo"), allow(dead_code))]

#[cfg(all(windows, not(feature = "demo")))]
mod battery;
#[cfg(all(windows, not(feature = "demo")))]
mod bt;
mod ctl;
#[cfg(any(not(windows), feature = "demo"))]
mod demo;
mod http;
mod joycon;
mod names;
mod platform;
mod server;
#[cfg(windows)]
mod tray;
mod types;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Child;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use ctl::{Ctl, Notice};
use server::App;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// A fixed port range keeps the page's origin, and so its saved camera permission, stable.
const BASE_PORT: u16 = 47800;
static PAGE: &str = include_str!("../web/index.html");
static ICON: &[u8] = include_bytes!("../web/icon.png");

fn usage() -> String {
    format!(
        "DockCast {VERSION}\n\n\
         Shows any HDMI device on this PC through a USB capture card, and connects\n\
         Nintendo Switch controllers to this PC over Bluetooth.\n\n\
         Options:\n  \
         --reset        Forget saved camera/microphone permissions and window settings\n  \
         --no-browser   Only start the local server and print its address\n  \
         --version      Show the version number\n  \
         --help         Show this message"
    )
}

type Stop = Arc<dyn Fn() + Send + Sync>;

fn main() {
    let (mut reset, mut no_browser) = (false, false);
    for a in std::env::args().skip(1) {
        match a.trim_start_matches(['-', '/']).to_ascii_lowercase().as_str() {
            "reset" => reset = true,
            "no-browser" | "nobrowser" => no_browser = true,
            "version" | "v" => return platform::show_info(&format!("DockCast {VERSION}")),
            "help" | "h" | "?" => return platform::show_info(&usage()),
            _ => {}
        }
    }

    let data_dir = platform::data_dir();
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        return platform::show_error(&format!("Couldn't create {}\n\n{e}", data_dir.display()));
    }
    let profile = data_dir.join("browser");

    // Already running? Bring its window back (or open another one) instead of starting twice.
    if let Some((port, token)) = read_session(&data_dir) {
        if ping_ok(port) {
            if reset {
                return platform::show_info("Close every DockCast window first, then run DockCast with --reset again.");
            }
            if !platform::focus_window("DockCast ") {
                open_window(&app_url(port, &token), &profile);
            }
            return;
        }
    }
    if reset {
        if let Err(e) = std::fs::remove_dir_all(&profile) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return platform::show_error(&format!("Couldn't reset DockCast's settings:\n\n{e}"));
            }
        }
    }

    let Some((listener, port)) = listen() else {
        return platform::show_error("DockCast couldn't start its local server.");
    };
    let token = server::random_hex(16);
    let url = app_url(port, &token);

    // How the app is stopped: through the tray's message loop on Windows, a channel elsewhere.
    let (quit_tx, quit_rx) = mpsc::channel::<()>();

    #[cfg(windows)]
    let tray = tray::Tray::build(&format!("DockCast {VERSION}"));
    #[cfg(windows)]
    let notify: Box<dyn Fn(Notice) + Send + Sync> = match &tray {
        Some((_, h)) => {
            let h = h.clone();
            Box::new(move |n| match n {
                Notice::LowBattery { title, text } => h.send(tray::TrayMsg::LowBattery { title, text }),
                Notice::Tip(t) => h.send(tray::TrayMsg::Tip(t)),
            })
        }
        None => Box::new(|_| {}),
    };
    #[cfg(not(windows))]
    let notify: Box<dyn Fn(Notice) + Send + Sync> = Box::new(|n| {
        if let Notice::LowBattery { title, text } = n {
            println!("[tray] {title}: {text}");
        }
    });

    let stop: Stop = {
        let quit_tx = quit_tx.clone();
        #[cfg(windows)]
        let th = tray.as_ref().map(|(_, h)| h.clone());
        Arc::new(move || {
            #[cfg(windows)]
            if let Some(h) = &th {
                h.send(tray::TrayMsg::Quit);
            }
            let _ = quit_tx.send(());
        })
    };

    let ctl = Ctl::start(VERSION, notify);
    let app = Arc::new(App::new(token.clone(), port, VERSION, PAGE, ICON, ctl.clone()));
    write_session(&data_dir, port, &token);

    {
        let app = app.clone();
        let handler: http::Handler = Arc::new(move |req| app.handle(req));
        let _ = thread::Builder::new().name("server".into()).spawn(move || http::serve(listener, handler));
    }

    let child = if no_browser {
        println!("DockCast {VERSION} is running at {url}");
        println!("It closes when that page is closed.");
        None
    } else {
        let c = platform::launch_browser(&url, &profile);
        if c.is_none() {
            // No Edge or Chrome found: fall back to the default browser.
            platform::open_default(&url);
        }
        c
    };

    {
        let (app, stop) = (app.clone(), stop.clone());
        let _ = thread::Builder::new().name("lifecycle".into()).spawn(move || lifecycle(app, child, stop));
    }

    #[cfg(windows)]
    match tray {
        Some((t, _)) => {
            let (url2, profile2, stop2) = (url.clone(), profile.clone(), stop.clone());
            t.run(
                move || {
                    if !platform::focus_window("DockCast ") {
                        open_window(&url2, &profile2);
                    }
                },
                move || stop2(),
            );
        }
        None => {
            let _ = quit_rx.recv();
        }
    }
    #[cfg(not(windows))]
    let _ = quit_rx.recv();

    app.close_recordings();
    ctl.quit();
    let _ = std::fs::remove_file(data_dir.join("session.json"));
}

fn open_window(url: &str, profile: &Path) {
    if platform::launch_browser(url, profile).is_none() {
        platform::open_default(url);
    }
}

/// Decides when to exit: when DockCast's window has gone away.
fn lifecycle(app: Arc<App>, mut child: Option<Child>, stop: Stop) {
    let mut proc_ended: Option<Instant> = None;
    loop {
        thread::sleep(Duration::from_secs(1));
        if let (Some(c), None) = (child.as_mut(), proc_ended) {
            if let Ok(Some(_)) = c.try_wait() {
                proc_ended = Some(Instant::now());
            }
        }
        let now = Instant::now();
        let (started, last, bye) = match app.life.lock() {
            Ok(l) => (l.started, l.last_alive, l.bye_at),
            Err(_) => continue,
        };
        let own_browser_running = child.is_some() && proc_ended.is_none();
        let quiet_for = |d: Duration| last.map(|l| now.duration_since(l) > d).unwrap_or(true);

        // The page said goodbye and didn't come back (so it wasn't a reload).
        if let Some(b) = bye {
            if last.map(|l| l < b).unwrap_or(true) && now.duration_since(b) > Duration::from_secs(4) {
                return stop();
            }
        }
        // The browser window we opened has closed (and it ran a while, so it wasn't a hand-off).
        if let Some(e) = proc_ended {
            if e.duration_since(started) > Duration::from_secs(5) && quiet_for(Duration::from_secs(6)) {
                return stop();
            }
        }
        // The page vanished without a goodbye. While our own browser is still running, keep
        // going: a minimised window can be throttled, and controllers still need their warnings.
        if last.is_some() && !own_browser_running && !app.recording() && quiet_for(Duration::from_secs(150)) {
            return stop();
        }
        // The window never showed up.
        if last.is_none() && now.duration_since(started) > Duration::from_secs(90) {
            platform::show_error("The DockCast window didn't open.\n\nMake sure Microsoft Edge or Google Chrome is installed, then try again.");
            return stop();
        }
    }
}

fn listen() -> Option<(TcpListener, u16)> {
    for p in BASE_PORT..BASE_PORT + 10 {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) {
            return Some((l, p));
        }
    }
    let l = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let p = l.local_addr().ok()?.port();
    Some((l, p))
}

fn app_url(port: u16, token: &str) -> String {
    format!("http://127.0.0.1:{port}/?t={token}")
}

fn ping_ok(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(800)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    let req = format!("GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if s.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = String::new();
    let _ = s.take(64 * 1024).read_to_string(&mut buf);
    buf.contains("\"app\":\"dockcast\"")
}

fn read_session(dir: &Path) -> Option<(u16, String)> {
    let s = std::fs::read_to_string(dir.join("session.json")).ok()?;
    let port: u16 = s.split("\"port\":").nth(1)?.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
    let token: String = s.split("\"token\":\"").nth(1)?.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (!token.is_empty()).then_some((port, token))
}

fn write_session(dir: &Path, port: u16, token: &str) {
    let _ = std::fs::write(dir.join("session.json"), format!("{{\"port\":{port},\"token\":\"{token}\"}}"));
}
