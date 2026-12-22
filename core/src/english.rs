//! English command grammar. Keep arguments intact and match verbs at word boundaries.
use crate::{Action, control, valid_text};

pub fn after<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let (head, rest) = text.split_at_checked(prefix.len())?;
    (head.eq_ignore_ascii_case(prefix) && rest.starts_with(' '))
        .then(|| rest.trim_start())
        .filter(|s| !s.is_empty())
}

pub fn implicit(t: &str) -> bool {
    [
        "i want",
        "i would like",
        "i'd like",
        "show me",
        "show my",
        "play",
        "listen to",
        "let me",
        "i need",
    ]
    .iter()
    .any(|p| after(t, p).is_some())
}

pub fn select(t: &str) -> Option<&str> {
    let mut name = [
        "click on", "click", "tap", "press", "select", "focus on", "focus", "choose", "open",
        "show me", "show",
    ]
    .into_iter()
    .find_map(|p| after(t, p))?;
    name = after(name, "the").unwrap_or(name);
    let lower = name.to_ascii_lowercase();
    for suffix in [" button", " link"] {
        if lower.ends_with(suffix) {
            name = name[..name.len() - suffix.len()].trim_end();
            break;
        }
    }
    (!name.is_empty()).then_some(name)
}

pub fn ordinal(t: &str) -> Option<usize> {
    let text = t.to_ascii_lowercase();
    let body = ["click on", "click", "open", "choose", "select"]
        .into_iter()
        .find_map(|p| after(&text, p))
        .unwrap_or(&text);
    let body = after(body, "the").unwrap_or(body);
    let word = [" search result", " result", " link", " one", " option"]
        .into_iter()
        .find_map(|s| body.strip_suffix(s))
        .unwrap_or(body);
    [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ]
    .iter()
    .position(|x| *x == word)
}

pub fn webpage(t: &str) -> Option<String> {
    for (p, engine) in [
        ("search youtube for", "youtube"),
        ("search google for", "google"),
        ("search bing for", "bing"),
        ("search the web for", "google"),
        ("search for", "google"),
        ("look up", "google"),
        ("search", "google"),
        ("google", "google"),
    ] {
        if let Some(query) = after(t, p) {
            return control::search(engine, query);
        }
    }
    let body = ["open", "go to", "visit", "launch"]
        .into_iter()
        .find_map(|p| after(t, p))?;
    let body = after(body, "the")
        .or_else(|| after(body, "my"))
        .or_else(|| after(body, "your"))
        .unwrap_or(body);
    let site = match body.to_ascii_lowercase().as_str() {
        "browser" | "web browser" | "web" | "a browser" | "chrome" | "google chrome" | "google"
        | "google dot com" => "https://www.google.com/",
        "bing" => "https://www.bing.com/",
        "github" | "git hub" => "https://github.com/",
        "youtube" | "you tube" => "https://www.youtube.com/",
        "wikipedia" => "https://en.wikipedia.org/",
        "google maps" => "https://maps.google.com/",
        "baidu" => "https://www.baidu.com/",
        "gmail" | "g mail" => "https://mail.google.com/",
        _ if body.starts_with("https://") => return control::https_root(body),
        _ => return None,
    };
    Some(site.into())
}

pub fn movement(phrase: &str) -> Option<Action> {
    let args = [
        "move the mouse",
        "move the pointer",
        "move mouse",
        "move pointer",
        "move",
    ]
    .into_iter()
    .find_map(|p| after(phrase, p))?;
    let args = after(args, "to the").unwrap_or(args);
    let (direction, amount) = args.split_once(' ').unwrap_or((args, ""));
    let n = match amount.trim_end_matches(" pixels") {
        "" => 80,
        "a little" | "ten" => 10,
        "twenty" => 20,
        "fifty" => 50,
        "one hundred" => 100,
        "two hundred" => 200,
        digits if digits.bytes().all(|b| b.is_ascii_digit()) => digits.parse::<i32>().ok()?,
        _ => return None,
    };
    let (dx, dy) = match direction {
        "left" => (-n, 0),
        "right" => (n, 0),
        "up" => (0, -n),
        "down" => (0, n),
        _ => return None,
    };
    Some(Action::Move { dx, dy })
}
pub fn find(text: &str) -> Option<&str> {
    ["find on this page", "find on page", "find"]
        .into_iter()
        .find_map(|p| after(text, p))
        .filter(|term| valid_text(term, 240))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_and_typed_commands() {
        for (phrase, expected) in [
            ("Hello", None),
            ("Open the browser", Some("https://www.google.com/")),
            ("open git hub", Some("https://github.com/")),
            (
                "Please search for A & B",
                Some("https://www.google.com/search?q=A+%26+B"),
            ),
            ("Open https://example.com/delete", None),
            ("open file:///tmp/sample", None),
            ("I said open the browser", None),
            ("Don't open Google", None),
        ] {
            assert_eq!(control::webpage(phrase).as_deref(), expected, "{phrase}");
        }
        assert_eq!(
            control::select_phrase("Click on the Search box"),
            Some("Search box")
        );
        assert_eq!(control::ordinal("Open the second result"), Some(1));
        assert_eq!(control::ordinal("someone"), None);
        assert_eq!(
            movement("move the mouse left twenty pixels"),
            Some(Action::Move { dx: -20, dy: 0 })
        );
        let plan = crate::local("Type Nice to See You", &[]).unwrap().unwrap();
        assert_eq!(
            plan.actions(),
            [Action::Type {
                text: "Nice to See You".into()
            }]
        );
        assert!(
            crate::local("find on page RustLang", &[])
                .unwrap()
                .unwrap()
                .actions()
                .len()
                == 2
        );
        assert!(crate::local("move mouse left 1001 pixels", &[]).is_err());
    }
    #[test]
    fn confirmations_are_exact_and_action_specific() {
        use control::Risk::*;
        for (r, w) in [
            (Send, "send"),
            (Submit, "submit"),
            (Delete, "delete"),
            (Pay, "payment"),
        ] {
            assert!(r.accepts(&format!("Confirm {w}")));
            for wrong in [
                "yes",
                "confirm",
                "confirm it",
                "please confirm send",
                "do not confirm send",
                "confirm send and delete",
                "confirmed elite",
                "confirm son",
            ] {
                assert!(!r.accepts(wrong))
            }
        }
        assert!(Send.accepts("confirm sending"));
        assert!(Delete.accepts("confirm removal"));
        assert!(!Delete.accepts("confirm sending"));
        assert!(!Send.accepts("confirm removal"));
        assert!(!Delete.accepts("confirm delite"));
        assert!(!Send.accepts("confirm sin"));
        assert!(!Send.accepts("confirm payment"));
        assert!(!Protected.accepts("confirm login"));
        assert!(control::stop("Stop listening."));
    }
}
