//! Controllers: the state behind DockCast's Controllers panel.
//!
//! This is the logic of Switch Controller Connector's window (`main.rs` there) without the
//! window: it keeps the list of controllers, battery readings, nicknames, auto-connect and the
//! status line, and drives the unchanged Bluetooth / battery workers through `Cmd` / `Event`.
//! The web page reads it as JSON and sends commands through the local API.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::http::{js, js_opt};
use crate::joycon::{self, Battery, Level, LowAlert};
use crate::names::{self, Names};
use crate::platform;
use crate::types::{looks_like_switch, Cmd, DeviceRow, Event, RadioInfo, Tx};

/// How long a message from a command (e.g. "Done! … is connected.") stays on the status line.
const STICKY: Duration = Duration::from_secs(15);
const LOG_LINES: usize = 300;

/// Things the notification-area icon should show.
pub enum Notice {
    LowBattery { title: String, text: String },
    Tip(String),
}

struct State {
    all: HashMap<String, DeviceRow>,
    busy: Option<String>,
    radio: RadioInfo,
    sticky: Option<(String, Option<bool>, Instant)>,
    scan_error: Option<String>,
    auto: bool,
    auto_tried: HashMap<String, Instant>,
    log: VecDeque<String>,
    log_seq: u64,
    names: Names,
    /// Latest battery reading per connected controller, keyed by `joycon::address_key`.
    battery: HashMap<String, Battery>,
    alerts: HashMap<String, LowAlert>,
    alert_seq: u64,
    last_alert: Option<(String, Option<u8>)>,
    chinese: bool,
}

impl State {
    fn nickname(&self, r: &DeviceRow) -> Option<String> {
        self.names.get(&r.address).map(|n| n.nickname.clone())
    }
    fn short_name(&self, r: &DeviceRow) -> String {
        self.nickname(r).unwrap_or_else(|| r.name.clone())
    }
    fn battery_of(&self, r: &DeviceRow) -> Option<&Battery> {
        if !r.connected || r.address.is_empty() {
            return None;
        }
        self.battery.get(&joycon::address_key(&r.address))
    }
    fn row_for_mac(&self, mac: &str) -> Option<&DeviceRow> {
        self.all.values().find(|r| !r.address.is_empty() && joycon::address_key(&r.address) == mac)
    }
    fn log(&mut self, msg: &str) {
        self.log.push_back(format!("[{}] {}", platform::now_hms(), msg));
        while self.log.len() > LOG_LINES {
            self.log.pop_front();
        }
        self.log_seq += 1;
    }
    fn set_status(&mut self, msg: &str, ok: Option<bool>) {
        self.sticky = Some((msg.to_string(), ok, Instant::now() + STICKY));
    }
}

pub struct Ctl {
    st: Mutex<State>,
    cmd: Mutex<Sender<Cmd>>,
    notify: Box<dyn Fn(Notice) + Send + Sync>,
    version: &'static str,
}

pub enum CmdError {
    Busy,
    Gone,
}

impl Ctl {
    pub fn start(version: &'static str, notify: Box<dyn Fn(Notice) + Send + Sync>) -> Arc<Ctl> {
        let (etx, erx) = mpsc::channel::<Event>();
        let tx = Tx::new(etx, Arc::new(|| {}));
        let cmd = spawn_workers(tx);
        let mut st = State {
            all: HashMap::new(),
            busy: None,
            radio: RadioInfo::Unknown,
            sticky: None,
            scan_error: None,
            auto: false,
            auto_tried: HashMap::new(),
            log: VecDeque::new(),
            log_seq: 0,
            names: Names::load(),
            battery: HashMap::new(),
            alerts: HashMap::new(),
            alert_seq: 0,
            last_alert: None,
            chinese: false,
        };
        st.log("Ready. Looking for Nintendo Switch controllers over Bluetooth…");
        let ctl = Arc::new(Ctl { st: Mutex::new(st), cmd: Mutex::new(cmd), notify, version });
        let c = ctl.clone();
        let _ = thread::Builder::new().name("controllers".into()).spawn(move || {
            for ev in erx {
                c.handle(ev);
            }
        });
        ctl
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn send(&self, c: Cmd) {
        if let Ok(tx) = self.cmd.lock() {
            let _ = tx.send(c);
        }
    }

    pub fn quit(&self) {
        self.send(Cmd::Quit);
    }

    // ------------------------------------------------------------------ events from the workers

    fn handle(&self, ev: Event) {
        let mut dirty = false;
        let mut battery_event = None;
        {
            let mut st = self.lock();
            match ev {
                Event::Clear => {
                    st.all.clear();
                    dirty = true;
                }
                Event::Upsert(mut row) => {
                    if let Some(nick) = st.nickname(&row) {
                        row.is_switch = true;
                        // While in pairing mode the controller reports its real model name.
                        if row.name != nick && looks_like_switch(&row.name) {
                            st.names.note_model(&row.address, &row.name);
                        }
                    }
                    st.all.insert(row.id.clone(), row);
                    dirty = true;
                }
                Event::Remove(id) => {
                    st.all.remove(&id);
                    dirty = true;
                }
                Event::Status(s) => st.set_status(&s, None),
                Event::Log(s) => st.log(&s),
                Event::Busy(b) => {
                    st.busy = b;
                    dirty = true;
                }
                Event::Finished { ok, message } => st.set_status(&message, Some(ok)),
                Event::ScanError(e) => st.scan_error = e,
                Event::Battery { mac, battery } => {
                    battery_event = Some((mac, battery));
                    dirty = true;
                }
                Event::Radio(r) => {
                    st.radio = r;
                    match r {
                        RadioInfo::Off => st.set_status(
                            "Bluetooth is turned off. Turn it on (Settings > Bluetooth & devices), then click Rescan.",
                            Some(false),
                        ),
                        RadioInfo::Missing => {
                            st.log("Windows didn't report a Bluetooth radio.");
                            if st.all.is_empty() {
                                st.set_status(
                                    "No Bluetooth adapter found. Plug one in (or turn Bluetooth on), then click Rescan.",
                                    Some(false),
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some((mac, battery)) = battery_event {
            self.on_battery(mac, battery);
        }
        if dirty {
            self.update_tip();
            self.try_auto_connect();
        }
    }

    fn on_battery(&self, mac: String, battery: Option<Battery>) {
        let alert = {
            let mut st = self.lock();
            let name = st.row_for_mac(&mac).map(|r| st.short_name(r)).unwrap_or_else(|| "A controller".into());
            let Some(b) = battery else {
                st.battery.remove(&mac);
                return;
            };
            let first = st.battery.insert(mac.clone(), b).is_none();
            let alert = st.alerts.entry(mac).or_default().update(&b);
            if first {
                st.log(&format!("{name} battery: {}.", b.short()));
            }
            if !alert {
                return;
            }
            let text = match b.percent {
                Some(p) => format!("{name} is down to about {p}% battery. Charge it soon so it doesn't switch off mid-game."),
                None => format!("{name}'s battery is very low. Charge it soon so it doesn't switch off mid-game."),
            };
            st.log(&format!("Low battery: {name} ({}).", b.short()));
            st.set_status(&text, Some(false));
            st.alert_seq += 1;
            st.last_alert = Some((name.clone(), b.percent));
            let (title, text) = if st.chinese {
                let t = match b.percent {
                    Some(p) => format!("{name} 的電量只剩大約 {p}%。請盡快充電，以免遊戲途中關機。"),
                    None => format!("{name} 的電量非常低。請盡快充電，以免遊戲途中關機。"),
                };
                ("控制器電量偏低".to_string(), t)
            } else {
                ("Controller battery low".to_string(), text)
            };
            (title, text)
        };
        (self.notify)(Notice::LowBattery { title: alert.0, text: alert.1 });
    }

    /// Hovering the notification-area icon shows each connected controller's battery.
    fn update_tip(&self) {
        let tip = {
            let st = self.lock();
            let mut lines: Vec<String> = st
                .all
                .values()
                .filter_map(|r| st.battery_of(r).map(|b| format!("{}: {}", st.short_name(r), b.short())))
                .collect();
            lines.sort();
            lines.insert(0, format!("DockCast {}", self.version));
            lines.join("\n")
        };
        (self.notify)(Notice::Tip(tip));
    }

    /// With auto-connect on, pair any Switch controller that shows up in pairing mode.
    fn try_auto_connect(&self) {
        let job = {
            let mut st = self.lock();
            if !st.auto || st.busy.is_some() {
                return;
            }
            let now = Instant::now();
            let id = st
                .all
                .values()
                .filter(|r| r.is_switch && !r.paired && !r.connected)
                .map(|r| r.id.clone())
                .find(|id| st.auto_tried.get(id).map(|t| now.duration_since(*t) > Duration::from_secs(60)).unwrap_or(true));
            let Some(id) = id else { return };
            st.auto_tried.insert(id.clone(), now);
            st.log("Auto-connect: controller in pairing mode detected.");
            st.set_status("Controller in pairing mode detected – connecting…", None);
            let nickname = st.all.get(&id).and_then(|r| st.nickname(r));
            st.busy = Some(id.clone());
            Cmd::Connect { id, nickname }
        };
        self.send(job);
    }

    // ------------------------------------------------------------------ commands from the page

    pub fn connect(&self, id: &str) -> Result<(), CmdError> {
        let job = {
            let mut st = self.lock();
            if st.busy.is_some() {
                return Err(CmdError::Busy);
            }
            let Some(row) = st.all.get(id) else { return Err(CmdError::Gone) };
            let nickname = st.nickname(row);
            st.set_status("Connecting…", None);
            st.busy = Some(id.to_string());
            Cmd::Connect { id: id.to_string(), nickname }
        };
        self.send(job);
        Ok(())
    }

    pub fn forget(&self, id: &str) -> Result<(), CmdError> {
        {
            let mut st = self.lock();
            if st.busy.is_some() {
                return Err(CmdError::Busy);
            }
            if !st.all.contains_key(id) {
                return Err(CmdError::Gone);
            }
            st.busy = Some(id.to_string());
        }
        self.send(Cmd::Forget(id.to_string()));
        Ok(())
    }

    pub fn rescan(&self) -> Result<(), CmdError> {
        {
            let mut st = self.lock();
            if st.busy.is_some() {
                return Err(CmdError::Busy);
            }
            st.sticky = None;
            st.auto_tried.clear();
        }
        self.send(Cmd::Rescan);
        Ok(())
    }

    /// Save (or, when empty, remove) a controller's nickname.
    pub fn set_name(&self, id: &str, typed: &str) -> Result<(), CmdError> {
        let job = {
            let mut st = self.lock();
            if st.busy.is_some() {
                return Err(CmdError::Busy);
            }
            let Some(row) = st.all.get(id).cloned() else { return Err(CmdError::Gone) };
            if row.address.is_empty() {
                st.set_status("Can't name this device: Windows didn't report its Bluetooth address.", Some(false));
                return Ok(());
            }
            let existing = st.names.get(&row.address).cloned();
            let model = existing
                .as_ref()
                .map(|n| n.model.clone())
                .filter(|m| !m.is_empty())
                .or_else(|| {
                    let own = existing.as_ref().map(|n| n.nickname != row.name).unwrap_or(true);
                    (own && !row.name.trim().is_empty()).then(|| row.name.clone())
                })
                .unwrap_or_default();
            let res = st.names.set(&row.address, typed, &model);
            if let (Ok(Some(_)), Some(r)) = (&res, st.all.get_mut(id)) {
                r.is_switch = true;
            }
            match res {
                Err(e) => {
                    st.set_status(&format!("Couldn't save the nickname: {e}"), Some(false));
                    None
                }
                Ok(Some(nick)) => {
                    st.log(&format!("Nickname for {} set to \"{nick}\".", row.address));
                    if row.paired {
                        st.busy = Some(id.to_string());
                        Some(Cmd::Rename {
                            id: id.to_string(),
                            address: row.address.clone(),
                            windows_name: nick.clone(),
                            message: format!("Saved! This controller is now \"{nick}\" here and in Windows' Bluetooth list."),
                        })
                    } else {
                        st.set_status(&format!("Saved \"{nick}\". It's also applied in Windows once you connect it."), Some(true));
                        None
                    }
                }
                Ok(None) => {
                    st.log(&format!("Nickname for {} removed.", row.address));
                    if row.paired && !model.is_empty() {
                        st.busy = Some(id.to_string());
                        Some(Cmd::Rename {
                            id: id.to_string(),
                            address: row.address.clone(),
                            windows_name: model.clone(),
                            message: format!("Nickname removed – back to \"{model}\"."),
                        })
                    } else {
                        st.set_status("Nickname removed.", Some(true));
                        None
                    }
                }
            }
        };
        if let Some(c) = job {
            self.send(c);
        }
        self.update_tip();
        Ok(())
    }

    pub fn set_prefs(&self, auto: Option<bool>, chinese: Option<bool>) {
        {
            let mut st = self.lock();
            if let Some(c) = chinese {
                st.chinese = c;
            }
            if let Some(a) = auto {
                if a != st.auto {
                    st.log(if a { "Auto-connect is on." } else { "Auto-connect is off." });
                }
                st.auto = a;
            }
        }
        self.try_auto_connect();
    }

    // ------------------------------------------------------------------ snapshot for the page

    pub fn state_json(&self) -> String {
        let st = self.lock();
        let now = Instant::now();
        let radio = match st.radio {
            RadioInfo::Unknown => "unknown",
            RadioInfo::On => "on",
            RadioInfo::Off => "off",
            RadioInfo::Missing => "missing",
        };
        let sticky = match &st.sticky {
            Some((text, ok, until)) if *until > now => format!(
                "{{\"text\":{},\"ok\":{}}}",
                js(text),
                ok.map(|b| b.to_string()).unwrap_or_else(|| "null".into())
            ),
            _ => "null".into(),
        };
        let mut rows: Vec<String> = Vec::new();
        for r in st.all.values() {
            let nick = st.names.get(&r.address);
            let battery = match st.battery_of(r) {
                Some(b) => format!(
                    "{{\"percent\":{},\"charging\":{},\"level\":{},\"low\":{},\"short\":{}}}",
                    b.percent.map(|p| p.to_string()).unwrap_or_else(|| "null".into()),
                    b.charging,
                    js_opt(b.level.map(level_name)),
                    b.is_low(),
                    js(&b.short())
                ),
                None => "null".into(),
            };
            rows.push(format!(
                "{{\"id\":{},\"name\":{},\"address\":{},\"paired\":{},\"connected\":{},\"isSwitch\":{},\"rssi\":{},\"busy\":{},\"nickname\":{},\"model\":{},\"battery\":{}}}",
                js(&r.id),
                js(&r.name),
                js(&r.address),
                r.paired,
                r.connected,
                r.is_switch,
                r.rssi.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
                st.busy.as_deref() == Some(r.id.as_str()),
                js_opt(nick.map(|n| n.nickname.as_str())),
                js_opt(nick.map(|n| n.model.as_str()).filter(|m| !m.is_empty())),
                battery
            ));
        }
        let alert = match &st.last_alert {
            Some((name, p)) => format!(
                "{{\"seq\":{},\"name\":{},\"percent\":{}}}",
                st.alert_seq,
                js(name),
                p.map(|v| v.to_string()).unwrap_or_else(|| "null".into())
            ),
            None => "null".into(),
        };
        let log: Vec<String> = st.log.iter().rev().take(80).rev().map(|l| js(l)).collect();
        format!(
            "{{\"available\":true,\"radio\":\"{radio}\",\"scanError\":{},\"busy\":{},\"sticky\":{sticky},\"auto\":{},\"maxName\":{},\"rows\":[{}],\"alert\":{alert},\"logSeq\":{},\"log\":[{}]}}",
            js_opt(st.scan_error.as_deref()),
            st.busy.is_some(),
            st.auto,
            names::MAX_LEN,
            rows.join(","),
            st.log_seq,
            log.join(",")
        )
    }
}

fn level_name(l: Level) -> &'static str {
    match l {
        Level::Empty => "empty",
        Level::Critical => "critical",
        Level::Low => "low",
        Level::Medium => "medium",
        Level::Full => "full",
    }
}

#[cfg(all(windows, not(feature = "demo")))]
fn spawn_workers(tx: Tx) -> Sender<Cmd> {
    crate::battery::spawn(tx.clone());
    crate::bt::spawn(tx)
}

#[cfg(any(not(windows), feature = "demo"))]
fn spawn_workers(tx: Tx) -> Sender<Cmd> {
    crate::demo::spawn(tx)
}
