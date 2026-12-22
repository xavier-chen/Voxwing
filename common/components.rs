//! Shared installation layout. Resolving paths needs no audio or GUI dependencies.
use std::{env, path::PathBuf};

pub fn root() -> PathBuf {
    env::current_exe()
        .expect("无法定位程序")
        .parent()
        .unwrap()
        .to_owned()
}

pub fn library() -> PathBuf {
    env::var_os("VOXWING_ORT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            root().join(format!(
                "{}onnxruntime{}",
                env::consts::DLL_PREFIX,
                env::consts::DLL_SUFFIX
            ))
        })
}

pub fn model(lang: &str) -> PathBuf {
    env::var_os("VOXWING_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let bin = root();
            #[cfg(target_os = "macos")]
            if bin.ends_with("Contents/MacOS") {
                return bin.parent().unwrap().join("Resources/models").join(lang);
            }
            bin.join("models").join(lang)
        })
}
