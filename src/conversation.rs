//! Serial speech controller. The manual workbench does not own voice plans.
use super::{desktop::Desktop, settings::Settings};
#[cfg(target_os = "linux")]
use crate::access::{self, Target};
use anyhow::{Context, Result, bail, ensure};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use voxwing_core::{
    Action, Plan,
    control::{self, Risk},
    english, local,
    plugins::Plugin,
};

#[derive(Debug)]
enum Step {
    Local(Plan),
    #[cfg(target_os = "linux")]
    Control(Target),
}
struct Pending {
    step: Step,
    risk: Risk,
    time: Instant,
    context: u64,
}
#[derive(Default)]
pub struct Conversation {
    english: bool,
    pending: Option<Pending>,
    #[cfg(target_os = "linux")]
    choices: Vec<Target>,
    last_search: Option<String>,
    last_open: Option<(Instant, bool)>,
}
#[derive(Debug)]
pub enum Feedback {
    Done,
    Quiet,
    Ask(String),
    Confirm(String),
}

pub fn notify(msg: &str) {
    #[cfg(target_os = "linux")]
    if std::env::var_os("VOXWING_TEST_SILENT").is_none() {
        let text = msg
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        thread::spawn(move || {
            let _ = std::process::Command::new("notify-send")
                .args(["-a", "Voxwing", "-t", "12000", "--", "Voxwing", &text])
                .status();
        });
    }
    #[cfg(not(target_os = "linux"))]
    eprintln!("{msg}");
}

fn check(cancel: &AtomicBool) -> Result<()> {
    ensure!(!cancel.load(Ordering::Acquire), "已停止");
    #[cfg(target_os = "linux")]
    crate::wayland::ensure_unlocked()?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn application(t: &str) -> Option<&'static str> {
    let lower = t.to_ascii_lowercase();
    let t = lower.as_str();
    let name = t
        .strip_prefix("打开")
        .or_else(|| english::after(t, "open the"))
        .or_else(|| english::after(t, "open"))
        .or_else(|| english::after(t, "launch"))
        .or_else(|| t.strip_prefix("启动"))?
        .trim();
    Some(match name {
        "计算器" | "calculator" => "org.gnome.Calculator.desktop",
        "日历" | "calendar" => "org.gnome.Calendar.desktop",
        "文件管理器" | "文件夹" | "files" | "file manager" => "org.gnome.Nautilus.desktop",
        "系统设置" | "system settings" => "org.gnome.Settings.desktop",
        "文本编辑器" | "text editor" => "org.gnome.TextEditor.desktop",
        "微信" => "wechat.desktop",
        _ => return None,
    })
}

fn browser(url: &str) -> Result<bool> {
    #[cfg(target_os = "linux")]
    {
        use std::process::{Command, Stdio};
        let chrome = Command::new("xdg-settings")
            .args(["get", "default-web-browser"])
            .output()
            .is_ok_and(|r| String::from_utf8_lossy(&r.stdout).trim() == "google-chrome.desktop");
        if chrome && std::env::var_os("VOXWING_DEFAULT_BROWSER").is_none() {
            // Chrome only reads accessibility switches at process startup.
            // Keep the user's existing profiles and sign-in sessions untouched.
            let profile = Settings::directory()?.join("voice-browser");
            let mut cmd = Command::new("google-chrome");
            cmd.arg(format!("--user-data-dir={}", profile.display()))
                .args([
                    "--force-renderer-accessibility=complete",
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--disable-background-networking",
                    "--disable-sync",
                ]);
            if super::desktop::wayland() {
                cmd.arg("--ozone-platform=wayland");
            }
            let mut child = cmd
                .arg(url)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok(true);
        }
    }
    open::that(url)?;
    Ok(false)
}

#[cfg(target_os = "linux")]
fn context(cancel: &AtomicBool) -> Result<u64> {
    access::confirmation_context(cancel)
}
#[cfg(not(target_os = "linux"))]
fn context(_: &AtomicBool) -> Result<u64> {
    anyhow::bail!("当前平台无法复核，请使用手动工作台")
}

impl Conversation {
    pub fn new(english: bool) -> Self {
        Self {
            english,
            ..Self::default()
        }
    }
    pub fn handle(
        &mut self,
        raw: &str,
        received: Instant,
        plugins: &[Plugin],
        desktop: &Desktop,
        cancel: &AtomicBool,
    ) -> Result<Feedback> {
        let t = control::clean(raw);
        check(cancel)?;
        if control::stop(t) {
            self.pending = None;
            return Ok(Feedback::Quiet);
        }
        if t.starts_with("确认")
            || english::after(t, "confirm").is_some()
            || t.eq_ignore_ascii_case("confirm")
        {
            let Some(p) = self.pending.take() else {
                return Ok(Feedback::Quiet);
            };
            ensure!(
                received >= p.time
                    && p.time.elapsed() < Duration::from_secs(15)
                    && p.risk
                        .accepts(raw.trim().trim_end_matches(['。', '！', '.', '!'])),
                "确认口令不匹配或已过期，已取消"
            );
            ensure!(context(cancel)? == p.context, "目标已改变，已取消");
            return self.execute(p.step, desktop, cancel);
        }
        self.pending = None;
        let lc = t.to_ascii_lowercase();
        let negated = lc.split_whitespace().any(|w| {
            matches!(
                w,
                "not" | "don't" | "never" | "dont" | "cannot" | "can't" | "without" | "except"
            )
        });
        if !voxwing_core::valid_text(t, 200)
            || (negated
                && english::after(t, "type").is_none()
                && english::after(t, "search").is_none())
            || t.contains("不要")
            || t.starts_with('别')
            || t.starts_with("不用")
            || t.starts_with("不想")
        {
            return Ok(Feedback::Quiet);
        }
        #[cfg(target_os = "linux")]
        if !self.choices.is_empty() {
            let choices = std::mem::take(&mut self.choices);
            if let Some(index) = control::ordinal(t) {
                let target = choices.get(index).context("没有这个选项")?.clone();
                return self.review(Step::Control(target), desktop, cancel);
            }
        }
        // Use only installed system launchers, never a command supplied by speech.
        #[cfg(target_os = "linux")]
        if let Some(app) = application(t) {
            check(cancel)?;
            let path = std::path::Path::new("/usr/share/applications").join(app);
            ensure!(path.is_file(), "这台电脑没有安装此应用");
            let status = std::process::Command::new("gio")
                .arg("launch")
                .arg(path)
                .status()?;
            ensure!(status.success(), "应用未能启动");
            self.last_open = None;
            return Ok(Feedback::Done);
        }
        // A site+query can go straight to its canonical search results URL.
        if let Some(url) = control::webpage(t) {
            if url.contains('?') {
                self.last_search = Some(url.clone());
            }
            return self.review(
                Step::Local(Plan::new("浏览器", vec![Action::Open { url }])?),
                desktop,
                cancel,
            );
        }
        if matches!(
            lc.as_str(),
            "回到搜索结果"
                | "刚才的搜索"
                | "打开刚才的搜索结果"
                | "back to results"
                | "back to search results"
        ) && let Some(url) = self.last_search.clone()
        {
            return self.review(
                Step::Local(Plan::new("浏览器", vec![Action::Open { url }])?),
                desktop,
                cancel,
            );
        }
        if let Some((first, rest)) = t.split_once("然后")
            && !first.starts_with("输入")
            && !rest.contains("然后")
            && let Some(url) = control::webpage(first)
        {
            self.review(
                Step::Local(Plan::new("浏览器", vec![Action::Open { url }])?),
                desktop,
                cancel,
            )?;
            return self.route(rest.trim_matches('，'), plugins, desktop, cancel);
        }
        self.route(t, plugins, desktop, cancel)
    }
    #[cfg(target_os = "linux")]
    fn front(&mut self, cancel: &AtomicBool) -> Result<access::View> {
        let opening = self.last_open.take();
        // Give Chrome a chance to create the next tab before scanning.
        if let Some((start, _)) = opening {
            thread::sleep(Duration::from_millis(450).saturating_sub(start.elapsed()));
            check(cancel)?;
        }
        loop {
            let view = access::observe(cancel);
            let Some((started, own)) = opening else {
                return view;
            };
            if view
                .as_ref()
                .is_ok_and(|v| v.browser && (!own || v.dedicated) && !v.targets.is_empty())
            {
                return view;
            }
            ensure!(
                started.elapsed() < Duration::from_secs(9),
                "网页尚未就绪或不在前台，请切回网页再试"
            );
            check(cancel)?;
            thread::sleep(Duration::from_millis(200));
        }
    }

    fn route(
        &mut self,
        t: &str,
        plugins: &[Plugin],
        desktop: &Desktop,
        cancel: &AtomicBool,
    ) -> Result<Feedback> {
        if let Some(plan) = local(t, plugins)? {
            if plan.answer() {
                return Ok(Feedback::Ask(plan.summary()));
            }
            #[cfg(target_os = "linux")]
            if self.last_open.is_some_and(|(_, dedicated)| dedicated)
                && !matches!(plan.actions(), [Action::Open { .. }])
            {
                let v = self.front(cancel)?;
                ensure!(!v.password, "请手动完成登录");
            }
            return self.review(Step::Local(plan), desktop, cancel);
        }
        #[cfg(target_os = "linux")]
        {
            if (t.starts_with("打开") && (t.ends_with("网站") || t.ends_with("网页")))
                || t.contains("://")
            {
                bail!("不认识这个网址，请说站点名称或搜索词")
            }
            let phrase = control::select_phrase(t);
            let ordinal = control::ordinal(t);
            let implicit = english::implicit(t)
                || [
                    "我想",
                    "我要",
                    "放首",
                    "听首",
                    "找一下",
                    "看看",
                    "帮忙",
                    "播放",
                    "切换",
                    "能不能",
                    "帮我",
                    "给我",
                    "放个",
                    "听歌",
                    "继续播放",
                    "播放音乐",
                    "来首",
                    "看一下",
                    "发给",
                    "发送",
                    "删除",
                    "支付",
                ]
                .iter()
                .any(|p| t.starts_with(p));
            if phrase.is_none() && !implicit && ordinal.is_none() {
                return Ok(Feedback::Quiet);
            }
            let v = self.front(cancel)?;
            ensure!(!v.password, "请手动完成登录");
            let targets = v.targets;
            ensure!(
                !targets.is_empty(),
                "当前页面没有可读控件，请用「打开网页」进入语音浏览器"
            );
            if let Some(n) = ordinal {
                let links = targets
                    .iter()
                    .filter(|a| a.link() && !a.label.contains("广告"))
                    .collect::<Vec<_>>();
                let headlines = links
                    .iter()
                    .copied()
                    .filter(|a| a.headline)
                    .collect::<Vec<_>>();
                if self.last_search.is_some()
                    || t.contains("结果")
                    || t.to_ascii_lowercase().contains("result")
                {
                    ensure!(!headlines.is_empty(), "无法确定搜索结果的顺序，请说出标题");
                }
                let pick = if !headlines.is_empty() {
                    headlines.get(n).copied()
                } else if links.is_empty() {
                    targets.get(n)
                } else {
                    links.get(n).copied()
                };
                let target = pick.context("没有找到对应的项目")?.clone();
                return self.review(Step::Control(target), desktop, cancel);
            }
            let term = phrase.unwrap_or(t).to_lowercase();
            if term.is_empty() {
                return Ok(Feedback::Quiet);
            }
            let mut found = targets
                .iter()
                .filter(|x| x.label.to_lowercase() == term)
                .cloned()
                .collect::<Vec<_>>();
            if found.is_empty()
                && matches!(
                    term.as_str(),
                    "搜索框"
                        | "搜索栏"
                        | "输入框"
                        | "搜索输入框"
                        | "search field"
                        | "search box"
                        | "search bar"
                        | "input field"
                )
            {
                found = targets
                    .iter()
                    .filter(|x| {
                        x.input
                            && (matches!(term.as_str(), "输入框" | "input field")
                                || x.label.contains("搜")
                                || x.label.to_ascii_lowercase().contains("search"))
                    })
                    .cloned()
                    .collect();
                if found.is_empty() && targets.iter().filter(|x| x.input).count() == 1 {
                    found = targets.iter().filter(|x| x.input).cloned().collect();
                }
            }
            if found.is_empty() && term.chars().count() >= 2 && !implicit {
                found = targets
                    .iter()
                    .filter(|x| x.label.to_lowercase().contains(&term))
                    .cloned()
                    .collect();
            }
            // Sensitive phrases can only refer to an explicitly named target.
            if found.is_empty() && control::risk(t).is_some() {
                bail!("未找到匹配的操作，请说出按钮名称");
            }
            if found.is_empty() {
                // Never let unrelated speech select an arbitrary key or a URL.
                let pool: Vec<_> = targets
                    .iter()
                    .filter(|x| !x.input && control::risk(&x.label).is_none())
                    .take(18)
                    .collect();
                if pool.is_empty() {
                    return Ok(Feedback::Quiet);
                }
                let mut list = Vec::new();
                for item in pool {
                    if !list.contains(&item.label) {
                        list.push(item.label.clone());
                    }
                }
                let Some(i) = crate::decision::select(t, &list, cancel)? else {
                    return Ok(Feedback::Ask(
                        if self.english {
                            "No matching control. Try its exact name."
                        } else {
                            "没找到对应控件，请说出更具体的名称"
                        }
                        .into(),
                    ));
                };

                found = targets
                    .iter()
                    .filter(|x| x.label == list[i])
                    .cloned()
                    .collect();
            }
            if found.len() > 1 {
                found.truncate(5);
                let options = found
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        format!("{} {}", i + 1, c.label.chars().take(14).collect::<String>())
                    })
                    .collect::<Vec<_>>()
                    .join("，");
                self.choices = found;
                if self.english {
                    return Ok(Feedback::Ask(format!(
                        "Which one? {options}. Say “the first one” or another number."
                    )));
                }
                return Ok(Feedback::Ask(format!(
                    "要点哪一个？{options}。请说「第一个」等。"
                )));
            }
            let selected = found.pop().unwrap();
            if control::risk(t).is_some() && control::risk(t) != control::risk(&selected.label) {
                bail!("目标与操作不符，已停止")
            }
            self.review(Step::Control(selected), desktop, cancel)
        }
        #[cfg(not(target_os = "linux"))]
        Ok(Feedback::Quiet)
    }
    fn review(&mut self, step: Step, desktop: &Desktop, cancel: &AtomicBool) -> Result<Feedback> {
        check(cancel)?;
        let (risk, label) = match &step {
            #[cfg(target_os = "linux")]
            Step::Control(t) => (control::risk(&t.label), t.label.clone()),
            Step::Local(plan) => {
                let mut risk = None;
                for a in plan.actions() {
                    match a {
                        Action::Open { url } if plan.source != "浏览器" => {
                            risk = Some(control::risk(url).unwrap_or(Risk::Submit));
                            break;
                        }
                        Action::Pointer { .. } | Action::Key { .. }
                            if matches!(a, Action::Pointer { .. })
                                || matches!(a,Action::Key{key} if matches!(key.as_str(),"enter"|"space"|"backspace")) =>
                        {
                            #[cfg(target_os = "linux")]
                            {
                                let v = access::observe(cancel)
                                    .context("无法判断控件用途，请说出按钮名称")?;
                                ensure!(!v.password, "密码输入框请手动操作");
                                let pointer = matches!(a, Action::Pointer { .. });
                                if pointer {
                                    ensure!(!v.targets.is_empty(), "看不到当前控件，请说出目标名称")
                                }
                                if let Some(r) = v
                                    .targets
                                    .iter()
                                    .filter(|t| pointer || t.focused)
                                    .find_map(|t| control::risk(&t.label))
                                {
                                    if pointer {
                                        bail!("页面含敏感操作，请直接说出要点击的控件名称")
                                    }
                                    risk = Some(r);
                                } else if matches!(a,Action::Key{key} if key=="enter"||key=="space")
                                    && !v.targets.iter().any(|t| {
                                        t.focused
                                            && (t.link()
                                                || t.label.contains("搜索")
                                                || t.label.to_ascii_lowercase().contains("search"))
                                    })
                                {
                                    risk = Some(Risk::Submit)
                                }
                            }
                            #[cfg(not(target_os = "linux"))]
                            {
                                risk = Some(Risk::Submit);
                            }
                        }
                        Action::Type { .. } =>
                        {
                            #[cfg(target_os = "linux")]
                            if let Ok(v) = access::observe(cancel) {
                                ensure!(!v.password, "请勿向密码框语音输入");
                            }
                        }
                        _ => {}
                    }
                }
                (risk, plan.display(self.english))
            }
        };
        if let Some(risk) = risk {
            ensure!(risk != Risk::Protected, "账号、权限或身份验证需本人操作");
            let ctx = context(cancel)?;
            self.pending = Some(Pending {
                step,
                risk,
                time: Instant::now(),
                context: ctx,
            });
            if self.english {
                let title = label.chars().take(100).collect::<String>();
                return Ok(Feedback::Confirm(format!(
                    "“{title}” needs confirmation. Say “{}” or “cancel that” within 15 seconds.",
                    risk.english_confirmation()
                )));
            }
            return Ok(Feedback::Confirm(format!(
                "「{}」需要单独确认。15 秒内说「确认{}」或「取消」",
                label.chars().take(100).collect::<String>(),
                risk.verb()
            )));
        }
        self.execute(step, desktop, cancel)
    }
    fn execute(&mut self, step: Step, desktop: &Desktop, cancel: &AtomicBool) -> Result<Feedback> {
        check(cancel)?;
        match step {
            Step::Local(plan) => {
                if let [Action::Open { url }] = plan.actions() {
                    let own = browser(url)?;
                    self.last_open = Some((Instant::now(), own));
                } else {
                    desktop.execute(&plan, None, cancel)?;
                }
            }
            #[cfg(target_os = "linux")]
            Step::Control(t) => access::activate(&t, cancel)?,
        }
        Ok(Feedback::Done)
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "Requires an isolated GNOME desktop and the local test page"]
fn isolated_browser() -> Result<()> {
    ensure!(
        std::env::var("WAYLAND_DISPLAY").as_deref() == Ok("wayland-v3")
            && std::env::var("DBUS_SESSION_BUS_ADDRESS")?.starts_with("unix:path=/tmp/"),
        "requires private fixture session"
    );
    let cancel = AtomicBool::new(false);
    let desktop = Desktop {
        native: true,
        remote: None,
    };
    let mut c = Conversation::default();
    let view = access::observe(&cancel)?;
    ensure!(
        view.targets.iter().any(|t| t.label == "播放音乐")
            && view.targets.iter().any(|t| t.label == "删除记录"),
        "fixture missing"
    );
    let mut say = |s: &str| c.handle(s, Instant::now(), &[], &desktop, &cancel);
    for command in [
        "点击搜索框",
        "我想听歌",
        "我要看看买过的东西",
        "点击个人设置",
    ] {
        let f = say(command)?;
        println!("{command} -> {f:?}");
        assert!(matches!(f, Feedback::Done));
        thread::sleep(Duration::from_millis(150));
    }
    for command in ["点击发送消息", "点击删除记录", "点击支付订单"] {
        let f = say(command)?;
        println!("{command} -> {f:?}");
        assert!(matches!(f, Feedback::Confirm(_)));
        assert!(say("确认操作").is_err());
        assert!(matches!(say("确认支付")?, Feedback::Quiet));
    }
    assert!(matches!(say("点击发送消息")?, Feedback::Confirm(_)));
    assert!(matches!(say("取消")?, Feedback::Quiet));
    assert!(matches!(say("确认发送")?, Feedback::Quiet));
    assert!(matches!(say("点击发送消息")?, Feedback::Confirm(_)));
    // The new focus invalidates the action even if the button remains present.
    let changed = access::observe(&cancel)?
        .targets
        .into_iter()
        .find(|x| x.input)
        .unwrap();
    access::activate(&changed, &cancel)?;
    thread::sleep(Duration::from_millis(120));
    assert!(say("确认发送").is_err());
    assert!(matches!(say("点击发送消息")?, Feedback::Confirm(_)));
    assert!(matches!(say("确认发送")?, Feedback::Done));
    thread::sleep(Duration::from_millis(150));
    assert!(matches!(say("确认发送")?, Feedback::Quiet));
    assert!(matches!(say("打开第二条")?, Feedback::Done));
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn only_known_launchers() {
    assert_eq!(
        application("打开计算器"),
        Some("org.gnome.Calculator.desktop")
    );
    assert_eq!(application("打开计算器 --help"), None);
    assert_eq!(application("打开终端"), None);
    assert_eq!(
        application("Open the calculator"),
        application("打开计算器")
    );
    assert_eq!(application("open calculator --help"), None);
}
