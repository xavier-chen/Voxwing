[![声羽 Voxwing · 唤醒一次，连续操作。观看 45 秒产品短片](docs/cover.png)](https://xavier-chen.github.io/Voxwing/)

<p align="center">
  <a href="https://xavier-chen.github.io/Voxwing/"><strong>在线观看</strong></a> ·
  <a href="https://github.com/xavier-chen/Voxwing/releases/latest"><strong>下载 Linux 版</strong></a> ·
  <a href="#用声音操作桌面">语音指令</a> ·
  <a href="docs/plugins.md">开发插件</a> ·
  <a href="README.md">English</a>
</p>

# 声羽 · Voxwing

说一句「小羽小羽，打开网页」，就可以接着说「搜索西湖骑行路线」「向下滚动」。声羽在托盘里运行，执行普通语音指令时工作台保持隐藏。

声羽使用 Rust 开发。Linux 版内置英语和普通话两套 Zipformer 语音模型，以及 Laya Multilingual INT8 决策模型。在应用公开了相应控件时，说「我想听歌」，声羽可以根据意图找到「播放音乐」并点击。

> [45 秒产品短片](https://xavier-chen.github.io/Voxwing/) 用动画演示 Linux 版功能，配英文旁白和中英文字幕。支持英文和普通话指令。[下载 MP4](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-EN-45s-1080p.mp4) · [中文字幕](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-zh-CN-45s.srt) · [英文字幕](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-EN-45s-1080p.srt)

## 下载与启动

本次发布提供 [Linux x86-64 便携包](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/Voxwing-0.4.0-linux-x86_64.tar.gz) 和 [SHA256SUMS 校验文件](https://github.com/xavier-chen/Voxwing/releases/download/v0.4.0/SHA256SUMS)。将两者下载到同一目录，然后执行以下命令。

```sh
grep '  Voxwing-0.4.0-linux-x86_64.tar.gz$' SHA256SUMS | sha256sum --check -
tar -xzf Voxwing-0.4.0-linux-x86_64.tar.gz
cd Voxwing-0.4.0-linux-x86_64
./voxwing
```

Windows 和 macOS 需从源码构建。0.4.0 的前台控件读取、内置决策与基于前台状态的操作确认目前仅在 Linux 上实现。

[工作台](docs/workbench.png) · [插件界面](docs/plugins.png) · [偏好设置](docs/settings.png) · [系统架构](docs/architecture.md) · [插件开发](docs/plugins.md) · [实测方法与结果](docs/verification.md)

## 切换英文和普通话

点击窗口顶部的 **English**，检查英文唤醒词 **Hello computer**，按需打开 **Wake phrase** 开关，再点 **Save**。要切回普通话，点顶部 **中文**，再点 **保存设置**。切换同时影响工作台与语音识别。两种语言的唤醒词分别保存，升级保留原有中文设置。一次只加载当前语言的语音模型，不会自动判断语种。

| 英文口令 | 含义 |
| --- | --- |
| Hello computer, open the browser | 一次唤醒，打开浏览器进入 Google |
| Search for bike routes | 在 Google 搜索骑行路线 |
| Click the search box | 点击搜索框 |
| Scroll down | 向下滚动 |
| I want to listen to music | 在可访问控件中匹配播放音乐 |
| Show my orders | 匹配订单入口 |
| Stop listening | 结束本轮控制，回到待命 |

英文唤醒词支持 1 至 5 个单词，总长 4 至 48 个英文字母和空格。按提示在 15 秒内说 **confirm sending**、**confirm removal**、**confirm payment** 或 **confirm submit**，也可说 **cancel that** 取消。英语转写会输出小写单词，短口令、专名和口音可能造成误识别。无法准确识别确认词时请手动操作。

[英文工作台](docs/workbench-en.png) · [英文设置](docs/settings-en.png)

## 第一次运行

使用便携包时请完整解压，保留 `models/zh`、`models/en`、语音程序和 ONNX Runtime 动态库的相对位置。Linux 版还需要保留同目录的 `voxwing-decision` 和 `decision/`。本地识别及决策无需联网、Python、API 密钥或后台模型服务。网页功能使用系统中已安装的浏览器。

| 平台 | 启动方式与条件 |
| --- | --- |
| Linux x86-64 | 在解压目录运行 `./voxwing`。在 Ubuntu 26.04 上构建并验证，需 X11 或 XWayland、Fontconfig、中文字体、XKB、ALSA 以及桌面会话 D-Bus。没有 StatusNotifierItem 托盘时自动进入窗口模式。 |
| Windows x64 | 双击 `voxwing.exe`，允许麦克风访问。语音库需要 Microsoft Visual C++ x64 运行库。若缺少 MSVCP140 或 VCRUNTIME140，可从 [Microsoft 获取运行库](https://aka.ms/vs/17/release/vc_redist.x64.exe)。便携包未经代码签名。 |
| macOS 13+ | 在 Mac 上按下文脚本构建，解压后打开 Voxwing.app。按使用的功能授予麦克风、辅助功能和屏幕录制权限。脚本使用本地临时签名，未提交公证。 |

1. 在工作台点击麦克风，用所选语言说一句话。「复制文字」可复制转写结果，内容可以手动修订。录音在连续安静约 0.9 秒后结束，也能再次点击结束。单次上限 20 秒。
2. 在目标应用打开的情况下试试「向下滚动」「新建标签页」「页内查找 声羽」「输入 今天开会」。使用手动工作台时，操作前请核对预览。确认后，声羽暂时隐藏，向此时的前台窗口发出操作。**不要在这时切换窗口。** 系统焦点策略可能改变实际接收方，滚动也可能跟随鼠标。
3. 想扩展功能，进入「插件 → 新建插件」。保存生成的 `.rhai` 文件，在插件页刷新并启用它。内置示例含页内查找、网页搜索和英文大写。语音内置的「搜索」优先于同名插件。
4. 有托盘时，关闭面板会隐藏窗口，若未启用唤醒或桌面共享，面板进程也会退出。支持托盘时可从托盘重新打开，最小化则保留面板。彻底退出请在托盘菜单或「设置」里选择「退出声羽」。命令行参数 `--tray` 可只启动托盘。

| 操作 | Windows / Linux X11 | macOS |
| --- | --- | --- |
| 开始或结束录音 | Ctrl + Alt + Space | ⌘ + Shift + Space |
| 丢弃录音或停止任务 | Ctrl + Alt + Esc | ⌘ + Shift + Esc |

## 用声音操作桌面

全新配置默认关闭唤醒。在普通话模式下，进入「设置 → 语音唤醒」，输入 2 至 10 个汉字，打开开关并保存。开启后麦克风会持续工作。声羽只在本机识别，不保存或上传音频。工作台显示「本地唤醒 · 待命中」后就能说话，隐藏到托盘也可以。编辑设置和插件时暂不响应口令。

1. 说「小羽小羽，打开网页」。默认打开百度。可以只说一次「小羽小羽」，听到提示音再说指令。
2. 页面就绪后说「点击搜索框」「搜索西湖骑行路线」「向下滚动」「返回上一页」。在有相应按钮的页面也可说「我想听歌」「我要看看买过的东西」。重名时按通知里的顺序回答「第二个」等。打开常用程序可试「打开计算器」「打开文件管理器」。
3. 普通操作直接执行。发送、删除、支付和重要提交会显示系统通知。先检查目标和内容，15 秒内单独说「确认发送」「确认删除」「确认支付」或「确认提交」。说「确认操作」无效。密码、授权和身份验证须本人操作。
4. 说「停下」「取消」或「结束控制」结束会话。每个成功动作后约 12 秒没有继续说话会回到待命。托盘里可随时关闭语音唤醒。

### 内置决策与网页控制

- Linux 版用 AT-SPI 读取前台应用公开的控件。按名称匹配不到时，本机 Laya 在最多 18 个普通候选与「无匹配」之间打分。正反两次结果不稳定时停下澄清。启用前请留意，语音确认无法验证说话人，按钮标签也无法证明实际效果。无法读取的网页、自绘控件和多窗口焦点冲突可能无法操作。
- 在测试使用的 GNOME Wayland 环境中，默认 Chrome 的已有进程未开放完整的网页控件。声羽使用独立的 Chrome 配置目录 `~/.config/voxwing/voice-browser` 和无障碍启动参数。它不会继承原 Chrome 的登录状态。Chrome 仍会保留此目录中的 Cookie 和历史。需要系统默认的打开方式可设置 `VOXWING_DEFAULT_BROWSER=1`，按名称点击取决于该浏览器是否公开控件。网页请求和查询词会交给目标网站。
- 本地语义决策只接收当前指令和筛选后的控件标签，不接收录音、截图或输入值。仅在复核重要操作时，程序在本机对可读取的普通输入框内容计算短时摘要。密码控件排除在外。语音工作流不主动调用屏幕助手。
- 可选的 [TypeSafe Jev 接口](https://api.typesafe.ai/docs) 需在启动前显式指定 `VOXWING_DECISION=jev` 和 `TYPESAFE_API_KEY`。这会将语义匹配所需的转写与候选标签发往 TypeSafe，可能涉及隐私和计费。默认关闭，失败不会自动改用其他外部服务。
- Windows 与 macOS 保留手动工作台及已有桌面适配。当前版本的控件读取、内置决策与基于前台状态的确认仅在 Linux 实现，其他平台不自动执行无法复核的敏感操作。

普通话唤醒按同音匹配，英文按句首完整单词匹配，背景人声、音响和同音词可能误触发。确认口令不验证说话人身份。请避免让声羽执行敏感操作。麦克风、焦点或全局快捷键可能受系统和应用限制。

## Wayland 桌面控制

- 在 GNOME Wayland 下，设置里的「本机控制」通过 Mutter 在执行时临时连接，结束即断开。无需切换会话、root 权限或开启屏幕共享。支持方向键、常用组合键、相对移动、左键、右键、双击、滚动和文本输入。**中文输入使用系统剪贴板，可能覆盖原内容。** GNOME 锁屏后暂停监听并丢弃待执行计划，解锁后按偏好恢复。
- 桌面工作台在 Linux 上通过 XWayland 显示，键鼠控制可直接作用于原生 Wayland 窗口。其他支持 [XDG RemoteDesktop](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html) 的桌面可尝试「授权键鼠」，系统支持情况因环境而异。
- 按画面坐标定位需要另行「共享屏幕」并选一个显示器，需要系统的 PipeWire 和 GStreamer 工具。没有共享时可用系统截图门户进行屏幕答疑。退出共享请点击「断开授权」。Linux X11 屏幕助手限单显示器。

## 屏幕助手与数据范围

在「设置」填写可接收图片的 OpenAI 兼容接口地址及已部署的模型名称。默认示例为 `http://127.0.0.1:11434/v1` 和 `qwen2.5vl:3b`。安装包不带视觉模型或服务。服务需支持 `POST /chat/completions`、JPEG data URL 和按提示输出纯 JSON 动作数组。地址仅接受 HTTPS 或指向回环 IP 的 HTTP。需要密钥时，在启动前同时设置 `VOXWING_API_BASE` 和 `VOXWING_API_KEY`。只有配置地址与前者匹配才附带密钥，密钥不写入设置文件。

- 听写音频在本机处理。使用「屏幕助手」时，听写完成仍须点击「截屏并发送」。截图前应关闭敏感内容。使用远端地址会把截图、任务和本轮已执行的步骤发送到该服务，数据留存取决于服务端。
- 单次只接受一个动作或一条回答。单击前有带红圈的目标局部图。确认后再截取一帧，仅用于本地检查画面变化。没有自动循环，点「再看屏幕」才发送下一帧，每个任务最多 8 轮。停止会忽略迟到的结果，已发送的数据和已完成的动作无法撤回。
- 应用不保存录音或任务历史。macOS 截图经过临时文件，正常返回后清理。Wayland 门户管理截图文件，系统可能保留副本。Windows 和 macOS 使用主屏。程序无法保证模型判断正确，请勿让它处理密码、付款、删除等敏感操作。

## 独立使用与构建

```bash
./voxwing --choose '我想听歌' 查看订单 播放音乐 个人设置 第一条路线 第二条路线
./voxwing plugins
./voxwing plan '页内查找 声羽'    # 仅打印 JSON，不执行
./voxwing new
./voxwing-voice --lang en english.wav --stream
./voxwing-voice --lang en --wake-file "Hello computer" commands.wav
./voxwing-voice --lang zh sample.wav --stream
./voxwing-voice --pcm < sample.s16le
./voxwing-voice --mic --stream
./voxwing-voice --wake 小羽小羽
./voxwing-voice --wake-file 小羽小羽 sample.wav
```

PCM 输入为单声道 16 kHz 有符号 16 位小端序。WAV 支持常见整数和 32 位浮点音频，自动混音与重采样。Windows 图形子系统程序建议通过管道读取 CLI 输出。`VOXWING_MODEL` 可指定当前语种的模型目录，`VOXWING_ORT` 指定可信动态库的完整路径。语音程序默认使用中文。可传入 `--lang en` 或设置 `VOXWING_LANG=en`。英文目录应包含配套的编码器、预测网络、联合网络和词表。

使用源码包需安装 Rust 1.95+、平台 C/C++ 构建工具、CMake 和 Python 3。Linux 构建需 pkg-config、Fontconfig、XKB 和 ALSA 开发包，例如 Debian 系的 `libfontconfig1-dev libxkbcommon-dev libasound2-dev`。Windows 建议使用 Visual Studio C++ Build Tools 及 Windows SDK。macOS 需要 Xcode Command Line Tools。

```bash
cargo build --release --workspace --locked
python3 scripts/components.py
python3 scripts/decision.py  # Linux 便携包构建前需要这一步
cargo test --release --workspace --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

生成的程序位于 `target/release`。组件脚本仅在构建时使用，按 SHA-256 校验下载的模型与运行库。仅构建文件识别库或工具可用 `cargo build --release -p voxwing-voice --no-default-features`。本地构建的 glibc 要求依构建环境而定。

```bash
# 任选与当前系统对应的一项
python3 scripts/package.py linux-x86_64
python3 scripts/package.py windows-x86_64
bash scripts/build-macos.sh
# 创建不含模型和构建缓存的源码包
python3 scripts/package.py source
```

详细组件出处见 [NOTICE](NOTICE.md)。本版支持连续短指令，暂未包含语音合成、说话人识别或跨应用自动代办。
