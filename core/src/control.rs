//! Speech policy is independent of the LLM and of the input driver.
use crate::english;
use url::Url;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Risk {
    Send,
    Delete,
    Pay,
    Submit,
    Protected,
}
impl Risk {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Send => "发送",
            Self::Delete => "删除",
            Self::Pay => "支付",
            Self::Submit => "提交",
            Self::Protected => "手动操作",
        }
    }
    pub fn english_confirmation(self) -> &'static str {
        match self {
            Self::Send => "confirm sending",
            Self::Delete => "confirm removal",
            Self::Pay => "confirm payment",
            Self::Submit => "confirm submit",
            Self::Protected => "",
        }
    }
    pub fn accepts(self, text: &str) -> bool {
        self != Self::Protected
            && (text == format!("确认{}", self.verb())
                || text.eq_ignore_ascii_case(self.english_confirmation())
                || (self == Self::Send && text.eq_ignore_ascii_case("confirm send"))
                || (self == Self::Delete && text.eq_ignore_ascii_case("confirm delete"))
                || (self == Self::Pay && text.eq_ignore_ascii_case("confirm pay")))
    }
}
pub fn risk(text: &str) -> Option<Risk> {
    let text = text.to_lowercase().split_whitespace().collect::<String>();
    for (r, terms) in [
        (
            Risk::Protected,
            &[
                "密码",
                "验证码",
                "授权",
                "允许",
                "许可访问",
                "allowaccess",
                "grantaccess",
                "allow",
                "unlock",
                "verificationcode",
                "authenticate",
                "口令",
                "提权",
                "登录",
                "允许访问",
                "password",
                "sign in",
                "signin",
                "login",
                "authorize",
                "install",
                "安装",
            ][..],
        ),
        (
            Risk::Pay,
            &[
                "支付",
                "付款",
                "结账",
                "购买",
                "捐款",
                "汇款",
                "转款",
                "付费",
                "下单",
                "充值",
                "转账",
                "打款",
                "订购",
                "结算",
                "扣款",
                "交易",
                "pay",
                "purchase",
                "checkout",
                "buy",
                "transfer",
                "placeorder",
                "donate",
                "sendmoney",
            ],
        ),
        (
            Risk::Delete,
            &[
                "删除",
                "删掉",
                "彻底清理",
                "永久清理",
                "清理数据",
                "清空",
                "移除",
                "丢弃",
                "清除",
                "卸载",
                "回收站",
                "销毁",
                "抹掉",
                "delete",
                "discard",
                "remove",
                "trash",
                "erase",
                "destroy",
                "uninstall",
                "clearhistory",
                "emptybin",
                "permanentlyremove",
            ],
        ),
        (
            Risk::Send,
            &[
                "发给",
                "发送",
                "发邮件",
                "发信",
                "sendmessage",
                "发出去",
                "发消息",
                "发布",
                "分享",
                "发出",
                "发帖",
                "转发",
                "回复",
                "send",
                "reply",
                "publish",
                "share",
                "postmessage",
                "forwardmessage",
                "postcomment",
            ],
        ),
        (
            Risk::Submit,
            &[
                "提交",
                "确认",
                "确定",
                "同意",
                "退出",
                "关闭",
                "保存",
                "覆盖",
                "修改",
                "重置",
                "注销",
                "注册",
                "下载",
                "接受",
                "加入",
                "订阅",
                "取消订单",
                "submit",
                "confirm",
                "accept",
                "closeaccount",
                "cancelorder",
                "register",
                "sign up",
                "signup",
                "save",
                "reset",
                "agree",
                "download",
                "subscribe",
                "logout",
                "signout",
                "update",
                "apply",
                "upload",
                "上传",
            ],
        ),
    ] {
        if terms.iter().any(|s| text.contains(s)) {
            return Some(r);
        }
    }
    None
}
pub fn clean(s: &str) -> &str {
    let mut t = s
        .trim()
        .trim_matches(['，', '。', '！', '？', ',', '!', '?']);
    if t.is_ascii() {
        t = t.trim_end_matches('.');
    }
    for p in ["please", "can you", "could you", "please"] {
        t = english::after(t, p).unwrap_or(t);
    }
    for prefix in ["麻烦你", "请你", "请", "帮我", "给我", "替我", "直接", "再"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim_start()
        }
    }
    t
}
#[path = "../../common/phrases.rs"]
pub mod phrases;
pub fn stop(s: &str) -> bool {
    phrases::stop_phrase(clean(s))
}
pub fn ordinal(s: &str) -> Option<usize> {
    if s.is_ascii() {
        return english::ordinal(s);
    }
    if !["打开", "点击", "点", "第"]
        .iter()
        .any(|p| s.starts_with(p))
        && !s.ends_with(['个', '条', '项', '号'])
    {
        return None;
    }
    let word = s
        .trim_start_matches("打开")
        .trim_start_matches("点击")
        .trim_start_matches('点')
        .trim_start_matches('第')
        .trim_end_matches("搜索结果")
        .trim_end_matches("结果")
        .trim_end_matches("链接")
        .trim_end_matches(['个', '条', '项', '号']);
    let n = match word {
        "一" => 1,
        "二" | "两" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "七" => 7,
        "八" => 8,
        "九" => 9,
        "十" => 10,
        _ => word.parse::<usize>().ok()?,
    };
    (1..=20).contains(&n).then(|| n - 1)
}
pub fn select_phrase(s: &str) -> Option<&str> {
    if let Some(t) = english::select(s) {
        return Some(t);
    }
    for p in [
        "帮我找到",
        "点击一下",
        "点击",
        "点一下",
        "点开",
        "点",
        "打开",
        "选中",
        "选择",
        "找到",
        "进入",
        "按下",
        "切到",
        "切换到",
        "我想要",
        "我想",
        "我要",
        "帮忙",
        "放一首",
        "播放",
    ] {
        if let Some(t) = s.strip_prefix(p).map(str::trim).filter(|s| !s.is_empty()) {
            return Some(
                t.trim_end_matches("按钮")
                    .trim_end_matches("链接")
                    .trim_end_matches("一下")
                    .trim(),
            );
        }
    }
    None
}
const SITES: &[(&str, &str)] = &[
    ("百度", "https://www.baidu.com/"),
    ("必应", "https://www.bing.com/"),
    ("谷歌", "https://www.google.com/"),
    ("哔哩哔哩", "https://www.bilibili.com/"),
    ("b站", "https://www.bilibili.com/"),
    ("逼站", "https://www.bilibili.com/"),
    ("知乎", "https://www.zhihu.com/"),
    ("淘宝", "https://www.taobao.com/"),
    ("京东", "https://www.jd.com/"),
    ("抖音", "https://www.douyin.com/"),
    ("微博", "https://weibo.com/"),
    ("github", "https://github.com/"),
    ("油管", "https://www.youtube.com/"),
    ("youtube", "https://www.youtube.com/"),
    ("小红书", "https://www.xiaohongshu.com/"),
    ("豆包", "https://www.doubao.com/"),
    ("deepseek", "https://chat.deepseek.com/"),
    ("chatgpt", "https://chatgpt.com/"),
    ("百度地图", "https://map.baidu.com/"),
    ("高德地图", "https://www.amap.com/"),
    ("维基百科", "https://zh.wikipedia.org/"),
];
pub fn search(site: &str, q: &str) -> Option<String> {
    let (base, k) = match site {
        "谷歌" | "google" => ("https://www.google.com/search", "q"),
        "youtube" => ("https://www.youtube.com/results", "search_query"),
        "必应" | "bing" => ("https://www.bing.com/search", "q"),
        "哔哩哔哩" | "b站" => ("https://search.bilibili.com/all", "keyword"),
        "百度" | "" | "网页" | "浏览器" => ("https://www.baidu.com/s", "wd"),
        _ => return None,
    };
    let mut u = Url::parse(base).ok()?;
    if !super::valid_text(q, 160) {
        return None;
    }
    u.query_pairs_mut().append_pair(k, q);
    Some(u.into())
}
pub(crate) fn https_root(body: &str) -> Option<String> {
    if body.starts_with("https://")
        && let Ok(u) = Url::parse(body)
        && u.username().is_empty()
        && u.password().is_none()
        && u.host_str().is_some()
        && u.query().is_none()
        && u.path() == "/"
        && u.fragment().is_none()
        && !body.contains('\\')
    {
        return Some(u.into());
    }
    None
}
pub fn webpage(s: &str) -> Option<String> {
    let word = clean(s);
    if let Some(url) = english::webpage(word) {
        return Some(url);
    }
    let target = ["打开一下", "打开", "去", "进入", "访问", "启动", "用", "在"]
        .into_iter()
        .find_map(|p| word.strip_prefix(p));
    let body = target.unwrap_or(word).trim();
    if target.is_some() {
        let addr = body.to_lowercase();
        if matches!(
            addr.as_str(),
            "网页"
                | "一个网页"
                | "一个新网页"
                | "新网页"
                | "浏览器"
                | "谷歌浏览器"
                | "首页"
                | "默认浏览器"
                | "网站"
                | "chrome"
        ) {
            return Some("https://www.baidu.com/".to_owned());
        }
        if let Some((_, url)) = SITES.iter().find(|(k, _)| {
            *k == addr
                .trim_end_matches("网站")
                .trim_end_matches("首页")
                .trim_end_matches("网页")
        }) {
            return Some((*url).into());
        }
        if let Some(url) = https_root(body) {
            return Some(url);
        }
    }
    for p in ["搜索一下", "搜索", "搜一下", "搜一搜", "查一下", "搜"] {
        if let Some((engine, q)) = body.split_once(p) {
            let engine = engine
                .trim_end_matches(['，', ',', ' ', '上'])
                .trim_end_matches("帮我")
                .trim_end_matches(['，', ',', ' ']);
            if target.is_none()
                && !engine.is_empty()
                && !matches!(engine, "百度" | "谷歌" | "必应" | "网页")
            {
                return None;
            }
            return search(engine, q.trim());
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web() {
        assert_eq!(webpage("打开网页"), webpage("打开百度"));
        assert_eq!(
            webpage("打开网页，搜一下西湖骑行路线"),
            search("百度", "西湖骑行路线")
        );
        assert_eq!(
            webpage("用百度搜 a&b").unwrap(),
            "https://www.baidu.com/s?wd=a%26b"
        );
        for t in [
            "打开陌生的网站",
            "打开https://example.com/erase",
            "打开javascript:alert(1)",
            "别打开百度",
            "点击搜索框",
            "张三说搜索空气",
        ] {
            assert_eq!(webpage(t), None, "{t}");
        }
    }
    #[test]
    fn confirmation() {
        assert_eq!(risk("立即付款"), Some(Risk::Pay));
        assert_eq!(risk("删 除记录"), Some(Risk::Delete));
        assert!(!Risk::Send.accepts("确认操作"));
        assert!(!Risk::Send.accepts("确认删除"));
        assert!(Risk::Send.accepts("确认发送"));
        assert!(!Risk::Protected.accepts("确认手动操作"));
        assert_eq!(ordinal("打开第二条"), Some(1));
        assert_eq!(ordinal("一"), None);
    }
}
