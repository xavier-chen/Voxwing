use anyhow::{Context, Result, ensure};
use directories::ProjectDirs;
use serde_json::{Value, json};
use std::{fs, io::Write, path::PathBuf};
use voxwing_core::{
    plugins::{self, Plugin},
    vision,
};

const BUILTINS: [(&str, &str); 3] = [
    ("01-find.rhai", include_str!("../plugins/01-find.rhai")),
    ("02-search.rhai", include_str!("../plugins/02-search.rhai")),
    ("03-format.rhai", include_str!("../plugins/03-format.rhai")),
];
pub struct Settings {
    pub dir: PathBuf,
    pub folder: PathBuf,
    pub base: String,
    pub model: String,
    pub wake_enabled: bool,
    pub word: String,
    pub english: bool,
    pub english_word: String,
    pub native: bool,
    pub enabled: Vec<String>,
    pub plugins: Vec<Plugin>,
}

impl Settings {
    pub fn lang(&self) -> &'static str {
        if self.english { "en" } else { "zh" }
    }
    pub fn wake_word(&self) -> &str {
        if self.english {
            &self.english_word
        } else {
            &self.word
        }
    }
    pub fn directory() -> Result<PathBuf> {
        let dir = ProjectDirs::from("app", "Voxwing", "Voxwing")
            .context("未找到配置目录")?
            .config_dir()
            .to_owned();
        Ok(dir)
    }
    pub fn load() -> Result<Self> {
        Self::open(Self::directory()?)
    }
    fn open(dir: PathBuf) -> Result<Self> {
        let folder = dir.join("plugins");
        if !folder.exists() {
            fs::create_dir_all(&folder)?;
            for (file, code) in BUILTINS {
                fs::File::create_new(folder.join(file))?.write_all(code.as_bytes())?;
            }
        }
        let file = dir.join("settings.json");
        let config: Value = if file.exists() {
            serde_json::from_slice(&fs::read(file)?)?
        } else {
            Value::Null
        };
        let enabled: Vec<String> = if config.is_null() {
            BUILTINS.iter().map(|v| v.0.to_string()).collect()
        } else {
            serde_json::from_value(config["enabled"].clone())?
        };
        let plugins = plugins::load(&folder, &enabled)?;
        let base = config["base"]
            .as_str()
            .map(String::from)
            .or_else(|| std::env::var("VOXWING_API_BASE").ok())
            .unwrap_or_else(|| "http://127.0.0.1:11434/v1".into());
        let model = config["model"].as_str().unwrap_or("qwen2.5vl:3b").into();
        Ok(Self {
            dir,
            folder,
            base,
            model,
            wake_enabled: config["wake_enabled"].as_bool().unwrap_or(false),
            english: config["language"].as_str() == Some("en"),
            english_word: config["wake_word_en"]
                .as_str()
                .unwrap_or("Hello computer")
                .to_owned(),
            word: config["wake_word"]
                .as_str()
                .unwrap_or("小羽小羽")
                .to_owned(),
            native: config["gnome_input"].as_bool().unwrap_or(true),
            enabled,
            plugins,
        })
    }
    pub fn save(&mut self, base: &str, model: &str) -> Result<()> {
        vision::endpoint(base)?;
        ensure!(voxwing_core::valid_text(model, 128), "请填写模型名称");
        let json = json!({"base":base,"model":model,"enabled":self.enabled,"wake_enabled":self.wake_enabled,"language":self.lang(),"wake_word_en":self.english_word,"wake_word":self.word,"gnome_input":self.native});
        let path = self.dir.join("settings.json.tmp");
        fs::write(&path, serde_json::to_vec_pretty(&json)?)?;
        fs::rename(path, self.dir.join("settings.json"))?;
        self.base = base.into();
        self.model = model.into();
        Ok(())
    }
    pub fn reload(&mut self) -> Result<()> {
        self.plugins = plugins::load(&self.folder, &self.enabled)?;
        Ok(())
    }
    pub fn toggle(&mut self, i: usize) -> Result<()> {
        let p = self.plugins.get(i).context("未找到插件")?;
        let id = p.id.clone();
        let before = self.enabled.clone();
        if p.enabled {
            self.enabled.retain(|s| s != &id);
        } else {
            self.enabled.push(id);
        }
        if let Err(e) = self.save(&self.base.clone(), &self.model.clone()) {
            self.enabled = before;
            return Err(e);
        }
        self.reload()
    }
    pub fn scaffold(&self) -> Result<PathBuf> {
        for i in 1..1000 {
            let path = self.folder.join(format!("my-{i}.rhai"));
            if path.exists() {
                continue;
            }
            let code=if self.english{r#"// {"name":"My plugin NNN","trigger":"example NNN","about":"Edit and refresh to try this plugin","permissions":["answer"]}
[answer("Hello, " + arg)]
"#}else{r#"// {"name":"我的插件 NNN","trigger":"示例NNN","about":"编辑此文件后点击刷新","permissions":["answer"]}
// arg 为触发词之后的文字。返回待预览的动作列表。
[answer("你好，" + arg)]
"#}.replace("NNN",&i.to_string());
            fs::File::create_new(&path)?.write_all(code.as_bytes())?;
            return Ok(path);
        }
        anyhow::bail!("示例文件已满")
    }
}

pub fn token(base: &str) -> Option<String> {
    let bound = std::env::var("VOXWING_API_BASE").ok()?;
    if vision::endpoint(base).ok()? != vision::endpoint(&bound).ok()? {
        return None;
    }
    std::env::var("VOXWING_API_KEY").ok()
}

#[path = "../common/components.rs"]
mod components;
pub use components::root;
pub fn worker() -> PathBuf {
    root().join(format!("voxwing-voice{}", std::env::consts::EXE_SUFFIX))
}
pub fn ready(lang: &str) -> bool {
    let library = components::library();
    let model = components::model(lang);
    worker().is_file()
        && library.is_file()
        && (if lang == "en" {
            ["encoder", "decoder", "joiner"].iter().all(|n| {
                model
                    .join(format!("{n}-epoch-99-avg-1-chunk-16-left-128.int8.onnx"))
                    .is_file()
            })
        } else {
            model.join("model.int8.onnx").is_file()
        })
        && model.join("tokens.txt").is_file()
}

#[test]
fn upgrade_preserves_custom_wake() {
    let dir = std::env::temp_dir().join(format!("voxwing-language-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("settings.json"),
        br#"{"wake_enabled":true,"enabled":[],"wake_word":"\u4f60\u597d\u58f0\u7fbd"}"#,
    )
    .unwrap();
    let mut state = Settings::open(dir.clone()).unwrap();
    assert_eq!(state.wake_word(), "你好声羽");
    state.english = true;
    assert_eq!(state.wake_word(), "Hello computer");
    state
        .save(&state.base.clone(), &state.model.clone())
        .unwrap();
    let mut state = Settings::open(dir.clone()).unwrap();
    assert!(state.wake_enabled && state.english);
    state.english = false;
    assert_eq!(state.wake_word(), "你好声羽");
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn plugin_preferences_persist() {
    let dir = std::env::temp_dir().join(format!(
        "voxwing-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut state = Settings::open(dir.clone()).unwrap();
    assert_eq!(state.lang(), "zh");
    assert_eq!(state.wake_word(), "小羽小羽");
    state.english = true;
    state.english_word = "Hello world".into();
    state.scaffold().unwrap();
    state.toggle(1).unwrap();
    let state = Settings::open(dir.clone()).unwrap();
    assert_eq!(state.lang(), "en");
    assert_eq!(state.wake_word(), "Hello world");
    assert_eq!(state.word, "小羽小羽");
    assert!(state.plugins[0].enabled && !state.plugins[1].enabled && !state.plugins[3].enabled);
    fs::remove_dir_all(dir).unwrap();
}
