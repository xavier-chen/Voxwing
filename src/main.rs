#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
slint::include_modules!();
#[cfg(target_os = "linux")]
mod access;
mod art;
mod assistant;
mod conversation;
#[cfg(target_os = "linux")]
mod decision;
mod desktop;
mod host;
mod messages;
#[cfg(target_os = "linux")]
mod portal;
mod screen;
mod settings;
mod tray;
#[cfg(target_os = "linux")]
mod wayland;

use anyhow::{Context, Result, ensure};
use i_slint_backend_winit::WinitWindowAccessor;
use screen::Frame;
use settings::Settings;
use slint::{ComponentHandle, SharedString, VecModel};
use std::{
    cell::{OnceCell, RefCell},
    env,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use voxwing_core::{Plan, local, vision};

type Ticket = Arc<AtomicBool>;
thread_local! {static APP:OnceCell<App>=const{OnceCell::new()};}
fn with_app(f: impl FnOnce(&App)) {
    APP.with(|cell| {
        if let Some(app) = cell.get() {
            f(app)
        }
    })
}
fn dispatch(f: impl FnOnce(&App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with_app(f));
}
fn deliver(ticket: &Ticket, f: impl FnOnce(&App) + Send + 'static) {
    let id = ticket.clone();
    dispatch(move |app| {
        if !id.load(Ordering::Acquire) {
            f(app)
        }
    })
}

struct App {
    ui: Studio,
    has_tray: bool,
    shortcut: &'static str,
    settings: RefCell<Settings>,
    pending: RefCell<Option<(Plan, Option<Frame>)>>,
    history: RefCell<Vec<String>>,
    work: RefCell<Ticket>,
    voice: RefCell<Option<Child>>,
    listener: RefCell<Option<Child>>,
    locked: std::cell::Cell<bool>,
    session: RefCell<Option<assistant::Session>>,
    desktop: RefCell<desktop::Desktop>,
}

impl App {
    fn tr<'a>(&self, key: &'a str) -> &'a str {
        messages::text(self.ui.get_english(), key)
    }

    fn show(&self) {
        if self.ui.get_waves().size().width == 0 {
            self.ui.set_waves(art::waves());
        }
        if let Err(e) = self.ui.show() {
            eprintln!("{e}");
        }
        self.ui.window().with_winit_window(|w| {
            w.set_minimized(false);
            w.focus_window();
        });
    }
    fn sync(&self) {
        let state = self.settings.borrow();
        let ui = &self.ui;
        ui.set_base(state.base.clone().into());
        ui.set_english(state.english);
        ui.set_word(state.wake_word().into());
        ui.set_wake_enabled(state.wake_enabled);
        ui.set_native(state.native);
        ui.set_wayland(desktop::wayland());
        #[cfg(target_os = "linux")]
        {
            ui.set_gnome(desktop::wayland() && wayland::gnome());
            let mut d = self.desktop.borrow_mut();
            ui.set_connected(d.remote.as_ref().is_some_and(|r| r.live()));
            d.native = ui.get_gnome() && state.native && !ui.get_connected();
        }
        ui.set_read_only(!self.desktop.borrow().screen_control());
        ui.set_can_input(self.desktop.borrow().available());
        ui.set_model(state.model.clone().into());
        ui.set_destination(state.base.clone().into());
        let items = state
            .plugins
            .iter()
            .map(|p| Addon {
                name: if state.english {
                    format!("{}  /  “{}”", p.meta.name, p.meta.trigger)
                } else {
                    format!("{}     /     触发词「{}」", p.meta.name, p.meta.trigger)
                }
                .into(),
                details: format!("{}  /  {}", p.meta.about, p.meta.permissions.join(", ")).into(),
                enabled: p.enabled,
                example: format!("{} ", p.meta.trigger).into(),
            })
            .collect::<Vec<_>>();
        ui.set_addons(Rc::new(VecModel::from(items)).into());
        ui.set_ready(settings::ready(state.lang()));
        let speech = if ui.get_ready() {
            "本地语音就绪"
        } else {
            "缺少语音组件，文字指令仍可用"
        };
        let tray = if self.has_tray {
            "关闭窗口后保留托盘"
        } else {
            "未检测到托盘，关闭即退出"
        };
        ui.set_status(format!("{}    ·    {}", self.tr(speech), self.tr(tray)).into());
        ui.set_shortcut(self.tr(self.shortcut).into());
    }
    fn inform(&self, title: &str, details: impl ToString) {
        self.ui.set_message(self.tr(title).into());
        self.ui.set_details(self.tr(&details.to_string()).into());
    }
    fn stop(&self) {
        self.work.borrow().store(true, Ordering::Release);
        if let Some(mut child) = self.voice.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.ui.set_listening(false);
        self.ui.set_awake(false);
        self.ui.set_busy(false);
        self.ui.set_heard(SharedString::new());
    }
    fn clear(&self) {
        self.stop();

        self.pending.take();
        self.ui.set_pending(false);
        self.ui.set_target(slint::Image::default());
        self.ui.set_can_continue(false);
        self.ui.set_note("".into());
        self.inform("", "");
    }
    fn begin(&self) -> Ticket {
        self.clear();
        let ticket = Arc::new(AtomicBool::new(false));
        self.work.replace(ticket.clone());
        self.ui.set_busy(true);
        ticket
    }
    fn fail(&self, e: anyhow::Error) {
        self.clear();
        if self.ui.get_page() == 0 {
            self.inform("未执行", format!("{e:#}"));
        } else {
            self.ui.set_note(self.tr(&e.to_string()).into());
        }
        self.show();
    }
    fn preview(&self, plan: Plan, frame: Option<Frame>) {
        self.clear();
        if plan.answer() {
            self.inform(&plan.source, plan.display(self.ui.get_english()));
            return;
        }
        self.inform(
            &if self.ui.get_english() {
                format!(
                    "{} · Run in the previous window after confirmation",
                    self.tr(&plan.source)
                )
            } else {
                format!("{}   ·   确认后在前一个窗口执行", plan.source)
            },
            plan.display(self.ui.get_english()),
        );
        if !self.desktop.borrow().available()
            && !matches!(plan.actions(), [voxwing_core::Action::Open { .. }])
        {
            self.inform(
                "Wayland  ·  请在设置开启键鼠控制",
                plan.display(self.ui.get_english()),
            );
            return;
        }
        if let (Some(frame), [voxwing_core::Action::Click { x, y }]) = (&frame, plan.actions()) {
            self.ui.set_target(frame.detail(*x, *y));
        }
        self.pending.replace(Some((plan, frame)));
        self.ui.set_pending(true);
    }
    fn plan(&self, text: &str, more: bool, speech: bool) -> Result<()> {
        self.clear();
        if !more {
            self.history.borrow_mut().clear();
        }
        ensure!(
            voxwing_core::valid_text(text, 360),
            "请先输入一条指令，最多 360 个字符"
        );
        if !self.ui.get_screen() {
            match local(text, &self.settings.borrow().plugins)? {
                Some(plan) => self.preview(plan, None),
                None if speech => self.inform("听写完成   ·   可编辑或复制文字", text),
                None => self.inform(
                    "没有匹配的本地指令",
                    "试试「向下滚动」「全选」「输入 你好」，也可以切换到屏幕助手。",
                ),
            }
            return Ok(());
        }
        let desktop = self.desktop.borrow().clone();
        let goal = text.to_owned();
        let history = self.history.borrow().clone();
        let config = self.settings.borrow();
        let (base, model) = (config.base.clone(), config.model.clone());
        vision::endpoint(&base)?;
        let token = settings::token(&base);
        let ticket = self.begin();
        self.ui.hide()?;
        thread::spawn(move || {
            let result = (|| -> Result<_> {
                thread::sleep(Duration::from_millis(480));
                ensure!(!ticket.load(Ordering::Acquire), "已停止");
                let frame = desktop.capture()?;
                let jpeg = frame.jpeg()?;
                deliver(&ticket, |app| {
                    app.inform(
                        "屏幕助手正在分析",
                        "已截取一张画面。停止后会忽略返回的结果。",
                    );
                    app.show();
                });
                ensure!(!ticket.load(Ordering::Acquire), "已停止");
                let plan = vision::next(
                    &base,
                    &model,
                    token.as_deref(),
                    &goal,
                    &history,
                    &jpeg,
                    !desktop.screen_control(),
                )?;
                Ok((plan, frame))
            })();
            deliver(&ticket, move |app| match result {
                Ok((plan, frame)) => app.preview(plan, Some(frame)),
                Err(e) => app.fail(e),
            });
        });
        Ok(())
    }
    fn run(&self) -> Result<()> {
        let desktop = self.desktop.borrow().clone();
        let (plan, frame) = self.pending.take().context("请先生成操作预览")?;
        let ticket = self.begin();
        self.ui.hide()?;
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(600));
            let result = desktop.execute(&plan, frame.as_ref(), &ticket);
            deliver(&ticket, move |app| {
                app.clear();
                match result {
                    Ok(()) => {
                        if frame.is_some() {
                            let mut h = app.history.borrow_mut();
                            h.push(plan.display(app.ui.get_english()));
                            let more = h.len() < 8;
                            app.ui.set_can_continue(more);
                            app.inform(
                                "操作已发出",
                                if more {
                                    "点击「再看屏幕」发送新截图，检查结果或规划下一步。"
                                } else {
                                    "已达 8 轮上限。请检查应用中的结果。"
                                },
                            );
                        } else {
                            app.inform("操作已发出", plan.display(app.ui.get_english()));
                        }
                        app.show();
                    }
                    Err(e) => app.fail(e),
                }
            });
        });
        Ok(())
    }
    fn voice(&self) -> Result<()> {
        ensure!(!self.locked.get(), "锁屏状态下麦克风已暂停");
        if let Some(c) = self.voice.borrow_mut().as_mut() {
            if let Some(mut stdin) = c.stdin.take() {
                let _ = stdin.write_all(b"\n");
            }
            return Ok(());
        }
        if self.ui.get_busy() {
            return Ok(());
        }
        self.ui.set_page(0);
        self.show();
        ensure!(
            settings::ready(self.settings.borrow().lang()),
            "未找到语音引擎、动态库或中文模型。请在设置中检查组件目录。"
        );
        let ticket = self.begin();
        self.ui.set_prompt("".into());
        self.ui.set_listening(true);
        self.ui.set_heard(self.tr("正在打开麦克风…").into());
        self.inform(
            "麦克风  ·  最长 20 秒",
            "音频仅在本机处理。点击麦克风结束录音，点击停止丢弃录音。",
        );
        self.disarm();
        let mut cmd = Command::new(settings::worker());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .args(["--lang", self.settings.borrow().lang(), "--mic", "--stream"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let pipe = child.stdout.take().unwrap();
        let errors = child.stderr.take().unwrap();
        self.voice.replace(Some(child));
        thread::spawn(move || {
            let stderr = thread::spawn(move || {
                BufReader::new(errors)
                    .lines()
                    .map_while(Result::ok)
                    .last()
                    .unwrap_or_default()
            });
            let mut text = String::new();
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if line == "listening" {
                    deliver(&ticket, |a| a.ui.set_heard("".into()));
                } else if let Some(t) = line.strip_prefix("partial\t") {
                    let value = t.to_string();
                    deliver(&ticket, move |a| {
                        a.ui.set_heard(value.clone().into());
                        a.ui.set_prompt(value.into());
                    });
                } else if let Some(t) = line.strip_prefix("final\t") {
                    text = t.into();
                }
            }
            let error = stderr.join().unwrap_or_default();
            deliver(&ticket, move |app| {
                let ok = app
                    .voice
                    .take()
                    .and_then(|mut c| c.wait().ok())
                    .is_some_and(|s| s.success());
                app.clear();
                if let Err(e) = app.arm() {
                    app.ui.set_note(app.tr(&e.to_string()).into());
                }
                app.ui.set_prompt(text.clone().into());
                if !ok {
                    app.inform(
                        "无法录音",
                        if app.ui.get_english() {
                            format!("Check microphone permissions and voice components. {error}")
                        } else {
                            format!("请检查麦克风权限与语音组件。{error}")
                        },
                    );
                } else if text.is_empty() {
                    app.inform("没有听清", "请靠近麦克风再试一次。");
                } else if app.ui.get_screen() {
                    app.inform("转写完成", "检查文字后，点击「截屏并发送」继续。");
                } else if let Err(e) = app.plan(&text, false, true) {
                    app.fail(e);
                }
            });
        });
        Ok(())
    }
    fn command(&self, id: &str) {
        if let Err(e) = self.handle(id) {
            self.fail(e);
        }
    }
    fn handle(&self, id: &str) -> Result<()> {
        let ui = &self.ui;
        match id {
            "copied" => ui.set_note(self.tr("已请求复制文字，请在目标窗口粘贴").into()),
            "quit" | "shutdown" => {
                self.disarm();
                self.stop();
                if self.has_tray && id == "quit" {
                    std::process::exit(host::EXIT_HOST);
                }
                slint::quit_event_loop()?;
            }
            "hide" => {
                self.clear();
                if self.has_tray
                    && (self.settings.borrow().wake_enabled
                        || ui.get_connected()
                        || ui.get_authorizing())
                {
                    ui.hide()?;
                    ui.set_page(0);
                    self.arm()?;
                } else {
                    self.disarm();
                    slint::quit_event_loop()?;
                }
            }
            "minimize" => {
                ui.window().with_winit_window(|w| w.set_minimized(true));
            }
            "open" | "plugins" | "preferences" => {
                self.end_session();
                if !ui.get_busy() {
                    ui.set_page(if id == "plugins" {
                        1
                    } else if id == "preferences" {
                        2
                    } else {
                        0
                    });
                    self.clear();
                    self.sync();
                }
                self.show();
            }
            "language" => {
                self.end_session();
                if ui.get_page() != 2 {
                    self.clear();
                    self.sync();
                    ui.set_page(2);
                }
                let en = !ui.get_english();
                ui.set_english(en);
                let state = self.settings.borrow();
                ui.set_word(
                    if en {
                        state.english_word.clone()
                    } else {
                        state.word.clone()
                    }
                    .into(),
                );
                ui.set_note(
                    if en {
                        "Save to switch the interface and voice recognition to English."
                    } else {
                        "保存后切换为中文界面和普通话识别。"
                    }
                    .into(),
                );
            }
            "tab" => {
                self.end_session();
                self.clear();
                self.sync();
            }
            "cancel" => {
                self.end_session();
                let was = ui.get_busy();
                self.clear();
                ui.set_prompt("".into());
                self.arm()?;
                if was {
                    self.show();
                }
            }
            "edit" | "reset" => self.clear(),
            "voice" => self.voice()?,
            "disable-wake" => {
                self.disarm();
                let mut s = self.settings.borrow_mut();
                s.wake_enabled = false;
                let (base, model) = (s.base.clone(), s.model.clone());
                s.save(&base, &model)?;
                drop(s);
                self.sync();
                ui.set_note(self.tr("语音唤醒已关闭").into());
            }
            #[cfg(target_os = "linux")]
            "grant" | "share" => self.request_remote(id == "share"),
            #[cfg(target_os = "linux")]
            "disconnect" => {
                if let Some(remote) = self.desktop.borrow_mut().remote.take() {
                    remote.close();
                }
                self.sync();
            }
            "arm" => self.arm()?,
            "plan" | "continue" => {
                if !ui.get_busy() {
                    self.plan(ui.get_prompt().trim(), id == "continue", false)?;
                }
            }
            "run" => self.run()?,
            "folder" => open::that(&self.settings.borrow().folder)?,
            "models" => open::that(settings::root())?,
            "save" => self.save_preferences()?,
            "new" | "reload" => {
                let mut settings = self.settings.borrow_mut();
                let message = if id == "new" {
                    let file = settings.scaffold()?;
                    if ui.get_english() {
                        format!(
                            "Created {}. Edit, refresh and enable it.",
                            file.file_name().unwrap().to_string_lossy()
                        )
                    } else {
                        format!(
                            "已创建 {}，编辑后刷新并启用",
                            file.file_name().unwrap().to_string_lossy()
                        )
                    }
                } else {
                    "插件列表已刷新".to_string()
                };
                settings.reload()?;
                if id == "new" {
                    open::that(&settings.folder)?;
                }
                drop(settings);
                self.sync();
                ui.set_note(self.tr(&message).into());
            }
            _ => {}
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let arg = args.next().unwrap_or_default();
    #[cfg(target_os = "linux")]
    if arg == "--choose" {
        let request = args.next().context("缺少意图")?;
        let choices: Vec<_> = args.collect();
        let choice = decision::select(&request, &choices, &AtomicBool::new(false))?;
        println!("{}", choice.map_or("无匹配", |n| choices[n].as_str()));
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if arg == "--controls" {
        let v = access::observe(&AtomicBool::new(false))?;
        println!(
            "{} visible controls, browser {}",
            v.targets.len(),
            v.browser
        );
        for (i, t) in v.targets.iter().enumerate() {
            println!("{} {} {}", i + 1, t.kind(), t.label);
        }
        return Ok(());
    }
    if arg == "--help" || arg == "-h" {
        println!(
            "声羽 · Voxwing\nvoxwing [--tray]\nvoxwing plan <command>\nvoxwing plugins\nvoxwing new\nvoxwing-voice <wav | --mic | --pcm> [--stream]"
        );
        return Ok(());
    }
    if arg == "--panel" {
        return panel(true, args.next().as_deref() == Some("keys"));
    }
    match arg.as_str() {
        "plugins" => {
            for p in Settings::load()?.plugins {
                println!(
                    "{}  {}  {}",
                    if p.enabled { "+" } else { "-" },
                    p.id,
                    p.meta.trigger
                )
            }
            return Ok(());
        }
        "new" => {
            println!("{}", Settings::load()?.scaffold()?.display());
            return Ok(());
        }
        "plan" => {
            let p = local(
                &args.collect::<Vec<_>>().join(" "),
                &Settings::load()?.plugins,
            )?
            .context("没有匹配的本地指令")?;
            println!("{}", serde_json::to_string_pretty(&p)?);
            return Ok(());
        }
        "" | "--tray" => {}
        _ => anyhow::bail!("使用 voxwing --help 查看命令"),
    }
    let dir = Settings::directory()?;
    std::fs::create_dir_all(&dir)?;
    let lock = std::fs::File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("app.lock"))?;
    lock.try_lock().context("声羽已运行，请从托盘打开")?;

    host::run(arg == "--tray" || Settings::load().is_ok_and(|s| s.wake_enabled))
}

fn init_panel(has_tray: bool, hotkey: bool) -> Result<()> {
    let state = Settings::load()?;
    let ui = Studio::new()?;

    let shortcut = if desktop::wayland() {
        "Wayland  ·  在设置里开启语音唤醒"
    } else if !hotkey {
        "快捷键不可用，请点击麦克风"
    } else if cfg!(target_os = "macos") {
        "或按  ⌘  +  Shift  +  Space"
    } else {
        "或按  Ctrl  +  Alt  +  Space"
    };

    ui.on_command(|id| with_app(|app| app.command(id.as_str())));
    ui.on_toggle(|i| {
        with_app(|app| {
            let result = app.settings.borrow_mut().toggle(i as usize);
            if let Err(e) = result {
                app.fail(e);
            } else {
                app.sync();
                app.ui.set_note(app.tr("插件偏好已保存").into());
            }
        })
    });
    ui.window().on_close_requested(|| {
        with_app(|app| app.command("hide"));
        slint::CloseRequestResponse::KeepWindowShown
    });
    let app = App {
        ui,
        has_tray,
        shortcut,
        settings: RefCell::new(state),
        pending: RefCell::default(),
        history: RefCell::default(),
        voice: RefCell::default(),
        desktop: RefCell::default(),
        listener: RefCell::default(),
        locked: std::cell::Cell::new(false),
        session: RefCell::default(),
        work: RefCell::default(),
    };
    app.sync();
    APP.with(|cell| {
        let _ = cell.set(app);
    });
    #[cfg(target_os = "linux")]
    if desktop::wayland() && wayland::gnome() {
        with_app(|app| app.locked.set(true));
        wayland::watch_lock();
    }
    with_app(|app| app.command("arm"));
    if has_tray {
        thread::spawn(|| {
            for cmd in std::io::stdin().lock().lines().map_while(Result::ok) {
                if matches!(
                    cmd.as_str(),
                    "open"
                        | "voice"
                        | "plugins"
                        | "cancel"
                        | "preferences"
                        | "arm"
                        | "disable-wake"
                ) {
                    dispatch(move |a| a.command(&cmd));
                }
            }
            dispatch(|a| a.command("shutdown"));
        });
    } else {
        with_app(App::show);
    }
    Ok(())
}

fn panel(has_tray: bool, hotkey: bool) -> Result<()> {
    init_panel(has_tray, hotkey)?;
    slint::run_event_loop_until_quit()?;
    with_app(|a| a.stop());
    Ok(())
}
