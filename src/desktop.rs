use crate::screen::{Frame, pixel};
use anyhow::{Result, bail, ensure};
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::Duration,
};
use voxwing_core::{Action, Plan};

pub fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland"))
}
#[derive(Clone, Default)]
pub struct Desktop {
    #[cfg(target_os = "linux")]
    pub native: bool,
    #[cfg(target_os = "linux")]
    pub remote: Option<std::sync::Arc<crate::wayland::Remote>>,
}

impl Desktop {
    pub fn available(&self) -> bool {
        #[cfg(target_os = "linux")]
        if wayland() {
            return self.native || self.remote.as_ref().is_some_and(|r| r.live());
        }
        true
    }

    pub fn screen_control(&self) -> bool {
        #[cfg(target_os = "linux")]
        if wayland() {
            return self.remote.as_ref().is_some_and(|r| r.screen());
        }
        true
    }
    pub fn capture(&self) -> Result<Frame> {
        #[cfg(target_os = "linux")]
        if let Some(r) = self.remote.as_ref().filter(|r| r.screen()) {
            return Frame::from_image(r.capture()?);
        }
        Frame::take()
    }
    fn device(&self) -> Result<Device> {
        #[cfg(target_os = "linux")]
        if wayland() {
            if self.native {
                return Ok(Device::Mutter(crate::wayland::Mutter::start()?));
            }
            return self
                .remote
                .clone()
                .map(Device::Portal)
                .ok_or_else(|| anyhow::anyhow!("请先在设置里授权 Wayland 键鼠操作"));
        }
        Ok(Device::Native(Box::new(Enigo::new(&Settings::default())?)))
    }

    pub fn execute(
        &self,
        plan: &Plan,
        expected: Option<&Frame>,
        cancel: &AtomicBool,
    ) -> Result<()> {
        #[cfg(target_os = "linux")]
        if wayland() {
            crate::wayland::ensure_unlocked()?;
        }
        if let [Action::Open { url }] = plan.actions() {
            ensure!(!cancel.load(Ordering::Acquire), "已停止");
            open::that(url)?;
            return Ok(());
        }
        if let Some(reference) = expected {
            let target = match plan.actions()[0] {
                Action::Click { x, y } => Some((x, y)),
                _ => None,
            };
            ensure!(self.screen_control(), "桌面共享授权已失效");
            reference.check(&self.capture()?, target)?;
        }
        let mut io = self.device()?;
        for (i, action) in plan.actions().iter().enumerate() {
            if i > 0 {
                sleep(Duration::from_millis(160));
            }
            ensure!(!cancel.load(Ordering::Acquire), "已停止");
            match action {
                Action::Type { text } => io.text(text, cancel)?,
                Action::Key { key } => shortcut(&mut io, key)?,
                Action::Scroll { lines } => match &mut io {
                    Device::Native(e) => e.scroll(*lines, Axis::Vertical)?,
                    #[cfg(target_os = "linux")]
                    Device::Portal(s) => s.scroll(*lines)?,
                    #[cfg(target_os = "linux")]
                    Device::Mutter(s) => s.scroll(*lines)?,
                },
                Action::Move { dx, dy } => match &mut io {
                    Device::Native(e) => e.move_mouse(*dx, *dy, Coordinate::Rel)?,
                    #[cfg(target_os = "linux")]
                    Device::Portal(s) => s.motion(*dx, *dy)?,
                    #[cfg(target_os = "linux")]
                    Device::Mutter(s) => s.motion(*dx, *dy)?,
                },
                Action::Pointer { button } => {
                    use voxwing_core::Pointer;
                    io.click(*button == Pointer::Right)?;
                    if *button == Pointer::Double {
                        sleep(Duration::from_millis(80));
                        ensure!(!cancel.load(Ordering::Acquire), "已停止");
                        io.click(false)?;
                    }
                }
                Action::Click { x, y } => {
                    ensure!(expected.is_some(), "单击操作必须关联截图");
                    let e = match &mut io {
                        Device::Native(e) => e,
                        #[cfg(target_os = "linux")]
                        Device::Mutter(_) => bail!("按坐标点击需要单独共享屏幕"),
                        #[cfg(target_os = "linux")]
                        Device::Portal(s) => {
                            s.absolute(*x, *y)?;
                            sleep(Duration::from_millis(45));
                            ensure!(!cancel.load(Ordering::Acquire), "已停止");
                            s.click(false)?;
                            continue;
                        }
                    };
                    let (w, h) = e.main_display()?;
                    ensure!(w > 0 && h > 0, "无效的显示器");
                    let (x, y) = pixel((w as u32, h as u32), *x, *y);
                    e.move_mouse(x as i32, y as i32, Coordinate::Abs)?;
                    io.click(false)?;
                }
                _ => bail!("不支持的操作"),
            }
        }
        Ok(())
    }
}

enum Device {
    Native(Box<Enigo>),
    #[cfg(target_os = "linux")]
    Mutter(crate::wayland::Mutter),
    #[cfg(target_os = "linux")]
    Portal(std::sync::Arc<crate::wayland::Remote>),
}
impl Device {
    fn key(&mut self, key: Key, d: Direction) -> Result<()> {
        match self {
            Self::Native(e) => e.key(key, d)?,
            #[cfg(target_os = "linux")]
            Self::Portal(s) => match d {
                Direction::Press => s.key(key, true)?,
                Direction::Release => s.key(key, false)?,
                Direction::Click => {
                    s.key(key, true)?;
                    s.key(key, false)?;
                }
            },
            #[cfg(target_os = "linux")]
            Self::Mutter(s) => match d {
                Direction::Press => s.key(key, true)?,
                Direction::Release => s.key(key, false)?,
                Direction::Click => {
                    s.key(key, true)?;
                    s.key(key, false)?;
                }
            },
        }
        Ok(())
    }
    fn click(&mut self, right: bool) -> Result<()> {
        match self {
            Self::Native(e) => e.button(
                if right { Button::Right } else { Button::Left },
                Direction::Click,
            )?,
            #[cfg(target_os = "linux")]
            Self::Portal(s) => s.click(right)?,
            #[cfg(target_os = "linux")]
            Self::Mutter(s) => s.click(right)?,
        }
        Ok(())
    }
    fn text(&mut self, text: &str, cancel: &AtomicBool) -> Result<()> {
        let check = || -> Result<()> {
            ensure!(!cancel.load(Ordering::Acquire), "已停止");
            Ok(())
        };
        check()?;
        #[cfg(not(target_os = "linux"))]
        {
            let Self::Native(e) = self;
            e.text(text)?;
            Ok(())
        }
        #[cfg(target_os = "linux")]
        {
            if let Self::Mutter(s) = self {
                return s.paste(text, cancel);
            }
            // Use one paste for Unicode. Restore plain text only while we still own the value.
            let mut clip = arboard::Clipboard::new()?;
            let old = clip.get_text().ok();
            check()?;
            clip.set_text(text)?;
            sleep(Duration::from_millis(100));
            let result = check().and_then(|_| {
                ensure!(
                    clip.get_text()?.as_str() == text,
                    "剪贴板已改变，已停止粘贴"
                );
                shortcut(self, "paste")
            });
            sleep(Duration::from_millis(450));
            if let Some(old) = old
                && clip.get_text().is_ok_and(|s| s == text)
            {
                let _ = clip.set_text(old);
            }
            result
        }
    }
}
fn shortcut(io: &mut Device, name: &str) -> Result<()> {
    let cmd = if cfg!(target_os = "macos") {
        Key::Meta
    } else {
        Key::Control
    };
    let (mods, key): (Vec<Key>, Key) = match name {
        "back" => (vec![Key::Alt], Key::LeftArrow),
        "forward" => (vec![Key::Alt], Key::RightArrow),
        "next_tab" => (vec![Key::Control], Key::Tab),
        "prev_tab" => (vec![Key::Control, Key::Shift], Key::Tab),
        "page_up" => (vec![], Key::PageUp),
        "page_down" => (vec![], Key::PageDown),
        "home" => (vec![], Key::Home),
        "end" => (vec![], Key::End),
        "tab" => (vec![], Key::Tab),
        "enter" => (vec![], Key::Return),
        "backspace" => (vec![], Key::Backspace),
        "space" => (vec![], Key::Space),
        "left" => (vec![], Key::LeftArrow),
        "right" => (vec![], Key::RightArrow),
        "up" => (vec![], Key::UpArrow),
        "down" => (vec![], Key::DownArrow),
        "escape" => (vec![], Key::Escape),
        other => (
            vec![cmd],
            Key::Unicode(match other {
                "copy" => 'c',
                "paste" => 'v',
                "select_all" => 'a',
                "undo" => 'z',
                "find" => 'f',
                "new_tab" => 't',
                "reload" => 'r',
                "zoom_in" => '=',
                "zoom_out" => '-',
                _ => bail!("未知快捷键"),
            }),
        ),
    };
    let mut held = vec![];
    let result = (|| -> Result<()> {
        for modifier in mods {
            io.key(modifier, Direction::Press)?;
            held.push(modifier);
        }
        io.key(key, Direction::Click)?;
        Ok(())
    })();
    for m in held.into_iter().rev() {
        let _ = io.key(m, Direction::Release);
    }
    result
}

#[cfg(all(target_os = "linux", test))]
#[test]
#[ignore = "Interactive. Opens a native GTK test window on GNOME Wayland."]
fn wayland_window() -> Result<()> {
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    ensure!(wayland() && crate::wayland::gnome(), "需要 GNOME Wayland");
    let mut target = Command::new("python3")
        .arg("scripts/wayland_target.py")
        .env("GDK_BACKEND", "wayland")
        .stdout(Stdio::piped())
        .spawn()?;
    let desktop = Desktop {
        native: true,
        remote: None,
    };
    let mut events = BufReader::new(target.stdout.take().unwrap()).lines();
    let mut next = || {
        events
            .next()
            .transpose()?
            .ok_or_else(|| anyhow::anyhow!("测试窗口未获得焦点或指针不在窗口内，已停止"))
    };
    for (name, word) in [
        ("left", "左方向键"),
        ("text", "输入 声羽键盘"),
        ("move", "向右移动十"),
        ("scroll", "向下滚动"),
        ("click", "单击"),
    ] {
        if name == "text" && std::env::var("VOXWING_TEST_PASTE").as_deref() != Ok("1") {
            continue;
        }
        ensure!(next()? == format!("ready {name}"), "未收到测试窗口就绪事件");
        let plan = voxwing_core::local(word, &[])?.unwrap();
        desktop.execute(&plan, None, &AtomicBool::new(false))?;
        let actual = next()?;
        ensure!(actual == name, "未收到 {name} 回执");
        println!("GTK Wayland confirmed {actual}");
    }
    ensure!(next()? == "done" && target.wait()?.success(), "未完成自检");
    Ok(())
}
