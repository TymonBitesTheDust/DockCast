//! Messages between DockCast and the Bluetooth / battery workers.
//!
//! Moved out of `bt.rs` (Switch Controller Connector) unchanged, so the controller state and the
//! web API build on every platform; only the workers themselves need Windows.

use std::sync::mpsc::Sender;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub address: String,
    pub paired: bool,
    pub connected: bool,
    #[allow(dead_code)]
    pub present: bool,
    pub rssi: Option<i32>,
    pub is_switch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioInfo {
    Unknown,
    On,
    Off,
    Missing,
}

pub enum Event {
    Clear,
    Upsert(DeviceRow),
    Remove(String),
    Status(String),
    Log(String),
    /// `Some(id)` while the worker is busy with that device, `None` when idle again.
    Busy(Option<String>),
    Finished { ok: bool, message: String },
    Radio(RadioInfo),
    /// `Some(reason)` when Bluetooth scanning couldn't start, `None` once it runs.
    ScanError(Option<String>),
    /// Battery of a connected controller, keyed by `joycon::address_key` of its Bluetooth address.
    /// `None` once it can't be read any more (e.g. it disconnected).
    Battery { mac: String, battery: Option<crate::joycon::Battery> },
}

pub enum Cmd {
    Rescan,
    /// Pair the device; `nickname` (if any) is written to Windows once it's paired.
    Connect { id: String, nickname: Option<String> },
    Forget(String),
    /// Write `windows_name` as the device's name in Windows' Bluetooth list.
    Rename { id: String, address: String, windows_name: String, message: String },
    Quit,
}

/// Sender back to the UI thread. `wake` pokes the UI so it drains the channel.
#[derive(Clone)]
pub struct Tx {
    tx: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Tx {
    pub fn new(tx: Sender<Event>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Tx { tx, wake }
    }
    pub fn send(&self, e: Event) {
        if self.tx.send(e).is_ok() {
            (self.wake)();
        }
    }
    pub(crate) fn status(&self, s: impl Into<String>) {
        self.send(Event::Status(s.into()));
    }
    pub(crate) fn log(&self, s: impl Into<String>) {
        self.send(Event::Log(s.into()));
    }
}


pub fn looks_like_switch(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "joy-con",
        "pro controller",
        "snes controller",
        "nes controller",
        "n64 controller",
        "md/gen",
        "nintendo",
    ]
    .iter()
    .any(|k| n.contains(k))
}

