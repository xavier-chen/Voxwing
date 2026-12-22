[![Voxwing — Wake once. Keep going. Watch the 45-second product film.](docs/cover.png)](https://xavier-chen.github.io/Voxwing/)

<p align="center">
  <a href="https://xavier-chen.github.io/Voxwing/"><strong>Watch the film</strong></a> ·
  <a href="https://github.com/xavier-chen/Voxwing/releases/latest"><strong>Download for Linux</strong></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#plugins">Plugins</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

# Voxwing 声羽

Voxwing is a Rust tray app that lets you control your desktop in Mandarin. Say **“小羽小羽，打开网页”** to open a browser, then ask for a bike route and scroll through the results. The workbench stays hidden while you speak.

On Linux, Voxwing can also find a control by what you want to do. Say **“我想听歌”** (“I'd like some music”) and it can pick **播放音乐** (“Play music”) from the buttons in the active window. Speech recognition and intent matching run on your computer by default.

> The [45-second film](https://xavier-chen.github.io/Voxwing/) illustrates the Linux workflow with animated examples, English narration and translated commands. The app's interface and voice commands are in Mandarin. [MP4](https://github.com/xavier-chen/Voxwing/releases/download/v0.3.0/Voxwing-EN-45s-1080p.mp4) · [English subtitles](https://github.com/xavier-chen/Voxwing/releases/download/v0.3.0/Voxwing-EN-45s-1080p.srt) · [中文字幕](https://github.com/xavier-chen/Voxwing/releases/download/v0.3.0/Voxwing-zh-CN-45s.srt)

## Quick start

Download the [Linux x86-64 bundle](https://github.com/xavier-chen/Voxwing/releases/download/v0.3.0/Voxwing-0.3.0-linux-x86_64.tar.gz) and [SHA256SUMS](https://github.com/xavier-chen/Voxwing/releases/download/v0.3.0/SHA256SUMS). The bundle includes both models and ONNX Runtime. Keep the extracted directory intact.

```sh
grep '  Voxwing-0.3.0-linux-x86_64.tar.gz$' SHA256SUMS | sha256sum --check -
tar -xzf Voxwing-0.3.0-linux-x86_64.tar.gz
cd Voxwing-0.3.0-linux-x86_64
./voxwing
```

1. In **设置 → 语音唤醒** (Settings → Voice activation), choose a wake phrase of 2–10 Chinese characters, enable it and save. Wake listening is off by default. Enabling it keeps the microphone active.
2. Wait for **待命中** (ready), then say the first phrase below. Wait for each action to finish before speaking again.
3. Say **“停下”** to end the session. After roughly 12 seconds of inactivity, Voxwing returns to standby. Disable voice activation in the tray to stop listening.

| Say in Mandarin | What happens |
| --- | --- |
| 小羽小羽，打开网页 | Wake Voxwing and open a browser. |
| 搜索西湖骑行路线 | Search the web for cycling routes around West Lake. |
| 向下滚动 | Scroll down. |
| 点击搜索框 | Focus an accessible search field. |
| 取消 | Cancel a pending action or end the session. |

Prefer push-to-talk? Click the microphone in the workbench, review the transcript and preview the action before running it.

<p align="center">
  <img src="docs/workbench.png" width="700" alt="Voxwing workbench with a microphone, transcript field and command preview">
</p>

## What runs where

| Platform | Status in 0.3.0 |
| --- | --- |
| **Linux x86-64** | Portable build tested on Ubuntu GNOME Wayland. The UI uses X11 or XWayland. Native Wayland input uses Mutter on GNOME. Portal support varies by desktop. |
| **Windows x64** | Build from source. Manual workbench and desktop adapters. The Linux voice-control workflow has not been verified on Windows. |
| **macOS 13+** | Build locally with `bash scripts/build-macos.sh`. The app uses an ad hoc signature and requires the relevant microphone and accessibility permissions. |

The on-device control picker and foreground checks for important actions are Linux-only in this release. They rely on [AT-SPI](https://gitlab.gnome.org/GNOME/at-spi2-core) labels. Custom-drawn controls or applications that hide those labels may be unreachable.

### How a command becomes a click

1. **Listen.** The `voxwing-voice` worker transcribes Mandarin with a streaming Zipformer CTC model.
2. **Choose.** Direct commands and matching names take priority. If needed, `voxwing-decision` runs Laya Multilingual INT8 on up to 18 eligible controls and a no-match option. Unstable results trigger a clarification.
3. **Act.** The host checks the foreground context. Recognized send, delete, payment and submission actions require a separate, action-specific confirmation within 15 seconds.

To test local selection without interacting with the desktop, run this in the extracted Linux directory.

```sh
./voxwing --choose '我想听歌' 查看订单 播放音乐 个人设置 第一条路线 第二条路线
# 播放音乐
```

## Privacy and control

- Wake detection and transcription run locally. Voxwing does not save microphone recordings. Background speech can trigger a wake phrase, and confirmation does not verify who is speaking.
- Check the target and contents before confirming. Say **“取消”** to cancel. Labels can be misleading, so keep passwords, payments and irreversible actions under manual control.
- Web searches go to the destination site. On Linux, Chrome may use a separate profile with its own cookies and history. Set `VOXWING_DEFAULT_BROWSER=1` to prefer the system browser. Mandarin text entry may overwrite your clipboard.
- An optional screen assistant sends a screenshot and task to the endpoint you configure when you explicitly request it. The optional Jev integration sends transcripts and candidate labels to TypeSafe. Both are separate from the default local workflow.

## Plugins

Create a plugin from **插件 → 新建插件**. Replace the generated file with the example below, refresh the plugin list and enable it. Say **“微调左边”** during a session to move the pointer six pixels left.

```rhai
// {"name":"微调左边","trigger":"微调左边","about":"让指针向左微调 6 像素","permissions":["pointer"]}
[move_pointer(-6, 0)]
```

Plugins declare permissions in the first line and return actions for the host to validate. Review scripts before enabling them. See the [plugin guide](docs/plugins.md) and [bundled examples](https://github.com/xavier-chen/Voxwing/tree/main/plugins).

## Build from source

Use Rust 1.95 or newer, a C/C++ toolchain, CMake and Python 3. On Debian-based systems, install `pkg-config`, `libfontconfig1-dev`, `libxkbcommon-dev` and `libasound2-dev`. Run the following from the repository root on Linux x86-64.

```sh
cargo build --release --workspace --locked
python3 scripts/components.py
python3 scripts/decision.py
./target/release/voxwing
```

The Python scripts download pinned components and check their SHA-256 digests. Python is only needed for setup and packaging. To run the standard checks without sending input to your desktop, use the commands below.

```sh
cargo fmt --all -- --check
cargo test --release --workspace --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

## Further reading

[中文使用指南](README.zh-CN.md) · [Architecture](docs/architecture.md) · [Test scope and measurements](docs/verification.md) · [Third-party notices](NOTICE.md)

Voxwing draws on [Freefall](https://github.com/walidboulanouar/freefall) for desktop interaction design and [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) for the streaming model interface. See the notices for model revisions, runtime components and their licenses.
