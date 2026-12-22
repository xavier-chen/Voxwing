//! A short-lived AT-SPI connection. Only control labels are exposed to decision backends.
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::VecDeque,
    hash::{Hash, Hasher},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use zbus::{
    Connection,
    zvariant::{OwnedObjectPath, OwnedValue},
};
const IFACE: &str = "org.a11y.atspi.Accessible";
type Node = (String, OwnedObjectPath);
const ACTIVE: u32 = 1 << 1;
const SHOWING: u32 = 1 << 25;
const ENABLED: u32 = 1 << 8;
const FOCUSED: u32 = 1 << 12;
const EDITABLE: u32 = 1 << 7;
const DOCUMENT: u32 = 95;
const PASSWORD: u32 = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    node: Node,
    frame: Node,
    signature: u64,
    pub label: String,
    pub role: u32,
    pub input: bool,
    pub focused: bool,
    pub web: bool,
    pub headline: bool,
}
impl Target {
    pub fn link(&self) -> bool {
        self.role == 88
    }
    pub fn kind(&self) -> &'static str {
        if self.input {
            "输入框"
        } else if self.link() {
            "链接"
        } else {
            "按钮"
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct View {
    pub targets: Vec<Target>,
    pub browser: bool,
    pub dedicated: bool,
    pub password: bool,
    pub identity: u64,
}

async fn connect() -> Result<Connection> {
    let session = Connection::session().await?;
    let addr: String = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .await?
        .body()
        .deserialize()?;
    ensure!(addr.starts_with("unix:"), "无障碍服务地址无效");
    Ok(zbus::connection::Builder::address(addr.as_str())?
        .method_timeout(Duration::from_millis(400))
        .build()
        .await?)
}
async fn query(bus: &Connection, n: &Node, m: &str) -> Result<zbus::Message> {
    Ok(bus
        .call_method(Some(n.0.as_str()), n.1.as_str(), Some(IFACE), m, &())
        .await?)
}
async fn name(bus: &Connection, n: &Node) -> Result<String> {
    let v: OwnedValue = bus
        .call_method(
            Some(n.0.as_str()),
            n.1.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(IFACE, "Name"),
        )
        .await?
        .body()
        .deserialize()?;
    Ok(String::try_from(v)?)
}
async fn children(bus: &Connection, n: &Node) -> Result<Vec<Node>> {
    Ok(query(bus, n, "GetChildren").await?.body().deserialize()?)
}
async fn role(bus: &Connection, n: &Node) -> Result<u32> {
    Ok(query(bus, n, "GetRole").await?.body().deserialize()?)
}
async fn state(bus: &Connection, n: &Node) -> Result<u32> {
    let states: Vec<u32> = query(bus, n, "GetState").await?.body().deserialize()?;
    Ok(states.first().copied().unwrap_or(0))
}
fn check(cancel: &AtomicBool) -> Result<()> {
    ensure!(!cancel.load(Ordering::Acquire), "已停止");
    Ok(())
}
async fn inspect(bus: &Connection, cancel: &AtomicBool) -> Result<View> {
    let start = Instant::now();
    let root = (
        "org.a11y.atspi.Registry".to_owned(),
        OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root")?,
    );
    let mut best = None;
    let mut frames = vec![];
    for app in children(bus, &root).await?.into_iter().take(90) {
        check(cancel)?;
        for frame in children(bus, &app)
            .await
            .unwrap_or_default()
            .into_iter()
            .take(20)
        {
            let flags = state(bus, &frame).await.unwrap_or(0);
            if flags & SHOWING == 0 || !matches!(role(bus, &frame).await, Ok(23 | 16 | 69)) {
                continue;
            }
            let app_name = name(bus, &app)
                .await
                .unwrap_or_default()
                .to_ascii_lowercase();
            let browser = ["chrome", "chromium", "firefox", "brave", "edge"]
                .iter()
                .any(|a| app_name.contains(a));
            // Chromium often only marks the active descendant, not the frame.
            if flags & ACTIVE != 0 || browser {
                frames.push((flags & ACTIVE != 0, browser, frame));
            }
        }
    }
    frames.sort_by_key(|(a, ..)| !*a);
    for (active, browser, frame) in frames {
        let mut sig = std::collections::hash_map::DefaultHasher::new();
        frame.hash(&mut sig);
        name(bus, &frame).await.unwrap_or_default().hash(&mut sig);
        let mut view = View {
            browser,
            ..View::default()
        };
        let mut focus = false;
        let mut doc = false;
        let mut q = VecDeque::from([(frame.clone(), false, false)]);
        for _ in 0..720 {
            let Some((node, in_doc, headline)) = q.pop_front() else {
                break;
            };
            if node.1.as_str().ends_with("/null") || node.0 != frame.0 {
                continue;
            }
            check(cancel)?;
            ensure!(start.elapsed() < Duration::from_secs(4), "页面读取超时");
            let Ok(r) = role(bus, &node).await else {
                continue;
            };
            let flags = state(bus, &node).await.unwrap_or(0);
            let focused = flags & FOCUSED != 0;
            focus |= focused;
            let web = in_doc || r == DOCUMENT;
            if r == DOCUMENT && flags & SHOWING != 0 {
                doc = true;
                node.hash(&mut sig);
                name(bus, &node).await.unwrap_or_default().hash(&mut sig);
            }
            if r == PASSWORD {
                view.password |= focused;
                continue;
            }
            if (web || !browser) && flags & SHOWING != 0 && flags & ENABLED != 0 {
                let input = r == 79 || flags & EDITABLE != 0;
                if input || matches!(r, 43 | 88 | 11 | 7 | 35 | 62 | 37 | 44 | 45 | 117 | 129) {
                    let mut label = name(bus, &node)
                        .await
                        .unwrap_or_default()
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    if input && label.is_empty() {
                        label = "输入框".into();
                    }
                    if voxwing_core::valid_text(&label, 160) && view.targets.len() < 120 {
                        view.targets.push(Target {
                            node: node.clone(),
                            frame: frame.clone(),
                            signature: 0,
                            label,
                            role: r,
                            input,
                            focused,
                            web,
                            headline,
                        });
                    }
                }
            }
            if matches!(r, 40 | 79 | 116 | 61 | 43 | 88 | 7 | 62 | 35) {
                continue;
            }
            if let Ok(nodes) = children(bus, &node).await {
                q.extend(
                    nodes
                        .into_iter()
                        .take(120)
                        .map(|child| (child, web, headline || r == 83)),
                );
            }
        }
        if !active && !focus {
            continue;
        }
        if browser {
            view.dedicated = voice_profile(bus, &frame).await.unwrap_or(false);
        }
        if browser && !doc {
            view.targets.clear();
        }
        view.identity = sig.finish();
        for t in &mut view.targets {
            t.signature = view.identity;
        }
        if active {
            return Ok(view);
        }
        if best.is_some() {
            bail!("多个窗口同时报告焦点，请切回目标窗口");
        }
        best = Some(view);
    }
    best.context("没有读到前台控件，请先说「打开网页」或切回应用")
}

// Verify the accessibility peer belongs to our browser before acting on a
// follow-up command. The browser is launched with a separate user-data-dir.
async fn voice_profile(bus: &Connection, frame: &Node) -> Result<bool> {
    let pid: u32 = bus
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetConnectionUnixProcessID",
            &(frame.0.as_str(),),
        )
        .await?
        .body()
        .deserialize()?;
    let path = crate::settings::Settings::directory()?.join("voice-browser");
    let flag = format!("--user-data-dir={}", path.display());
    let args = std::fs::read(format!("/proc/{pid}/cmdline"))?;
    Ok(args.split(|b| *b == 0).any(|x| x == flag.as_bytes()))
}

// A pending decision binds to the specific front window, document, controls,
// focus and editable text. Keep only a short-lived digest, never the text.
// Password nodes are skipped at enumeration time.
pub fn confirmation_context(cancel: &AtomicBool) -> Result<u64> {
    crate::wayland::ensure_unlocked()?;
    async_io::block_on(async {
        let bus = connect().await?;
        let v = inspect(&bus, cancel).await?;
        ensure!(
            !v.password && !v.targets.is_empty(),
            "无法复核当前操作，请手动完成"
        );
        let mut signature = std::collections::hash_map::DefaultHasher::new();
        v.identity.hash(&mut signature);
        for target in v.targets {
            check(cancel)?;
            target.node.hash(&mut signature);
            target.focused.hash(&mut signature);
            target.label.hash(&mut signature);
            if target.input {
                let text: String = bus
                    .call_method(
                        Some(target.node.0.as_str()),
                        target.node.1.as_str(),
                        Some("org.a11y.atspi.Text"),
                        "GetText",
                        &(0i32, 4097i32),
                    )
                    .await?
                    .body()
                    .deserialize()?;
                ensure!(text.chars().count() <= 4096, "输入过长，请手动确认");
                text.hash(&mut signature);
            }
        }
        Ok(signature.finish())
    })
}

pub fn observe(cancel: &AtomicBool) -> Result<View> {
    crate::wayland::ensure_unlocked()?;
    async_io::block_on(async {
        let bus = connect().await?;
        inspect(&bus, cancel).await
    })
}
pub fn activate(target: &Target, cancel: &AtomicBool) -> Result<()> {
    crate::wayland::ensure_unlocked()?;
    async_io::block_on(async {
        let bus = connect().await?;
        let now = inspect(&bus, cancel).await?;
        ensure!(now.targets.contains(target), "窗口或控件已改变，已停止");
        check(cancel)?;
        let n = &target.node;
        let result = if target.input {
            bus.call_method(
                Some(n.0.as_str()),
                n.1.as_str(),
                Some("org.a11y.atspi.Component"),
                "GrabFocus",
                &(),
            )
            .await?
        } else {
            bus.call_method(
                Some(n.0.as_str()),
                n.1.as_str(),
                Some("org.a11y.atspi.Action"),
                "DoAction",
                &(0i32,),
            )
            .await?
        };
        ensure!(result.body().deserialize::<bool>()?, "目标控件拒绝了操作");
        Ok(())
    })
}
