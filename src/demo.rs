//! Pretend Bluetooth worker for testing the Controllers panel without real hardware.
//! Used for non-Windows builds and with `--features demo`. It answers the same `Cmd`s with the
//! same kind of `Event`s (and messages) as `bt.rs`.
//!
//! Environment knobs: DOCKCAST_DEMO_FAIL=1 makes Connect fail, DOCKCAST_DEMO_LOW=<percent>
//! drops the connected Joy-Con's battery to that level after a few seconds.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::joycon::{self, Battery, Level};
use crate::types::{Cmd, DeviceRow, Event, RadioInfo, Tx};

pub fn spawn(tx: Tx) -> Sender<Cmd> {
    let (ctx, crx) = mpsc::channel();
    let _ = thread::Builder::new().name("demo-bluetooth".into()).spawn(move || run(crx, tx));
    ctx
}

fn row(name: &str, address: &str, paired: bool, connected: bool, rssi: Option<i32>) -> DeviceRow {
    DeviceRow {
        id: format!("Bluetooth#Bluetooth00:1a:7d:da:71:13-{}", address.to_ascii_lowercase()),
        name: name.into(),
        address: address.into(),
        paired,
        connected,
        present: true,
        rssi,
        is_switch: crate::types::looks_like_switch(name),
    }
}

fn battery(percent: u8) -> Battery {
    let level = match percent {
        0..=9 => Level::Critical,
        10..=29 => Level::Low,
        30..=79 => Level::Medium,
        _ => Level::Full,
    };
    Battery { level: Some(level), charging: false, percent: Some(percent) }
}

fn run(rx: Receiver<Cmd>, tx: Tx) {
    let mut rows: HashMap<String, DeviceRow> = HashMap::new();
    for r in [
        row("Pro Controller", "98:B6:E9:12:34:56", false, false, Some(-52)),
        row("Joy-Con (L)", "7C:BB:8A:AA:01:02", true, false, None),
        row("Joy-Con (R)", "7C:BB:8A:AA:01:03", true, true, None),
        row("WH-1000XM4", "38:18:4C:00:11:22", true, false, None),
    ] {
        rows.insert(r.id.clone(), r);
    }
    tx.send(Event::Radio(RadioInfo::On));
    tx.send(Event::ScanError(None));
    for r in rows.values() {
        tx.send(Event::Upsert(r.clone()));
    }
    let joy_r = joycon::address_key("7C:BB:8A:AA:01:03");
    tx.send(Event::Battery { mac: joy_r.clone(), battery: Some(battery(64)) });

    let low_at = std::env::var("DOCKCAST_DEMO_LOW")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
        .map(|p| (Instant::now() + Duration::from_secs(3), p));
    let mut low_done = false;
    let fail = std::env::var("DOCKCAST_DEMO_FAIL").is_ok();

    loop {
        let cmd = match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(c) => c,
            Err(RecvTimeoutError::Timeout) => {
                if let (Some((at, p)), false) = (low_at, low_done) {
                    if Instant::now() >= at {
                        low_done = true;
                        tx.send(Event::Battery { mac: joy_r.clone(), battery: Some(battery(p)) });
                    }
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match cmd {
            Cmd::Quit => break,
            Cmd::Rescan => tx.log("Rescanning…"),
            Cmd::Connect { id, nickname } => {
                tx.send(Event::Busy(Some(id.clone())));
                let Some(mut r) = rows.get(&id).cloned() else {
                    tx.send(Event::Busy(None));
                    tx.send(Event::Finished {
                        ok: false,
                        message: "Couldn't find that controller anymore (not found). Click Rescan and try again.".into(),
                    });
                    continue;
                };
                let name = nickname.unwrap_or_else(|| r.name.clone());
                tx.log(format!("Connecting to {name} [{}]…", r.address));
                if r.paired {
                    tx.status(format!("Removing the old pairing for {name}…"));
                    thread::sleep(Duration::from_millis(900));
                }
                tx.status(format!("Pairing with {name}… keep it in pairing mode (lights running back and forth)."));
                thread::sleep(Duration::from_millis(1400));
                if fail {
                    tx.log("Attempt 1: no answer from the controller");
                    tx.send(Event::Busy(None));
                    let m = format!("Couldn't pair with {name} (no answer from the controller). Hold the SYNC button until the lights run back and forth, then click Connect again.");
                    tx.log(m.clone());
                    tx.send(Event::Finished { ok: false, message: m });
                    continue;
                }
                r.paired = true;
                r.connected = true;
                r.rssi = None;
                rows.insert(id.clone(), r.clone());
                tx.send(Event::Upsert(r.clone()));
                tx.send(Event::Busy(None));
                let m = format!("Done! {name} is connected.");
                tx.log(m.clone());
                tx.send(Event::Finished { ok: true, message: m });
                tx.send(Event::Battery { mac: joycon::address_key(&r.address), battery: Some(battery(81)) });
            }
            Cmd::Forget(id) => {
                tx.send(Event::Busy(Some(id.clone())));
                let Some(mut r) = rows.get(&id).cloned() else { continue };
                tx.status(format!("Removing the saved pairing for {}…", r.name));
                thread::sleep(Duration::from_millis(700));
                r.paired = false;
                r.connected = false;
                rows.insert(id.clone(), r.clone());
                tx.send(Event::Upsert(r.clone()));
                tx.send(Event::Battery { mac: joycon::address_key(&r.address), battery: None });
                tx.send(Event::Busy(None));
                let m = format!("Removed {} from Windows. Put it in pairing mode and click Connect.", r.name);
                tx.log(m.clone());
                tx.send(Event::Finished { ok: true, message: m });
            }
            Cmd::Rename { id, message, .. } => {
                tx.send(Event::Busy(Some(id)));
                thread::sleep(Duration::from_millis(300));
                tx.send(Event::Busy(None));
                tx.log(message.clone());
                tx.send(Event::Finished { ok: true, message });
            }
        }
    }
}
