//! Local, VAD-gated Mandarin and English wake phrases. Suppress all transcripts before wake.
#[path = "../../common/phrases.rs"]
mod phrases;
use crate::Recognizer;
use anyhow::{Result, ensure};
use pinyin::ToPinyin;
use std::{collections::VecDeque, path::PathBuf};

const FRAME: usize = 320; // 20ms
const FOLLOW: u32 = 600;
const QUIET: u32 = 35;

fn same(a: char, b: char) -> bool {
    a == b || matches!((a.to_pinyin(),b.to_pinyin()),(Some(a),Some(b)) if a.plain()==b.plain())
}
fn strip_word<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    if word.is_ascii() {
        let mut tail = s;
        for expected in word.split_whitespace() {
            let i = tail
                .find(|c: char| c.is_whitespace() || ",.!?".contains(c))
                .unwrap_or(tail.len());
            let (heard, rest) = tail.split_at(i);
            if !(heard.eq_ignore_ascii_case(expected)
                || (expected.eq_ignore_ascii_case("hello")
                    && (heard.eq_ignore_ascii_case("hullo")
                        || heard.eq_ignore_ascii_case("hallo")))
                || (expected.eq_ignore_ascii_case("hey") && heard.eq_ignore_ascii_case("hay")))
            {
                return None;
            }
            tail = rest.trim_start_matches([',', ' ', '.', '!', '?']);
        }
        return Some(tail);
    }
    let mut chars = s.chars();
    for c in word.chars() {
        if !same(chars.next()?, c) {
            return None;
        }
    }
    Some(chars.as_str().trim_start_matches(['，', '。', '、', ' ']))
}
fn normalize(s: &str) -> &str {
    // Never rewrite free-form text, plugin arguments or spoken confirmations.
    for phrase in [
        "向下滚动",
        "向上滚动",
        "向下滑动",
        "向上滑动",
        "向左移动",
        "向右移动",
        "向上移动",
        "向下移动",
        "点击鼠标",
        "打开网页",
        "打开浏览器",
        "打开百度",
        "打开必应",
        "点一下",
        "点击搜索框",
        "下一页",
        "上一页",
        "返回上一页",
        "左方向键",
        "右方向键",
        "点第二个",
        "关闭语音控制",
        "取消操作",
        "新建标签页",
        "下一个标签页",
        "上一个标签页",
    ] {
        if strip_word(s, phrase) == Some("") {
            return phrase;
        }
    }
    s
}

pub struct Listener {
    word: String,
    runtime: PathBuf,
    model: PathBuf,
    engine: Option<Recognizer>,
    input: Vec<f32>,
    lead: VecDeque<[f32; FRAME]>,
    loud: u32,
    quiet: u32,
    age: u32,
    idle: u32,
    following: u32,
    fired: bool,
}
impl Listener {
    pub fn new(word: &str, runtime: PathBuf, model: PathBuf) -> Result<Self> {
        if word.is_ascii() {
            ensure!(
                phrases::valid_wake(word, true),
                "Use 4–48 letters and spaces, up to five English words"
            );
        } else {
            ensure!(
                phrases::valid_wake(word, false) && word.chars().all(|c| c.to_pinyin().is_some()),
                "唤醒词需要 2 到 10 个汉字"
            );
        }
        Ok(Self {
            word: word.to_owned(),
            runtime,
            model,
            engine: None,
            input: vec![],
            lead: VecDeque::with_capacity(17),
            loud: 0,
            quiet: 0,
            age: 0,
            idle: 0,
            following: 0,
            fired: false,
        })
    }
    // Only a completed action, clarification or another wake renews the lease.
    pub fn renew(&mut self, confirm: bool) {
        self.following = if confirm { 750 } else { FOLLOW };
    }
    pub fn reset(&mut self) {
        self.following = 0;
        self.fired = false;
    }
    pub fn push(&mut self, pcm: &[f32], mut send: impl FnMut(&str)) -> Result<()> {
        for &sample in pcm {
            self.input.push(sample);
            if self.input.len() == FRAME {
                let frame: [f32; FRAME] = self.input.as_slice().try_into().unwrap();
                self.input.clear();
                self.frame(frame, &mut send)?;
            }
        }
        Ok(())
    }
    fn frame(&mut self, frame: [f32; FRAME], send: &mut impl FnMut(&str)) -> Result<()> {
        let voiced = frame.iter().map(|x| x * x).sum::<f32>() > FRAME as f32 * 0.000056;
        self.loud = if voiced { self.loud + 1 } else { 0 };
        self.quiet = if voiced {
            0
        } else {
            self.quiet.saturating_add(1)
        };
        if self.age == 0 {
            if self.following > 0 {
                self.following -= 1;
                if self.following == 0 {
                    send("timeout");
                }
            }
            self.idle = self.idle.saturating_add(1);
            if self.idle == 750 && self.engine.is_some() {
                self.engine = None;
                // glibc can otherwise keep most of the released model in its
                // arenas until process exit. Trim only when the graph goes idle.
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                // SAFETY: malloc_trim is thread-safe and takes no pointers.
                unsafe {
                    libc::malloc_trim(0);
                }
            }
            self.lead.push_back(frame);
            if self.lead.len() > 16 {
                self.lead.pop_front();
            }
            if self.loud < 3 {
                return Ok(());
            }
            self.idle = 0;
            if self.engine.is_none() {
                self.engine = Some(Recognizer::open(&self.runtime, &self.model)?);
            }
            let r = self.engine.as_mut().unwrap();
            for b in self.lead.drain(..) {
                r.push(&b)?;
            }
            self.age = 1;
            return Ok(());
        }
        self.age += 1;
        let engine = self.engine.as_mut().unwrap();
        let partial = engine.push(&frame)?;
        let listening = self.fired || self.following > 0;
        let end = self.quiet >= QUIET || self.age >= if listening { 1000 } else { 300 };
        let text = if end {
            engine.end_segment()?
        } else if let Some(s) = partial {
            s
        } else {
            return Ok(());
        };
        self.decode(&text, end, send);
        if end {
            self.age = 0;
            self.loud = 0;
            self.quiet = 0;
            self.fired = false;
        }
        Ok(())
    }
    fn decode(&mut self, text: &str, end: bool, send: &mut impl FnMut(&str)) {
        let body = match strip_word(text, &self.word) {
            Some(body) => {
                if !self.fired && self.following == 0 {
                    send("wake")
                }
                self.fired = true;
                body
            }
            None if self.following > 0 => text,
            None if end && self.fired => {
                // A provisional prefix was corrected away by the final pass.
                send("timeout");
                return;
            }
            None => return,
        };
        if !end {
            if !body.is_empty() {
                send(&format!("partial\t{body}"))
            }
        } else if body.is_empty() {
            if self.fired {
                self.following = FOLLOW;
            }
        } else {
            if self.fired {
                self.renew(false);
            }
            let command = normalize(body);
            send(&format!("command\t{command}"));
            if phrases::stop_phrase(command) {
                self.reset();
                send("timeout");
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wake_validation() {
        for s in ["Hello computer", "Bright star", "Computer"] {
            assert!(phrases::valid_wake(s, true))
        }
        for s in [
            "",
            "hi",
            "a  b",
            "hello world!",
            "one two three four five six",
            "小羽小羽",
        ] {
            assert!(!phrases::valid_wake(s, true))
        }
        assert!(phrases::valid_wake("小羽小羽", false));
        assert!(!phrases::valid_wake("hello", false));
    }
    #[test]
    fn english_prefix_boundaries_and_cancellation() {
        assert_eq!(
            strip_word("Hello COMPUTER, open the browser", "hello computer"),
            Some("open the browser")
        );
        assert_eq!(strip_word("hello computers", "hello computer"), None);
        assert_eq!(strip_word("say hello computer", "hello computer"), None);
        assert_eq!(strip_word("hay computer", "hey computer"), Some(""));
        let mut listener = Listener::new("Hello Computer", "".into(), "".into()).unwrap();
        let mut out = vec![];
        for text in [
            "scroll up",
            "hello computer scroll down",
            "new tab",
            "cancel",
            "scroll up",
        ] {
            listener.decode(text, true, &mut |e| out.push(e.to_owned()));
            listener.fired = false;
        }
        assert_eq!(
            out,
            [
                "wake",
                "command\tscroll down",
                "command\tnew tab",
                "command\tcancel",
                "timeout"
            ]
        );
    }
    #[test]
    fn one_wake_and_stop() {
        let mut l = Listener::new("小羽小羽", "".into(), "".into()).unwrap();
        let mut v = Vec::new();
        for t in [
            "打开网页",
            "小雨小雨打开网页",
            "向下滚动",
            "下一页",
            "停下",
            "打开百度",
        ] {
            l.decode(t, true, &mut |s| v.push(s.to_owned()));
            l.fired = false;
        }
        assert_eq!(
            v,
            [
                "wake",
                "command\t打开网页",
                "command\t向下滚动",
                "command\t下一页",
                "command\t停下",
                "timeout"
            ]
        );
    }
    #[test]
    fn xiaoyu_continuous() {
        let mut l = Listener::new("小羽小羽", "".into(), "".into()).unwrap();
        let mut result = vec![];
        let mut out = |s: &str| result.push(s.to_owned());
        l.decode("窗外小雨小雨", true, &mut out);
        l.decode("小鱼正在游泳", true, &mut out);
        l.decode("小雨小雨", false, &mut out);
        l.decode("小于小于乡下滚东", true, &mut out);
        assert_eq!(result, ["wake", "command\t向下滚动"]);
        assert_eq!(normalize("取笑操作"), "取消操作");
        assert_eq!(normalize("认执行"), "认执行");
    }
    #[test]
    fn phonetics_match_only_prefix() {
        assert_eq!(strip_word("你好生与向下滚动", "你好声羽"), Some("向下滚动"));
        assert_eq!(strip_word("测试你好声羽", "你好声羽"), None);
        assert_eq!(normalize("乡下滚动"), "向下滚动");
        assert_eq!(normalize("输入乡下滚动"), "输入乡下滚动");
        assert_eq!(normalize("确认职行"), "确认职行");
    }
    #[test]
    fn only_emit_after_wake_and_expire() {
        let mut l = Listener::new("你好声羽", "".into(), "".into()).unwrap();
        let mut result = vec![];
        let mut out = |s: &str| result.push(s.to_owned());
        l.decode("今天开会", true, &mut out);
        l.decode("你好生育", true, &mut out);
        l.fired = false;
        l.decode("向下滚动", true, &mut out);
        l.decode("你好声羽", true, &mut out);
        l.fired = false;
        for _ in 0..FOLLOW {
            l.frame([0.; FRAME], &mut out).unwrap();
        }
        l.decode("确认执行", true, &mut out);
        assert_eq!(result, ["wake", "command\t向下滚动", "timeout"]);
    }
}
