//! Bounded local Laya decisions. Only the host has an input driver.
//! Candidate text is untrusted data. The model cannot construct commands or URLs.
use anyhow::{Context, Result, ensure};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

fn safe_label(x: &str) -> String {
    x.chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '|' | '\u{2028}' | '\u{2029}'))
        .take(42)
        .collect()
}
pub fn select(request: &str, labels: &[String], cancel: &AtomicBool) -> Result<Option<usize>> {
    ensure!((1..=18).contains(&labels.len()), "没有可用选项");
    let goal = safe_label(request);
    let candidates = labels.iter().map(|s| safe_label(s)).collect::<Vec<_>>();
    if goal.is_empty() || candidates.iter().any(String::is_empty) {
        return Ok(None);
    }
    if std::env::var("VOXWING_DECISION").as_deref() == Ok("jev") {
        return voxwing_core::jev::select(&goal, &candidates);
    }
    let dir = std::env::var_os("VOXWING_DECISION_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::settings::root().join("decision"));
    let helper = dir
        .parent()
        .context("决策路径无效")?
        .join("voxwing-decision");
    let prompt = serde_json::to_vec(&(goal, candidates))?;
    let started = Instant::now();
    let mut child = Command::new(helper)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("本地模型启动失败")?;
    let send = child.stdin.take().unwrap().write_all(&prompt);
    loop {
        if send.is_err()
            || cancel.load(Ordering::Acquire)
            || started.elapsed() > Duration::from_secs(12)
        {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("本地模型已停止或超时")
        }
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "本地模型不可用");
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let mut answer = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .take(128)
        .read_to_string(&mut answer)?;
    let index: Option<usize> = serde_json::from_str(answer.trim()).context("决策结果无效")?;
    ensure!(index.is_none_or(|i| i < labels.len()), "模型选项越界");
    Ok(index)
}
