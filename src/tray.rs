use crate::host::send;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};

pub fn hotkeys() -> Option<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new().ok()?;
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::SUPER | Modifiers::SHIFT
    } else {
        Modifiers::CONTROL | Modifiers::ALT
    };
    let voice = HotKey::new(Some(modifiers), Code::Space);
    let stop = HotKey::new(Some(modifiers), Code::Escape);
    manager.register(voice).ok()?;
    let _ = manager.register(stop);
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            if e.id == voice.id() {
                send("voice");
            }
            if e.id == stop.id() {
                send("cancel");
            }
        }
    }));
    Some(manager)
}

const MENU: [(&str, &str); 7] = [
    ("open", "声羽 · 工作台  ·  Voxwing"),
    ("voice", "开始或结束录音  ·  Record / stop"),
    ("preferences", "唤醒词与桌面控制  ·  Settings"),
    ("disable-wake", "关闭语音唤醒  ·  Disable wake"),
    ("plugins", "我的插件  ·  Plugins"),
    ("cancel", "停止任务  ·  Cancel"),
    ("quit", "退出声羽  ·  Quit"),
];

pub fn icon() -> Vec<u8> {
    include_bytes!(concat!(env!("OUT_DIR"), "/mark.rgba")).to_vec()
}

#[cfg(target_os = "linux")]
pub struct Indicator(pub Vec<u8>);
#[cfg(target_os = "linux")]
impl ksni::Tray for Indicator {
    fn id(&self) -> String {
        "voxwing".into()
    }
    fn title(&self) -> String {
        "声羽 · Voxwing".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni::Icon {
            width: 48,
            height: 48,
            data: self.0.clone(),
        }]
    }
    fn activate(&mut self, _: i32, _: i32) {
        send("open");
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        MENU.into_iter()
            .map(|(id, label)| {
                ksni::menu::StandardItem {
                    label: label.to_owned(),
                    activate: Box::new(move |_| send(id)),
                    ..Default::default()
                }
                .into()
            })
            .collect()
    }
}

#[cfg(target_os = "linux")]
pub fn start() -> anyhow::Result<ksni::blocking::Handle<Indicator>> {
    use ksni::blocking::TrayMethods;
    let mut data = icon();
    for p in data.as_chunks_mut::<4>().0 {
        p.rotate_right(1);
    }
    // GNOME temporarily removes the app-indicator watcher while locked.
    // Keep the tray service alive so ksni can re-register it on unlock.
    let suspended = crate::desktop::wayland() && crate::wayland::locked().unwrap_or(false);
    Ok(Indicator(data).assume_sni_available(suspended).spawn()?)
}
#[cfg(not(target_os = "linux"))]
pub fn start() -> anyhow::Result<tray_icon::TrayIcon> {
    use tray_icon::{
        Icon, TrayIconBuilder,
        menu::{Menu, MenuEvent, MenuItem},
    };
    let menu = Menu::new();
    for (id, title) in MENU {
        menu.append(&MenuItem::with_id(id, title, true, None))?;
    }
    MenuEvent::set_event_handler(Some(|e: MenuEvent| {
        if let Some((id, _)) = MENU.iter().find(|(id, _)| *id == e.id.0) {
            send(id);
        }
    }));
    let ico = Icon::from_rgba(icon(), 48, 48)?;
    Ok(TrayIconBuilder::new()
        .with_tooltip("声羽 · Voxwing")
        .with_icon(ico)
        .with_menu(Box::new(menu))
        .build()?)
}
