//! Shared by the tray app and the standalone voice worker.
pub fn valid_wake(word: &str, english: bool) -> bool {
    if english {
        (4..=48).contains(&word.len())
            && word.split(' ').count() <= 5
            && word
                .split(' ')
                .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphabetic()))
    } else {
        (2..=10).contains(&word.chars().count()) && word.chars().all(|c| ('一'..='鿿').contains(&c))
    }
}

pub fn stop_phrase(text: &str) -> bool {
    matches!(
        text.to_ascii_lowercase().as_str(),
        "stop"
            | "stop listening"
            | "stop voice control"
            | "cancel"
            | "cancel that"
            | "never mind"
            | "never mind that"
            | "end session"
            | "go to sleep"
            | "停下"
            | "停止"
            | "停"
            | "别动"
            | "算了"
            | "先这样"
            | "结束"
            | "结束控制"
            | "关闭语音控制"
            | "退出控制"
            | "停止任务"
            | "取消操作"
            | "取消执行"
            | "取消"
            | "不要了"
            | "不用了"
            | "结束对话"
    )
}
