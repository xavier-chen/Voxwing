//! Local Rhai recipes only receive the suffix of their trigger. No shell or filesystem bindings.
use crate::{Action, Plan, Pointer, valid_text};
use anyhow::{Context, Result, anyhow, ensure};
use rhai::{Array, Engine, INT, Scope};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub name: String,
    pub trigger: String,
    pub about: String,
    pub permissions: Vec<String>,
}
#[derive(Debug, Clone)]
pub struct Plugin {
    pub meta: Meta,
    pub id: String,
    pub enabled: bool,
    code: String,
}
impl Plugin {
    pub fn parse(id: &str, code: String, enabled: bool) -> Result<Self> {
        ensure!(code.len() <= 16384, "插件超过 16 KiB");
        let meta: Meta = serde_json::from_str(
            code.lines()
                .next()
                .and_then(|l| l.strip_prefix("//"))
                .context("缺少插件清单")?,
        )?;
        ensure!(
            valid_text(&meta.name, 24)
                && valid_text(&meta.trigger, 24)
                && valid_text(&meta.about, 84),
            "插件清单字段无效"
        );
        ensure!(
            meta.permissions.iter().all(|s| matches!(
                s.as_str(),
                "key" | "type" | "open" | "scroll" | "answer" | "pointer"
            )),
            "不允许的插件权限"
        );
        Ok(Self {
            meta,
            id: id.into(),
            enabled,
            code,
        })
    }
    pub fn argument<'a>(&self, request: &'a str) -> Option<&'a str> {
        let trigger = &self.meta.trigger;
        if !trigger.is_ascii() {
            return request.strip_prefix(trigger);
        }
        let (head, tail) = request.split_at_checked(trigger.len())?;
        (head.eq_ignore_ascii_case(trigger) && (tail.is_empty() || tail.starts_with(' ')))
            .then_some(tail)
    }
    pub fn plan(&self, request: &str) -> Result<Plan> {
        ensure!(self.enabled, "该插件未启用");
        let arg = self.argument(request).context("插件触发词不匹配")?.trim();
        let mut e = Engine::new();
        e.set_max_operations(12_000)
            .set_max_expr_depths(24)
            .set_max_string_size(4096)
            .set_max_array_size(32)
            .set_max_map_size(16)
            .set_max_variables(32)
            .disable_symbol("eval")
            .disable_symbol("print")
            .disable_symbol("debug")
            .register_fn("key", |key: &str| Action::Key { key: key.into() })
            .register_fn("write", |text: &str| Action::Type { text: text.into() })
            .register_fn("answer", |text: &str| Action::Answer { text: text.into() })
            .register_fn("open_url", |url: &str| Action::Open { url: url.into() })
            .register_fn("encode", |s: &str| {
                url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>()
            })
            .register_fn("move_pointer", |dx: INT, dy: INT| Action::Move {
                dx: dx.try_into().unwrap_or(i32::MAX),
                dy: dy.try_into().unwrap_or(i32::MAX),
            })
            .register_fn("left_click", || Action::Pointer {
                button: Pointer::Left,
            })
            .register_fn("right_click", || Action::Pointer {
                button: Pointer::Right,
            })
            .register_fn("double_click", || Action::Pointer {
                button: Pointer::Double,
            })
            .register_fn("scroll", |n: INT| Action::Scroll {
                lines: n.try_into().unwrap_or(0),
            });
        let mut scope = Scope::new();
        scope.push_constant("arg", arg.to_owned());
        let result = e
            .eval_with_scope::<Array>(&mut scope, &self.code)
            .map_err(|e| anyhow!("{} · {e}", self.meta.name))?;
        let mut actions = vec![];
        for v in result {
            let a = v.try_cast::<Action>().context("插件只能返回动作列表")?;
            ensure!(
                self.meta.permissions.iter().any(|p| p == a.permission()),
                "未声明权限 {}",
                a.permission()
            );
            actions.push(a);
        }
        Plan::new(&format!("插件 · {}", self.meta.name), actions)
    }
}

pub fn load(dir: &Path, enabled: &[String]) -> Result<Vec<Plugin>> {
    let mut plugins = vec![];
    for f in fs::read_dir(dir)? {
        let f = f?;
        let p = f.path();
        if p.extension().is_none_or(|ext| ext != "rhai") || !f.file_type()?.is_file() {
            continue;
        }
        let id = f.file_name().to_string_lossy().to_string();
        if f.metadata()?.len() > 16384 {
            eprintln!("{id}: 插件太大");
            continue;
        }
        match fs::read_to_string(p)
            .map_err(Into::into)
            .and_then(|code| Plugin::parse(&id, code, enabled.contains(&id)))
        {
            Ok(p) => plugins.push(p),
            Err(e) => eprintln!("{id}: {e}"),
        }
    }
    plugins.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(plugins)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(body: &str) -> bool {
        let code = format!(
            "// {{\"name\":\"Test\",\"about\":\"demo\",\"trigger\":\"试\",\"permissions\":[\"answer\"]}}\n{body}"
        );
        Plugin::parse("demo", code, true)
            .unwrap()
            .plan("试 abc")
            .is_ok()
    }
    #[test]
    fn limits() {
        assert!(check("[answer(arg)]"));
        for body in [
            "loop {}",
            "[key(\"find\")]",
            "[click(1,1)]",
            "read_file(\"/tmp/x\")",
            "[answer(\"\")]",
        ] {
            assert!(!check(body));
        }
    }
    #[test]
    fn pointer_requires_permission_and_one_bounded_action() {
        let plan = |body: &str| {
            let meta =
                r#"// {"name":"指针","about":"微调","trigger":"微调","permissions":["pointer"]}"#;
            Plugin::parse("demo", format!("{meta}\n{body}"), true)?.plan("微调")
        };
        for body in [
            "[move_pointer(-6,0)]",
            "[left_click()]",
            "[right_click()]",
            "[double_click()]",
        ] {
            assert!(plan(body).is_ok());
            assert!(!check(body));
        }
        for body in [
            "[move_pointer(0,0)]",
            "[move_pointer(1,1)]",
            "[move_pointer(1001,0)]",
            "[move_pointer(4294967296,1)]",
            "[move_pointer(1,0),left_click()]",
            "[left_click(),right_click()]",
            "[key(\"enter\")]",
        ] {
            assert!(plan(body).is_err());
        }
    }
    #[test]
    fn english_plugin_word_boundary() {
        let meta = r#"// {"name":"Greeting","trigger":"Say Hello","about":"demo","permissions":["answer"]}"#;
        let p = Plugin::parse("en", format!("{meta}\n[answer(arg)]"), true).unwrap();
        assert_eq!(p.plan("say hello Alice").unwrap().summary(), "Alice");
        assert!(p.plan("say helloworld").is_err());
    }
    #[test]
    fn shipped_recipes() {
        for (code, text) in [
            (include_str!("../../plugins/01-find.rhai"), "页内查找 声羽"),
            (include_str!("../../plugins/02-search.rhai"), "搜索 Rust"),
            (include_str!("../../plugins/03-format.rhai"), "大写 hello"),
        ] {
            let p = Plugin::parse("demo", code.into(), true).unwrap();
            assert!(!p.plan(text).unwrap().actions().is_empty());
        }
    }
}
