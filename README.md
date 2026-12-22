[![Voxwing — Wake once. Keep going. Watch the 45-second product film.](docs/cover.png)](https://xavier-chen.github.io/Voxwing/)

<p align="center">
  <a href="https://xavier-chen.github.io/Voxwing/"><strong>Watch the film</strong></a> ·
  <a href="https://github.com/xavier-chen/Voxwing/releases/latest"><strong>Download for Linux</strong></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#plugins">Plugins</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

# Voxwing 声羽

Voxwing is a Rust tray app for hands-free desktop control in **English and Mandarin**. Say **“Hello computer, open the browser”**, then **“search for bike routes”** and **“scroll down”**. The workbench stays hidden while you speak.

On Linux, say **“I want to listen to music”** and Voxwing can select **Play music** from the controls in the active window. Speech recognition and intent matching run locally by default.

[Watch the 45-second film](https://xavier-chen.github.io/Voxwing/) · [MP4](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-EN-45s-1080p.mp4) · [English subtitles](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-EN-45s-1080p.srt) · [中文字幕](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-zh-CN-45s.srt)

## Quick start

Download the [Linux x86-64 bundle](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-0.4.0-linux-x86_64.tar.gz) and [SHA256SUMS](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/SHA256SUMS). The bundle includes English and Mandarin speech models, the local decision model and ONNX Runtime. Keep the extracted directory intact.

```sh
grep '  Voxwing-0.4.0-linux-x86_64.tar.gz$' SHA256SUMS | sha256sum --check -
tar -xzf Voxwing-0.4.0-linux-x86_64.tar.gz
cd Voxwing-0.4.0-linux-x86_64
./voxwing
```

### Choose your language

1. Click **English** in the top bar. In Settings, keep **Hello computer** or enter your own wake phrase. Turn on **Wake phrase** and select **Save**. Wake listening is off by default and keeps the microphone active while enabled.
2. Say the first phrase below and wait for the browser to open. Follow up without repeating the wake phrase.
3. To switch back, click **中文** and **保存设置**. Each language keeps its own wake phrase. The switch selects one speech model and changes the interface. Existing installations keep their Mandarin phrase on upgrade.

| English | 普通话 | Action |
| --- | --- | --- |
| Hello computer, open the browser | 小羽小羽，打开网页 | Wake and open Google in English or Baidu in Mandarin |
| Search for bike routes | 搜索骑行路线 | Search the web |
| Click the search box | 点击搜索框 | Focus a search field |
| Scroll down | 向下滚动 | Move down the page |
| Show my orders | 我要看看买过的东西 | Find a matching control in the active app |
| Type good morning | 输入早上好 | Type in the focused field |
| Stop listening | 停下 | End the session and return to standby |

English wake phrases use 4–48 letters and spaces, up to five words. Mandarin phrases use 2–10 Chinese characters. After about 12 seconds of inactivity the app returns to standby. Disable wake listening in the tray to stop using the microphone.

Prefer push-to-talk? Click the microphone in the workbench, review the transcript and preview the action before running it.

<p align="center">
  <img src="docs/workbench-en.png" width="700" alt="Voxwing workbench with a microphone, transcript field and command preview">
</p>

[English settings](docs/settings-en.png) · [中文工作台](docs/workbench.png)

## What runs where

| Platform | Status in 0.4.0 |
| --- | --- |
| **Linux x86-64** | Portable build tested on Ubuntu GNOME Wayland. The UI uses X11 or XWayland. Native Wayland input uses Mutter on GNOME. Portal support varies by desktop. |
| **Windows x64** | Build from source. Manual workbench and desktop adapters. The Linux voice-control workflow has not been verified on Windows. |
| **macOS 13+** | Build locally with `bash scripts/build-macos.sh`. The app uses an ad hoc signature and requires the relevant microphone and accessibility permissions. |

The on-device control picker and foreground checks for important actions are Linux-only in this release. They rely on [AT-SPI](https://gitlab.gnome.org/GNOME/at-spi2-core) labels. Custom-drawn controls or applications that hide those labels may be unreachable.

### How a command becomes a click

1. **Listen.** The `voxwing-voice` worker loads one streaming model at a time. English uses a Zipformer2 transducer and Mandarin uses Zipformer CTC.
2. **Choose.** Direct commands and matching names take priority. If needed, `voxwing-decision` runs Laya Multilingual INT8 on up to 18 eligible controls and a no-match option. Unstable results trigger a clarification.
3. **Act.** The host checks the foreground context. When prompted, say **confirm sending**, **confirm removal**, **confirm payment** or **confirm submit** within 15 seconds. A generic “yes” is insufficient. Say **cancel that** to stop.

To test local selection without interacting with the desktop, run this in the extracted Linux directory.

```sh
./voxwing --choose 'i want to listen to music' 'View orders' 'Play music' 'Profile settings' 'First route' 'Second route'
# Play music
```

### Standalone speech recognition

```sh
./voxwing-voice --lang en recording.wav --stream
./voxwing-voice --lang en --wake-file "Hello computer" commands.wav
./voxwing-voice --lang zh --wake-file 小羽小羽 commands-zh.wav
```

The standalone worker prints text and wake events without operating your desktop. Its default is `zh`. Use `--lang en` or set `VOXWING_LANG=en`. English transcripts use lowercase words without punctuation. Expect errors with short phrases, names or background noise.

## Privacy and control

- Wake detection and transcription run locally. Voxwing does not save microphone recordings. Background speech can trigger a wake phrase, and confirmation does not verify who is speaking.
- Check the target and contents before confirming. Say **“cancel that”** or **“取消”** to cancel. Labels can be misleading, so keep passwords, payments and irreversible actions under manual control.
- Web searches go to the destination site. On Linux, Chrome may use a separate profile with its own cookies and history. Set `VOXWING_DEFAULT_BROWSER=1` to prefer the system browser. Mandarin text entry may overwrite your clipboard.
- An optional screen assistant sends a screenshot and task to the endpoint you configure when you explicitly request it. The optional Jev integration sends transcripts and candidate labels to TypeSafe. Both are separate from the default local workflow.

## Plugins

Create a plugin from **Plugins → New plugin**. Replace the generated file with the example below, refresh the plugin list and enable it. Say **“nudge left”** during a session to move the pointer six pixels left.

```rhai
// {"name":"Nudge left","trigger":"nudge left","about":"Move the pointer left by six pixels","permissions":["pointer"]}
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
