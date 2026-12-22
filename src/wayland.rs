//! User-granted XDG RemoteDesktop session. No virtual kernel devices or root.
use anyhow::{Context, Result, bail, ensure};
use futures_lite::{StreamExt, future};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use zbus::{
    Connection, Proxy,
    zvariant::{OwnedFd, OwnedObjectPath, OwnedValue, Value},
};

const SERVICE: &str = "org.freedesktop.portal.Desktop";
const ROOT: &str = "/org/freedesktop/portal/desktop";
const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
const SCREEN: &str = "org.freedesktop.portal.ScreenCast";
const SESSION: &str = "org.freedesktop.portal.Session";

type Data = HashMap<String, OwnedValue>;
type Options<'a> = HashMap<&'a str, Value<'a>>;

#[derive(Clone, Copy)]
struct Monitor {
    node: u32,
    size: (i32, i32),
}

pub struct Remote {
    proxy: Proxy<'static>,
    path: OwnedObjectPath,
    monitor: Option<Monitor>,
    active: AtomicBool,
}

async fn request(proxy: &Proxy<'_>, method: &str, path: Option<&OwnedObjectPath>) -> Result<Data> {
    let bus = proxy.connection();
    let name = bus
        .unique_name()
        .context("无法连接桌面总线")?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");
    let nonce =
        std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), &name);
    let token = format!("voxwing_{nonce:x}");
    let handle = format!("{ROOT}/request/{name}/{token}");
    let req = Proxy::new(
        bus,
        SERVICE,
        handle.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await?;
    let mut signal = req.receive_signal("Response").await?;
    let mut opts = Options::from([("handle_token", Value::from(token.as_str()))]);
    let actual: OwnedObjectPath = match method {
        "CreateSession" => {
            opts.insert("session_handle_token", Value::from(token.as_str()));
            proxy.call(method, &opts).await?
        }
        "SelectDevices" | "SelectSources" => {
            opts.insert(
                "types",
                Value::from(if method == "SelectDevices" {
                    3u32
                } else {
                    1u32
                }),
            );
            proxy
                .call(method, &(path.context("未创建会话")?, opts))
                .await?
        }
        "Start" => {
            proxy
                .call(method, &(path.context("未创建会话")?, "", opts))
                .await?
        }
        _ => bail!("未知请求"),
    };
    ensure!(actual.as_str() == handle, "系统返回的请求不匹配");
    let response = future::race(async { signal.next().await }, async {
        async_io::Timer::after(Duration::from_secs(180)).await;
        None
    })
    .await
    .context("授权窗口超时，请重试")?;
    let (code, data): (u32, Data) = response.body().deserialize()?;
    ensure!(code == 0, "桌面控制授权已取消或被拒绝");
    Ok(data)
}
impl Remote {
    pub fn connect(screen: bool) -> Result<Arc<Self>> {
        async_io::block_on(async {
            let bus = Connection::session().await?;
            let proxy = Proxy::new(&bus, SERVICE, ROOT, REMOTE).await?;
            let mut create = request(&proxy, "CreateSession", None).await?;
            let path = OwnedObjectPath::try_from(String::try_from(
                create.remove("session_handle").context("缺少会话地址")?,
            )?)?;
            let session = Proxy::new(&bus, SERVICE, path.clone(), SESSION).await?;
            let mut closed = session.receive_signal("Closed").await?;
            request(&proxy, "SelectDevices", Some(&path)).await?;
            if screen {
                let sc = Proxy::new(&bus, SERVICE, ROOT, SCREEN).await?;
                request(&sc, "SelectSources", Some(&path)).await?;
            }
            let mut data = request(&proxy, "Start", Some(&path)).await?;
            let devices = u32::try_from(data.remove("devices").context("未授予设备权限")?)?;
            ensure!(devices & 3 == 3, "需要选择键盘和指针两项权限");
            let monitor = if screen {
                let mut streams =
                    Vec::<(u32, Data)>::try_from(data.remove("streams").context("未选择显示器")?)?;
                ensure!(streams.len() == 1, "请选择一个显示器");
                let (node, mut info) = streams.remove(0);
                let size = <(i32, i32)>::try_from(
                    info.remove("logical_size")
                        .or_else(|| info.remove("size"))
                        .context("缺少显示器尺寸")?,
                )?;
                ensure!(size.0 > 0 && size.1 > 0, "显示器尺寸错误");
                Some(Monitor { node, size })
            } else {
                None
            };
            let remote = Arc::new(Self {
                proxy,
                path,
                monitor,
                active: AtomicBool::new(true),
            });
            let weak = Arc::downgrade(&remote);
            std::thread::spawn(move || {
                async_io::block_on(async {
                    closed.next().await;
                });
                if let Some(remote) = weak.upgrade() {
                    remote.active.store(false, Ordering::Release);
                    crate::dispatch(|app| app.remote_changed());
                }
            });
            Ok(remote)
        })
    }
    pub fn live(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
    pub fn screen(&self) -> bool {
        self.live() && self.monitor.is_some()
    }
    pub fn close(&self) {
        if !self.active.swap(false, Ordering::AcqRel) {
            return;
        }
        let _: zbus::Result<()> = async_io::block_on(async {
            Proxy::new(self.proxy.connection(), SERVICE, self.path.clone(), SESSION)
                .await?
                .call("Close", &())
                .await
        });
    }
    pub fn capture(&self) -> Result<image::RgbImage> {
        use std::process::{Command, Stdio};
        let monitor = self.monitor.context("未共享显示器")?;
        ensure!(self.live(), "授权已失效");
        let socket: OwnedFd = async_io::block_on(async {
            Proxy::new(self.proxy.connection(), SERVICE, ROOT, SCREEN)
                .await?
                .call("OpenPipeWireRemote", &(&self.path, Options::new()))
                .await
        })?;
        // Only pull a single frame from the monitor chosen in the portal.
        let pipe = std::os::fd::OwnedFd::from(socket);
        let output = Command::new("timeout")
            .args([
                "8s",
                "gst-launch-1.0",
                "-q",
                "pipewiresrc",
                "fd=0",
                &format!("path={}", monitor.node),
                "num-buffers=1",
                "!",
                "videoconvert",
                "!",
                "pngenc",
                "snapshot=true",
                "!",
                "fdsink",
                "fd=1",
            ])
            .stdin(Stdio::from(pipe))
            .output()
            .context("需要 GStreamer 和 PipeWire 插件")?;
        ensure!(
            output.status.success(),
            "读取共享屏幕失败，请重新授权或检查 PipeWire"
        );
        Ok(
            image::load_from_memory_with_format(&output.stdout, image::ImageFormat::Png)?
                .into_rgb8(),
        )
    }
    pub fn motion(&self, dx: i32, dy: i32) -> Result<()> {
        Ok(async_io::block_on(self.proxy.call(
            "NotifyPointerMotion",
            &(&self.path, Options::new(), dx as f64, dy as f64),
        ))?)
    }
    pub fn absolute(&self, x: u16, y: u16) -> Result<()> {
        let m = self.monitor.context("需要桌面共享权限")?;
        let (px, py) = crate::screen::pixel((m.size.0 as u32, m.size.1 as u32), x, y);
        Ok(async_io::block_on(self.proxy.call(
            "NotifyPointerMotionAbsolute",
            &(&self.path, Options::new(), m.node, px as f64, py as f64),
        ))?)
    }
    pub fn scroll(&self, lines: i32) -> Result<()> {
        Ok(async_io::block_on(self.proxy.call(
            "NotifyPointerAxisDiscrete",
            &(&self.path, Options::new(), 0u32, lines),
        ))?)
    }
    fn event(&self, method: &str, code: i32, down: bool) -> Result<()> {
        ensure!(self.live(), "桌面授权已撤销");
        Ok(async_io::block_on(self.proxy.call(
            method,
            &(&self.path, Options::new(), code, u32::from(down)),
        ))?)
    }
    pub fn click(&self, right: bool) -> Result<()> {
        let code = if right { 0x111 } else { 0x110 };
        self.event("NotifyPointerButton", code, true)?;
        self.event("NotifyPointerButton", code, false)
    }
    pub fn key(&self, key: enigo::Key, down: bool) -> Result<()> {
        self.event("NotifyKeyboardKeysym", keysym(key)?, down)
    }
}

fn keysym(key: enigo::Key) -> Result<i32> {
    use enigo::Key::*;
    let sym = match key {
        Unicode(c) if c.is_ascii() => c as i32,
        Alt => 0xffe9,
        Control => 0xffe3,
        Shift => 0xffe1,
        Tab => 0xff09,
        Escape => 0xff1b,
        Home => 0xff50,
        End => 0xff57,
        PageUp => 0xff55,
        PageDown => 0xff56,
        LeftArrow => 0xff51,
        UpArrow => 0xff52,
        RightArrow => 0xff53,
        DownArrow => 0xff54,
        Backspace => 0xff08,
        Return => 0xff0d,
        Space => 0x20,
        _ => bail!("不支持的按键"),
    };
    Ok(sym)
}

// GNOME exposes input-only sessions on the local user bus. Open one only
// during a confirmed plan and end it immediately afterwards.
const MUTTER: &str = "org.gnome.Mutter.RemoteDesktop";
pub fn gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|s| s.split(':').any(|v| v.eq_ignore_ascii_case("GNOME")))
}
pub struct Mutter(Proxy<'static>);
impl Mutter {
    pub fn start() -> Result<Self> {
        async_io::block_on(async {
            let bus = Connection::session().await?;
            let root = Proxy::new(&bus, MUTTER, "/org/gnome/Mutter/RemoteDesktop", MUTTER).await?;
            let path: OwnedObjectPath = root.call("CreateSession", &()).await?;
            let session =
                Proxy::new(&bus, MUTTER, path, "org.gnome.Mutter.RemoteDesktop.Session").await?;
            session
                .call::<_, _, ()>("Start", &())
                .await
                .context("GNOME 未能开始键鼠会话，请在设置中选择系统授权")?;
            Ok(Self(session))
        })
    }
    pub fn motion(&self, x: i32, y: i32) -> Result<()> {
        Ok(async_io::block_on(self.0.call(
            "NotifyPointerMotionRelative",
            &(x as f64, y as f64),
        ))?)
    }
    pub fn scroll(&self, lines: i32) -> Result<()> {
        Ok(async_io::block_on(
            self.0.call("NotifyPointerAxisDiscrete", &(0u32, lines)),
        )?)
    }
    pub fn click(&self, right: bool) -> Result<()> {
        let code = if right { 0x111i32 } else { 0x110i32 };
        for down in [true, false] {
            async_io::block_on(
                self.0
                    .call::<_, _, ()>("NotifyPointerButton", &(code, down)),
            )?;
        }
        Ok(())
    }
    pub fn key(&self, key: enigo::Key, down: bool) -> Result<()> {
        Ok(async_io::block_on(self.0.call(
            "NotifyKeyboardKeysym",
            &(keysym(key)? as u32, down),
        ))?)
    }
}
impl Drop for Mutter {
    fn drop(&mut self) {
        let _ = async_io::block_on(self.0.call::<_, _, ()>("Stop", &()));
    }
}

const SAVER: &str = "org.gnome.ScreenSaver";
async fn saver(bus: &Connection) -> Result<Proxy<'static>> {
    Ok(Proxy::new(bus, SAVER, "/org/gnome/ScreenSaver", SAVER).await?)
}
pub fn locked() -> Result<bool> {
    if !gnome() {
        return Ok(false);
    }
    async_io::block_on(async {
        let conn = Connection::session().await?;
        Ok(saver(&conn).await?.call("GetActive", &()).await?)
    })
}
pub fn ensure_unlocked() -> Result<()> {
    ensure!(!locked()?, "桌面已经锁定");
    Ok(())
}
pub fn watch_lock() {
    std::thread::spawn(|| {
        let result: Result<()> = async_io::block_on(async {
            let bus = Connection::session().await?;
            let p = saver(&bus).await?;
            let mut events = p.receive_signal("ActiveChanged").await?;
            let current: bool = p.call("GetActive", &()).await?;
            crate::dispatch(move |app| app.lock_changed(current));
            while let Some(event) = events.next().await {
                let (locked,): (bool,) = event.body().deserialize()?;
                crate::dispatch(move |app| app.lock_changed(locked));
            }
            Ok(())
        });
        if let Err(e) = result {
            eprintln!("锁屏状态不可用: {e}");
        }
        crate::dispatch(|app| app.lock_changed(true));
    });
}

impl Mutter {
    // Provide UTF-8 directly through the Wayland compositor. An XWayland
    // selection alone can leave Ctrl+V pointing at unrelated native content.
    pub fn paste(&self, text: &str, cancel: &AtomicBool) -> Result<()> {
        use std::io::Write;
        async_io::block_on(async {
            let p = &self.0;
            let mut owners = p.receive_signal("SelectionOwnerChanged").await?;
            let mut requests = p.receive_signal("SelectionTransfer").await?;
            p.call::<_, _, ()>("EnableClipboard", &Options::new())
                .await?;
            let transfer = async {
                let opts = Options::from([(
                    "mime-types",
                    Value::from(vec!["text/plain;charset=utf-8", "text/plain"]),
                )]);
                p.call::<_, _, ()>("SetSelection", &opts).await?;
                future::race(
                    async {
                        while let Some(msg) = owners.next().await {
                            let (mut info,): (Data,) = msg.body().deserialize()?;
                            if info
                                .remove("session-is-owner")
                                .is_some_and(|v| bool::try_from(v).unwrap_or(false))
                            {
                                return Ok::<_, anyhow::Error>(());
                            }
                        }
                        bail!("无法取得粘贴内容")
                    },
                    async {
                        async_io::Timer::after(Duration::from_millis(800)).await;
                        bail!("系统未确认粘贴内容")
                    },
                )
                .await?;
                ensure!(!cancel.load(Ordering::Acquire), "已停止");
                let key = |sym: u32, state: bool| async move {
                    p.call::<_, _, ()>("NotifyKeyboardKeysym", &(sym, state))
                        .await
                };
                key(0xffe3, true).await?;
                let press = key(118, true).await;
                let release = key(118, false).await;
                key(0xffe3, false).await?;
                press?;
                release?;
                let mut written = false;
                let until = std::time::Instant::now() + Duration::from_millis(620);
                while let Some(msg) = future::race(async { requests.next().await }, async {
                    async_io::Timer::at(until).await;
                    None
                })
                .await
                {
                    let (mime, serial): (String, u32) = msg.body().deserialize()?;
                    ensure!(
                        mime == "text/plain" || mime == "text/plain;charset=utf-8",
                        "系统请求了未知的粘贴格式"
                    );
                    let fd: OwnedFd = p.call("SelectionWrite", &(serial,)).await?;
                    let mut file = std::fs::File::from(std::os::fd::OwnedFd::from(fd));
                    let result = file.write_all(text.as_bytes());
                    drop(file);
                    p.call::<_, _, ()>("SelectionWriteDone", &(serial, result.is_ok()))
                        .await?;
                    result?;
                    written = true;
                }
                ensure!(written, "没有应用读取文字，请检查目标输入框");
                Ok(())
            }
            .await;
            let _ = p.call::<_, _, ()>("DisableClipboard", &()).await;
            transfer
        })
    }
}
