//! Supervises the optional long-lived microphone worker. Only post-wake
//! transcripts leave the worker. Messages from replaced workers are ignored.
use super::*;
pub struct Session {
    tx: std::sync::mpsc::SyncSender<(String, std::time::Instant)>,
    cancel: Ticket,
}

impl App {
    #[cfg(target_os = "linux")]
    pub fn lock_changed(&self, locked: bool) {
        self.locked.set(locked);
        if locked {
            self.disarm();
            self.clear();
            self.ui.set_note(self.tr("锁屏期间语音已暂停").into());
        } else {
            self.ui.set_note("".into());
            self.command("arm");
        }
    }
    pub fn disarm(&self) {
        self.end_session();
        if let Some(mut c) = self.listener.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.ui.set_armed(false);
        self.ui.set_awake(false);
    }
    pub fn arm(&self) -> Result<()> {
        if self.locked.get()
            || !self.settings.borrow().wake_enabled
            || self.listener.borrow().is_some()
            || self.voice.borrow().is_some()
        {
            return Ok(());
        }
        ensure!(
            settings::ready(self.settings.borrow().lang()),
            "缺少本地语音组件"
        );
        let mut cmd = Command::new(settings::worker());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .args(["--lang", self.settings.borrow().lang(), "--wake"])
            .arg(self.settings.borrow().wake_word())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let id = child.id();
        let pipe = child.stdout.take().unwrap();
        let errors = child.stderr.take().unwrap();
        self.listener.replace(Some(child));
        thread::spawn(move || {
            let error = thread::spawn(move || {
                BufReader::new(errors)
                    .lines()
                    .map_while(Result::ok)
                    .last()
                    .unwrap_or_default()
            });
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                dispatch(move |app| {
                    if app.listening_to(id)
                        && let Err(e) = app.hear(&line)
                    {
                        app.ui.set_note(app.tr(&e.to_string()).into());
                    }
                });
            }
            let error = error.join().unwrap_or_default();
            dispatch(move |app| {
                if app.listening_to(id) {
                    app.disarm();
                    app.sync();
                    app.ui.set_note(
                        if app.ui.get_english() {
                            format!("Wake paused. Save settings to retry. {error}")
                        } else {
                            format!("语音唤醒已暂停，请保存设置重试。{error}")
                        }
                        .into(),
                    );
                    conversation::notify(app.tr("语音唤醒已暂停，请检查麦克风"));
                }
            })
        });
        Ok(())
    }
    fn listening_to(&self, id: u32) -> bool {
        self.listener
            .borrow()
            .as_ref()
            .is_some_and(|c| c.id() == id)
    }
    fn worker_msg(&self, s: &str) {
        if let Some(cmd) = self
            .listener
            .borrow_mut()
            .as_mut()
            .and_then(|child| child.stdin.as_mut())
        {
            let _ = writeln!(cmd, "{s}");
        }
    }
    pub fn end_session(&self) {
        if let Some(session) = self.session.take() {
            session.cancel.store(true, Ordering::Release);
        }
        self.worker_msg("reset");
        self.ui.set_awake(false);
        self.ui.set_heard("".into());
    }
    fn begin_session(&self) {
        if self.session.borrow().is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::sync_channel::<(String, std::time::Instant)>(3);
        let cancel = Arc::new(AtomicBool::new(false));
        self.session.replace(Some(Session {
            tx,
            cancel: cancel.clone(),
        }));
        let desktop = self.desktop.borrow().clone();
        let plugins = self.settings.borrow().plugins.clone();
        let english = self.settings.borrow().english;
        thread::spawn(move || {
            let mut brain = conversation::Conversation::new(english);
            while let Ok((body, received)) = rx.recv() {
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let result = brain.handle(&body, received, &plugins, &desktop, &cancel);
                deliver(&cancel, move |app| {
                    use conversation::Feedback::*;
                    match result {
                        Ok(Done) => {
                            app.worker_msg("next");
                            app.ui.set_note(app.tr("已执行 · 可以继续说").into());
                        }
                        Ok(Quiet) => {}
                        Ok(Confirm(text)) => {
                            app.worker_msg("confirm");
                            conversation::notify(&text);
                            app.ui.set_note(text.into());
                        }
                        Ok(Ask(text)) => {
                            app.worker_msg("next");
                            conversation::notify(&text);
                            app.ui.set_note(text.into());
                        }
                        Err(e) => {
                            app.ui.set_note(app.tr(&e.to_string()).into());
                            conversation::notify(app.tr(&e.to_string()));
                        }
                    }
                });
            }
        });
    }
    fn hear(&self, line: &str) -> Result<()> {
        if line == "armed" {
            self.ui.set_armed(true);
            return Ok(());
        }
        if line == "timeout" {
            self.end_session();
            return Ok(());
        }
        if let Some(body) = line.strip_prefix("command\t")
            && voxwing_core::control::stop(body)
        {
            self.end_session();
            return Ok(());
        }
        if self.locked.get() || self.ui.get_busy() || self.ui.get_authorizing() {
            return Ok(());
        }
        if line == "wake" {
            // A spoken command never shows or focuses the workbench.
            if self.ui.window().is_visible() {
                if self.ui.get_page() != 0 {
                    self.end_session();
                    return Ok(());
                }
                if self.has_tray {
                    self.ui.hide()?;
                }
            }
            self.clear();
            self.begin_session();
            self.ui.set_awake(true);
            self.ui.set_heard(self.tr("请说指令…").into());
            #[cfg(target_os = "linux")]
            if std::env::var_os("VOXWING_TEST_SILENT").is_none() {
                thread::spawn(|| {
                    let _ = Command::new("pw-play")
                        .args([
                            "--volume=0.12",
                            "/usr/share/sounds/freedesktop/stereo/audio-volume-change.oga",
                        ])
                        .stderr(Stdio::null())
                        .status();
                });
            }
        } else if self.ui.get_awake() {
            if let Some(body) = line.strip_prefix("partial\t") {
                self.ui.set_heard(body.into());
            } else if let Some(body) = line.strip_prefix("command\t") {
                self.ui.set_heard(body.into());
                if let Some(s) = self.session.borrow().as_ref()
                    && s.tx
                        .try_send((body.to_owned(), std::time::Instant::now()))
                        .is_err()
                {
                    self.ui.set_note(self.tr("正在操作，请稍后再说").into());
                }
            }
        }
        Ok(())
    }
    pub fn save_preferences(&self) -> Result<()> {
        let ui = &self.ui;
        let word = ui.get_word().trim().to_owned();
        let english = ui.get_english();
        ensure!(
            voxwing_core::control::phrases::valid_wake(&word, english),
            "{}",
            if english {
                "Use 4–48 letters and spaces, up to five words."
            } else {
                "请输入 2 至 10 个汉字作为唤醒词"
            }
        );
        if ui.get_wake_enabled() {
            ensure!(
                settings::ready(if english { "en" } else { "zh" }),
                "{}",
                if english {
                    "English model missing. Check the components folder."
                } else {
                    "缺少中文语音组件"
                }
            );
        }
        {
            let mut state = self.settings.borrow_mut();
            let old = (
                state.word.clone(),
                state.english_word.clone(),
                state.english,
                state.wake_enabled,
                state.native,
            );
            state.english = english;
            if english {
                state.english_word = word;
            } else {
                state.word = word;
            }
            state.wake_enabled = ui.get_wake_enabled();
            state.native = ui.get_native();
            if let Err(e) = state.save(ui.get_base().trim(), ui.get_model().trim()) {
                (
                    state.word,
                    state.english_word,
                    state.english,
                    state.wake_enabled,
                    state.native,
                ) = old;
                return Err(e);
            }
        }
        self.disarm();
        self.sync();
        self.arm()?;
        if ui.get_wake_enabled() {
            ui.set_page(0);
        }
        ui.set_note(self.tr("设置已保存").into());
        Ok(())
    }
    #[cfg(target_os = "linux")]
    pub fn remote_changed(&self) {
        let mut desktop = self.desktop.borrow_mut();
        if desktop.remote.as_ref().is_some_and(|r| !r.live()) {
            desktop.remote.take();
            drop(desktop);
            self.clear();
            self.sync();
            self.ui.set_note(self.tr("共享会话已结束").into());
        }
    }
    #[cfg(target_os = "linux")]
    pub fn request_remote(&self, screen: bool) {
        if self.ui.get_authorizing() {
            return;
        }
        self.ui.set_authorizing(true);
        self.ui
            .set_note(self.tr("请在系统窗口授权，取消不会更改现有设置").into());
        thread::spawn(move || {
            let result = wayland::Remote::connect(screen);
            dispatch(move |a| {
                a.ui.set_authorizing(false);
                match result {
                    Ok(remote) => {
                        if let Some(old) = a.desktop.borrow_mut().remote.replace(remote) {
                            old.close();
                        }
                        a.sync();
                        a.ui.set_note(a.tr("已连接，本次授权可随时断开").into());
                    }
                    Err(e) => a.ui.set_note(
                        if a.ui.get_english() {
                            format!("Access unavailable · {e:#}")
                        } else {
                            format!("授权未完成 · {e:#}")
                        }
                        .into(),
                    ),
                }
            });
        });
    }
}
