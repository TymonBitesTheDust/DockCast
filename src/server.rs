//! DockCast's local web server: the page, the capture API (screenshots, recordings) and the
//! controller API. Ported from DockCast 1.2's Go launcher, plus the `/api/ctl/*` routes.
//!
//! Only 127.0.0.1 is served. Every API call needs the per-launch random token, and requests
//! from other origins (or with a foreign Host header, i.e. DNS rebinding) are refused.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::ctl::{CmdError, Ctl};
use crate::http::{js, Request, Response};
use crate::platform;

pub struct Life {
    pub started: Instant,
    pub last_alive: Option<Instant>,
    pub bye_at: Option<Instant>,
}

struct Rec {
    file: File,
    path: PathBuf,
}

pub struct App {
    pub token: String,
    pub port: u16,
    pub version: &'static str,
    page: Vec<u8>,
    icon: &'static [u8],
    shots_dir: PathBuf,
    videos_dir: PathBuf,
    pub life: Mutex<Life>,
    recs: Mutex<HashMap<String, Rec>>,
    pub ctl: Arc<Ctl>,
}

pub fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    platform::random_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn ok_json() -> Response {
    Response::json("{\"ok\":true}".into())
}

fn ctl_result(r: Result<(), CmdError>) -> Response {
    match r {
        Ok(()) => ok_json(),
        Err(CmdError::Busy) => Response::new(409, "application/json", b"{\"ok\":false,\"error\":\"busy\"}".to_vec()),
        Err(CmdError::Gone) => Response::new(404, "application/json", b"{\"ok\":false,\"error\":\"gone\"}".to_vec()),
    }
}

fn flag(v: Option<&str>) -> Option<bool> {
    v.map(|s| matches!(s, "1" | "true" | "on" | "yes"))
}

impl App {
    pub fn new(token: String, port: u16, version: &'static str, page: &str, icon: &'static [u8], ctl: Arc<Ctl>) -> App {
        let page = page.replacen(
            "<!--HOST_ICON-->",
            "<link rel=\"icon\" type=\"image/png\" sizes=\"256x256\" href=\"/icon.png\">",
            1,
        );
        App {
            token,
            port,
            version,
            page: page.into_bytes(),
            icon,
            shots_dir: platform::pictures_dir().join("DockCast"),
            videos_dir: platform::videos_dir().join("DockCast"),
            life: Mutex::new(Life { started: Instant::now(), last_alive: None, bye_at: None }),
            recs: Mutex::new(HashMap::new()),
            ctl,
        }
    }

    pub fn recording(&self) -> bool {
        self.recs.lock().map(|r| !r.is_empty()).unwrap_or(false)
    }

    /// Close any recording still open (the window closed mid-recording); the file stays playable.
    pub fn close_recordings(&self) {
        if let Ok(mut r) = self.recs.lock() {
            for (_, rec) in r.drain() {
                let _ = rec.file.sync_all();
            }
        }
    }

    pub fn handle(&self, req: &mut Request) -> Response {
        // Refuse anything not addressed to this server (DNS rebinding, other sites).
        let host = req.header("host").unwrap_or("");
        if host != format!("127.0.0.1:{}", self.port) && host != format!("localhost:{}", self.port) {
            return Response::text(403, "forbidden");
        }
        let api = req.path.starts_with("/api/");
        if api && req.path != "/api/ping" {
            if let Some(o) = req.header("origin") {
                if o != format!("http://127.0.0.1:{}", self.port) && o != "null" {
                    return Response::text(403, "forbidden");
                }
            }
        }

        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/") => {
                return Response::new(200, "text/html; charset=utf-8", self.page.clone())
                    .with_header("Referrer-Policy", "no-referrer")
            }
            ("GET", "/icon.png") => return Response::new(200, "image/png", self.icon.to_vec()),
            ("GET", "/api/ping") => {
                return Response::json(format!(
                    "{{\"app\":\"dockcast\",\"version\":{},\"controllers\":true}}",
                    js(self.version)
                ))
            }
            _ if !api => return Response::text(404, "not found"),
            _ => {}
        }

        // Everything below needs the token.
        let token = req.header("x-dockcast-token").or_else(|| req.param("t")).unwrap_or("");
        if !constant_time_eq(token.as_bytes(), self.token.as_bytes()) {
            return Response::text(401, "unauthorized");
        }
        let post = req.method == "POST";

        match req.path.as_str() {
            "/api/alive" if post => {
                if let Ok(mut l) = self.life.lock() {
                    l.last_alive = Some(Instant::now());
                }
                ok_json()
            }
            "/api/bye" => {
                if let Ok(mut l) = self.life.lock() {
                    l.bye_at = Some(Instant::now());
                }
                Response::no_content()
            }
            "/api/save" if post => self.save_screenshot(req),
            "/api/rec/start" if post => self.rec_start(req),
            "/api/rec/chunk" if post => self.rec_chunk(req),
            "/api/rec/stop" if post => self.rec_stop(req),
            "/api/open" if post => {
                let dir = if req.param("what") == Some("videos") { &self.videos_dir } else { &self.shots_dir };
                let _ = fs::create_dir_all(dir);
                platform::open_folder(dir);
                ok_json()
            }

            "/api/ctl/state" => Response::json(self.ctl.state_json()),
            "/api/ctl/connect" if post => ctl_result(self.ctl.connect(req.param("id").unwrap_or(""))),
            "/api/ctl/forget" if post => ctl_result(self.ctl.forget(req.param("id").unwrap_or(""))),
            "/api/ctl/rescan" if post => ctl_result(self.ctl.rescan()),
            "/api/ctl/name" if post => {
                let id = req.param("id").unwrap_or("").to_string();
                let nick = req.param("nick").unwrap_or("").to_string();
                ctl_result(self.ctl.set_name(&id, &nick))
            }
            "/api/ctl/prefs" if post => {
                self.ctl.set_prefs(flag(req.param("auto")), req.param("lang").map(|l| l == "zh"));
                ok_json()
            }
            _ if !post => Response::text(405, "use POST"),
            _ => Response::text(404, "not found"),
        }
    }

    fn save_screenshot(&self, req: &mut Request) -> Response {
        let Some(name) = clean_name(req.param("name").unwrap_or(""), &[".png"]) else {
            return Response::text(400, "bad name");
        };
        let (path, mut f) = match create_unique(&self.shots_dir, &name) {
            Ok(x) => x,
            Err(e) => return Response::text(500, &e.to_string()),
        };
        let r = match req.body(256 << 20) {
            Ok(mut body) => io::copy(&mut body, &mut f).map(|_| ()),
            Err(resp) => return resp,
        };
        drop(f);
        if let Err(e) = r {
            let _ = fs::remove_file(&path);
            return Response::text(500, &e.to_string());
        }
        Response::json(format!(
            "{{\"dir\":{},\"path\":{}}}",
            js(&friendly_dir(&self.shots_dir)),
            js(&path.display().to_string())
        ))
    }

    fn rec_start(&self, req: &mut Request) -> Response {
        let Some(name) = clean_name(req.param("name").unwrap_or(""), &[".mp4", ".webm"]) else {
            return Response::text(400, "bad name");
        };
        let (path, file) = match create_unique(&self.videos_dir, &name) {
            Ok(x) => x,
            Err(e) => return Response::text(500, &e.to_string()),
        };
        let id = random_hex(8);
        if let Ok(mut r) = self.recs.lock() {
            r.insert(id.clone(), Rec { file, path });
        }
        Response::json(format!("{{\"id\":{},\"dir\":{}}}", js(&id), js(&friendly_dir(&self.videos_dir))))
    }

    fn rec_chunk(&self, req: &mut Request) -> Response {
        let id = req.param("id").unwrap_or("").to_string();
        // Take the file out while copying so one slow chunk doesn't block other requests.
        let rec = self.recs.lock().ok().and_then(|mut r| r.remove(&id));
        let Some(mut rec) = rec else { return Response::text(404, "no such recording") };
        let r = match req.body(512 << 20) {
            Ok(mut body) => io::copy(&mut body, &mut rec.file).map(|_| ()),
            Err(resp) => {
                self.put_back(id, rec);
                return resp;
            }
        };
        self.put_back(id, rec);
        match r {
            Ok(()) => ok_json(),
            Err(e) => Response::text(500, &e.to_string()),
        }
    }

    fn put_back(&self, id: String, rec: Rec) {
        if let Ok(mut r) = self.recs.lock() {
            r.insert(id, rec);
        }
    }

    fn rec_stop(&self, req: &mut Request) -> Response {
        let id = req.param("id").unwrap_or("");
        let rec = self.recs.lock().ok().and_then(|mut r| r.remove(id));
        let Some(rec) = rec else { return Response::text(404, "no such recording") };
        let mut file = rec.file;
        if let Err(e) = file.flush().and_then(|_| file.sync_all()) {
            return Response::text(500, &e.to_string());
        }
        Response::json(format!(
            "{{\"dir\":{},\"path\":{}}}",
            js(&friendly_dir(&self.videos_dir)),
            js(&rec.path.display().to_string())
        ))
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Keeps a safe file name that ends in one of `exts`.
pub fn clean_name(name: &str, exts: &[&str]) -> Option<String> {
    let base = name.replace('\\', "/");
    let base = base.rsplit('/').next().unwrap_or("");
    let mut out: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')'))
        .collect();
    out = out.trim().trim_start_matches('.').to_string();
    if out.chars().count() > 120 {
        out = out.chars().skip(out.chars().count() - 120).collect();
    }
    let lower = out.to_ascii_lowercase();
    exts.iter().any(|e| lower.ends_with(e) && out.len() > e.len()).then_some(out)
}

fn create_unique(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    fs::create_dir_all(dir)?;
    let (stem, ext) = match name.rfind('.') {
        Some(i) => (&name[..i], &name[i..]),
        None => (name, ""),
    };
    for i in 1..1000 {
        let n = if i == 1 { name.to_string() } else { format!("{stem} ({i}){ext}") };
        let p = dir.join(&n);
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((p, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other(format!("too many files named {name}")))
}

/// `C:\Users\me\OneDrive\Pictures\DockCast` → `Pictures\DockCast`.
fn friendly_dir(dir: &Path) -> String {
    let leaf = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let parent = dir.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if parent.is_empty() {
        leaf
    } else {
        format!("{parent}{}{leaf}", std::path::MAIN_SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("DockCast 2026-11-28 23-00-00.png", &[".png"]).as_deref(), Some("DockCast 2026-11-28 23-00-00.png"));
        assert_eq!(clean_name("../../evil.png", &[".png"]).as_deref(), Some("evil.png"));
        assert_eq!(clean_name("..\\..\\evil.png", &[".png"]).as_deref(), Some("evil.png"));
        assert_eq!(clean_name("a.exe", &[".png"]), None);
        assert_eq!(clean_name(".png", &[".png"]), None);
        assert_eq!(clean_name("clip.WEBM", &[".mp4", ".webm"]).as_deref(), Some("clip.WEBM"));
    }

    #[test]
    fn constant_time() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }
}
