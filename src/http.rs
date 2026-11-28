//! A deliberately tiny HTTP/1.1 server for DockCast's local page and API.
//!
//! It only ever listens on 127.0.0.1, serves one request per connection (`Connection: close`)
//! and runs each connection on its own thread. That is plenty for one browser window.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const MAX_HEADER_BYTES: usize = 16 * 1024;

pub struct Request<'a> {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    /// Header names are lower-case.
    pub headers: HashMap<String, String>,
    /// Bytes of body still to read (from `Content-Length`).
    pub body_len: u64,
    reader: &'a mut BufReader<TcpStream>,
}

impl Request<'_> {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }

    /// The body as a reader limited to `Content-Length` (and to `max` bytes).
    pub fn body(&mut self, max: u64) -> Result<impl Read + '_, Response> {
        if self.body_len > max {
            return Err(Response::text(413, "request body too large"));
        }
        let len = self.body_len;
        self.body_len = 0;
        Ok(Read::by_ref(self.reader).take(len))
    }
}

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    pub extra_headers: Vec<(&'static str, &'static str)>,
}

impl Response {
    pub fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Response { status, content_type, body: body.into(), extra_headers: Vec::new() }
    }
    pub fn text(status: u16, body: &str) -> Self {
        Self::new(status, "text/plain; charset=utf-8", body.as_bytes().to_vec())
    }
    pub fn json(body: String) -> Self {
        Self::new(200, "application/json", body.into_bytes())
    }
    pub fn no_content() -> Self {
        Self::new(204, "text/plain", Vec::new())
    }
    pub fn with_header(mut self, name: &'static str, value: &'static str) -> Self {
        self.extra_headers.push((name, value));
        self
    }
}

pub type Handler = Arc<dyn Fn(&mut Request) -> Response + Send + Sync>;

pub fn serve(listener: TcpListener, handler: Handler) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let handler = handler.clone();
        let _ = thread::Builder::new().name("http".into()).spawn(move || {
            let _ = handle(stream, &handler);
        });
    }
}

fn handle(stream: TcpStream, handler: &Handler) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);

    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = reader.by_ref().take(MAX_HEADER_BYTES as u64).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
        head.extend_from_slice(&line);
        if head.len() > MAX_HEADER_BYTES {
            return write_response(&mut writer, Response::text(431, "headers too large"));
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();

    let mut headers = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    if headers.get("transfer-encoding").is_some() {
        return write_response(&mut writer, Response::text(411, "send a Content-Length"));
    }
    let body_len = headers.get("content-length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);

    let (path, qs) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let mut req = Request {
        method,
        path: percent_decode(path),
        query: parse_query(qs),
        headers,
        body_len,
        reader: &mut reader,
    };
    let resp = handler(&mut req);
    // Drain anything the handler didn't read so the browser isn't left with a reset connection.
    if req.body_len > 0 && req.body_len < 64 * 1024 * 1024 {
        let _ = std::io::copy(&mut req.reader.by_ref().take(req.body_len), &mut std::io::sink());
    }
    write_response(&mut writer, resp)
}

fn write_response(w: &mut TcpStream, r: Response) -> std::io::Result<()> {
    let reason = match r.status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        r.status,
        reason,
        r.content_type,
        r.body.len()
    );
    for (k, v) in &r.extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    w.write_all(head.as_bytes())?;
    w.write_all(&r.body)?;
    w.flush()
}

pub fn parse_query(qs: &str) -> HashMap<String, String> {
    qs.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            // Form encoding (URLSearchParams) sends spaces as '+'; a real '+' arrives as %2B.
            (percent_decode(&k.replace('+', " ")), percent_decode(&v.replace('+', " ")))
        })
        .collect()
}

/// `%E4%B8%AD` → "中". Invalid escapes are kept as they are.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// JSON string literal, quotes included.
pub fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '<' => o.push_str("\\u003c"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// `Some(s)` → JSON string, `None` → `null`.
pub fn js_opt(s: Option<&str>) -> String {
    s.map(js).unwrap_or_else(|| "null".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_and_plain() {
        assert_eq!(percent_decode("Red%20Joy-Con"), "Red Joy-Con");
        assert_eq!(percent_decode("%E7%B4%85%E8%89%B2"), "紅色");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        let q = parse_query("id=Bluetooth%23Bluetooth00%3A11&nick=%E4%B8%AD&x");
        assert_eq!(q["id"], "Bluetooth#Bluetooth00:11");
        assert_eq!(q["nick"], "中");
        assert_eq!(q["x"], "");
        let q = parse_query("nick=%E7%B4%85%E8%89%B2+Joy-Con&plus=a%2Bb");
        assert_eq!(q["nick"], "紅色 Joy-Con");
        assert_eq!(q["plus"], "a+b");
    }

    #[test]
    fn json_escapes() {
        assert_eq!(js("a\"b\\c\n<"), r#""a\"b\\c\n\u003c""#);
        assert_eq!(js_opt(None), "null");
    }
}
