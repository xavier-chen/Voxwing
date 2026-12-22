//! Keep just the tray and two hotkeys alive. The panel owns its entire graphics
//! stack and can return all memory to the OS when dismissed.
use crate::tray;
use anyhow::Result;
use std::{
    io::Write,
    process::{ChildStdin, Command, Stdio},
    sync::{OnceLock, mpsc},
    thread,
};

pub const EXIT_HOST: i32 = 42;
enum Event {
    Command(&'static str),
    Closed(u32, bool),
}
static QUEUE: OnceLock<mpsc::Sender<Event>> = OnceLock::new();
pub fn send(command: &'static str) {
    if let Some(tx) = QUEUE.get() {
        let _ = tx.send(Event::Command(command));
    }
}
fn launch(keys: bool) -> Result<(u32, ChildStdin)> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("--panel")
        .arg(if keys { "keys" } else { "no-keys" })
        .stdin(Stdio::piped());
    let mut child = cmd.spawn()?;
    let pid = child.id();
    let pipe = child.stdin.take().unwrap();
    thread::spawn(move || {
        let quit = child.wait().is_ok_and(|v| v.code() == Some(EXIT_HOST));
        let _ = QUEUE.get().unwrap().send(Event::Closed(pid, quit));
    });
    Ok((pid, pipe))
}

fn serve(rx: mpsc::Receiver<Event>, keys: bool) {
    let mut panel: Option<(u32, ChildStdin)> = None;
    if crate::settings::Settings::load().is_ok_and(|s| s.wake_enabled) {
        send("arm");
    }
    for event in rx {
        let id = match event {
            Event::Closed(_, true) | Event::Command("quit") => break,
            Event::Closed(pid, false) => {
                if panel.as_ref().is_some_and(|p| p.0 == pid) {
                    panel = None;
                }
                continue;
            }
            Event::Command(id) => id,
        };
        if let Some((_, pipe)) = &mut panel
            && writeln!(pipe, "{id}").is_ok()
        {
            continue;
        }
        if id == "cancel" {
            continue;
        }
        match launch(keys) {
            Ok((pid, mut pipe)) => {
                let _ = writeln!(pipe, "{id}");
                panel = Some((pid, pipe));
            }
            Err(e) => eprintln!("打开面板失败: {e}"),
        }
    }
    // EOF also closes the panel if the host exits unexpectedly.
    drop(panel);
    #[cfg(not(target_os = "linux"))]
    let _ = slint::quit_event_loop();
}

pub fn run(hidden: bool) -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let _ = QUEUE.set(tx);
    #[cfg(target_os = "linux")]
    {
        let keys = tray::hotkeys();
        let _tray = match tray::start() {
            Ok(t) => t,
            Err(e) => {
                eprintln!("托盘不可用，切换到窗口模式: {e}");
                forward(rx);
                return crate::panel(false, keys.is_some());
            }
        };
        if !hidden {
            send("open");
        }
        serve(rx, keys.is_some());
    }
    #[cfg(not(target_os = "linux"))]
    {
        // AppKit requires a running main event loop before creating status items.
        use std::cell::OnceCell;
        thread_local! { static RESOURCES: OnceCell<(Option<tray_icon::TrayIcon>, Option<global_hotkey::GlobalHotKeyManager>)> = const { OnceCell::new() }; }
        slint::BackendSelector::new().select()?;
        slint::invoke_from_event_loop(move || {
            let keys = tray::hotkeys();
            let has_keys = keys.is_some();
            let tray = match tray::start() {
                Ok(t) => {
                    if !hidden {
                        send("open");
                    }
                    thread::spawn(move || serve(rx, has_keys));
                    Some(t)
                }
                Err(e) => {
                    eprintln!("托盘不可用，切换到窗口模式: {e}");
                    forward(rx);
                    if let Err(e) = crate::init_panel(false, has_keys) {
                        eprintln!("{e}");
                        let _ = slint::quit_event_loop();
                    }
                    None
                }
            };
            RESOURCES.with(|owner| {
                let _ = owner.set((tray, keys));
            });
        })?;
        slint::run_event_loop_until_quit()?;
        crate::with_app(|a| a.stop());
    }
    Ok(())
}

fn forward(rx: mpsc::Receiver<Event>) {
    thread::spawn(move || {
        while let Ok(Event::Command(id)) = rx.recv() {
            crate::dispatch(move |app| app.command(id));
        }
    });
}
