//! The notification-area icon (Windows): battery tooltip, low-battery warnings, and a menu to
//! reopen or quit DockCast. It runs the Windows message loop on the main thread.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use native_windows_gui as nwg;
use nwg::Event as E;

pub enum TrayMsg {
    LowBattery { title: String, text: String },
    Tip(String),
    Quit,
}

/// Send messages to the tray from any thread.
#[derive(Clone)]
pub struct TrayHandle {
    tx: Sender<TrayMsg>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl TrayHandle {
    pub fn send(&self, m: TrayMsg) {
        if self.tx.send(m).is_ok() {
            (self.wake)();
        }
    }
}

#[derive(Default)]
struct Ui {
    tray: nwg::TrayNotification,
    window: nwg::MessageWindow,
    embed: nwg::EmbedResource,
    icon: nwg::Icon,
    notice: nwg::Notice,
    menu: nwg::Menu,
    open: nwg::MenuItem,
    quit: nwg::MenuItem,
}

pub struct Tray {
    ui: Ui,
    rx: Receiver<TrayMsg>,
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

impl Tray {
    /// Builds the icon. Returns `None` if Windows' UI can't be initialised (DockCast then simply
    /// runs without it).
    pub fn build(tip: &str) -> Option<(Tray, TrayHandle)> {
        nwg::init().ok()?;
        let mut ui = Ui::default();
        nwg::MessageWindow::builder().build(&mut ui.window).ok()?;
        let _ = nwg::EmbedResource::builder().build(&mut ui.embed);
        let _ = nwg::Icon::builder()
            .source_embed(Some(&ui.embed))
            .source_embed_id(1)
            .strict(false)
            .size(Some((32, 32)))
            .build(&mut ui.icon);
        nwg::Notice::builder().parent(&ui.window).build(&mut ui.notice).ok()?;
        let _ = nwg::TrayNotification::builder()
            .parent(&ui.window)
            .icon(Some(&ui.icon))
            .tip(Some(&clip(tip, 127)))
            .build(&mut ui.tray);
        let _ = nwg::Menu::builder().popup(true).parent(&ui.window).build(&mut ui.menu);
        let _ = nwg::MenuItem::builder().text("Open DockCast  ·  開啟").parent(&ui.menu).build(&mut ui.open);
        let _ = nwg::MenuItem::builder().text("Quit DockCast  ·  結束").parent(&ui.menu).build(&mut ui.quit);

        let (tx, rx) = mpsc::channel();
        let sender = ui.notice.sender();
        let handle = TrayHandle { tx, wake: Arc::new(move || sender.notice()) };
        Some((Tray { ui, rx }, handle))
    }

    /// Runs until a `TrayMsg::Quit` arrives. `open` brings DockCast's window back; `quit` asks the
    /// app to shut down (which then sends `Quit`).
    pub fn run(self, open: impl Fn() + 'static, quit: impl Fn() + 'static) {
        let Tray { ui, rx } = self;
        let ui = std::rc::Rc::new(ui);
        let u = ui.clone();
        let handler = nwg::full_bind_event_handler(&ui.window.handle, move |evt, _data, handle| match evt {
            E::OnNotice if handle == u.notice.handle => {
                while let Ok(m) = rx.try_recv() {
                    match m {
                        TrayMsg::LowBattery { title, text } => {
                            if !u.tray.handle.blank() {
                                u.tray.show(&clip(&text, 255), Some(&clip(&title, 63)), Some(nwg::TrayNotificationFlags::WARNING_ICON), None);
                            }
                        }
                        TrayMsg::Tip(t) => {
                            if !u.tray.handle.blank() {
                                u.tray.set_tip(&clip(&t, 127));
                            }
                        }
                        TrayMsg::Quit => nwg::stop_thread_dispatch(),
                    }
                }
            }
            E::OnMousePress(nwg::MousePressEvent::MousePressLeftUp) | E::OnTrayNotificationUserClose
                if handle == u.tray.handle =>
            {
                open()
            }
            E::OnContextMenu if handle == u.tray.handle => {
                let (x, y) = nwg::GlobalCursor::position();
                u.menu.popup(x, y);
            }
            E::OnMenuItemSelected if handle == u.open.handle => open(),
            E::OnMenuItemSelected if handle == u.quit.handle => quit(),
            _ => {}
        });
        nwg::dispatch_thread_events();
        nwg::unbind_event_handler(&handler);
    }
}
