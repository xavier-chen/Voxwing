# 0.4.0 · English and Mandarin

The Linux x86-64 release was checked on Ubuntu using synthetic speech. A temporary X11 desktop, private D-Bus session, simulated ALSA microphone and isolated Chrome profile kept the test separate from the user's desktop.

- **Automated checks.** 32 workspace tests passed. Two opt-in desktop tests were skipped by the standard runner. All 11 voice library tests also passed with microphone support disabled. Formatting and Clippy passed.
- **English session.** One “Hello computer” woke the app. The local page recorded focus on Search box, then clicks on Play music, View orders and Profile settings. “I want to listen to music” and “show my orders” exercised the local decision model. The panel stayed hidden throughout the 53.7-second run.
- **Confirmations.** The page recorded a single click on each of three test buttons after “confirm sending”, “confirm removal” and “confirm payment”. A second deletion request was canceled. Neither that click nor a further command after cancellation appeared in the log. The page only recorded events. No real messages, files or transactions were involved.
- **Mandarin regression.** An existing Mandarin recording produced the wake event, open browser, focus search, scroll down, return to the top and end control. Settings migration kept the original Chinese wake phrase when switching languages.
- **Limits.** Two synthetic English voices produced errors on short phrases such as “confirm delete”. Both recognized “confirm removal” in the sample set. An incorrect phrase is never treated as a near-match confirmation. These checks do not estimate real-world accuracy, accent coverage or false wake rates. Real microphones, Windows, macOS and other desktop environments were not tested in this run.

## 本版验证范围

在隔离的 Linux 桌面用合成语音验证英文唤醒、连续操作、智能点击和分类确认。发送、删除、支付均使用无外部效果的本机测试按钮。短词、专名和背景噪声可能造成误识别。未用真人麦克风测试本版，以下旧版数据不代表本版性能。

# 0.3.0 本机验证

2026-12-20 在本机 Ubuntu GNOME Wayland 验证，测试浏览器为隔离会话中运行的原生 Google Chrome。使用临时用户目录与模拟麦克风，未读取现有浏览器标签或发送真实消息。

- Rust 工作区 release 测试 25 项通过。两个需要桌面环境的用例默认忽略，其中 Chrome 集成测试单独运行通过。Clippy 以警告作为错误通过。
- 用普通话合成语音驱动 `voxwing-voice`，一次唤醒后测试页依次记录「搜索框」「播放音乐」「查看订单」「个人设置」。中间两次由内置 Laya 分别处理「我想听歌」「我要看看买过的东西」。用「取消」结束，后续语音未再激活按钮。34.5 秒测试期间工作台始终隐藏。
- 另一轮合成语音通过「小羽小羽，打开网页」「点击搜索框」打开真实百度首页，检查到网页输入框获得焦点。网络及页面内容可能变化，未验证所有站点或搜索结果排序。
- 本地无网络副作用的测试页上，发送、删除、支付三个按钮分别要求确认。错口令、通用确认、取消、切换焦点后确认都没有激活按钮。正确口令可以单次激活发送测试按钮。
- 使用五个候选进行手工测量，每条指令各启动一次 Rust 本地决策进程，用时约 1.3 至 1.5 秒，进程峰值 RSS 约 665 MiB。该数据包括加载、分词、正反两次打分与退出，不包括语音转写或网页加载。普通命令跳过决策进程。模型文件和分词器共 360,097,250 字节。
- TypeSafe 云接口仅测请求和响应格式，未连接线上服务。未验证真实支付、真实删除、消息投送、任意网站的语义准确率、Windows 和 macOS 的新功能。以下为旧版本记录。

# 验证记录 · 0.2.0

本次在 Ubuntu 26.04.1、GNOME Wayland、x86-64 上原生构建。工作区 19 项自动化测试和 Clippy 通过。额外的原生窗口测试默认跳过，以免自动向桌面发送输入。

- 当前桌面的原生 GTK 测试窗口逐一回报了左方向键、相对移动、滚动和单击。隔离的 GNOME Wayland 会话另验证了 GTK 输入框收到「声羽键盘」。用 `cargo test --release --locked desktop::wayland_window -- --ignored --exact --nocapture` 可交互复测，需 Python GTK 3 和 PyGObject。只有显式设置 `VOXWING_TEST_PASTE=1` 才测试粘贴，会替换剪贴板。
- 普通话合成音回放验证「小羽小羽」连说、停顿、再次确认和部分负样本。在隔离桌面用模拟 ALSA 音源输入唤醒词、向下滚动、第二次唤醒及确认操作，原生 GTK 窗口收到四次滚动事件。GNOME 屏保激活时语音进程退出，取消后新进程启动。测试未测定本人嗓音识别率或环境误唤醒率。
- 本次未在 Windows、macOS、其他 Wayland 合成器、单屏共享或真实视觉模型上验收。以下旧版本的数据不适用于持续唤醒模式。

在模拟 ALSA 设备上，单独测量唤醒进程的 RSS。加载模型前约 4.7 MiB，合成语音推理时约 98 MiB，连续静音 15 秒后约 35 MiB。此处不含界面和托盘，室内噪声或持续说话可能让模型保持加载。

## 历史记录 · 0.1.0


测试机为 Intel Core i7-1185G7、Ubuntu 26.04 x86-64，CPU 推理，未使用 GPU。Linux 便携版采用 `cargo zigbuild --release --workspace --locked --target x86_64-unknown-linux-gnu.2.28`。通过动态符号表检查主程序和识别程序使用的最高 glibc 符号版本为 2.28，尚未逐一测试旧版发行版。

## 资源与速度

| 条件 | 实测 |
| --- | --- |
| 打开和关闭工作台、完成一次录音，回到托盘 | 主进程 RSS 11,844 KiB，约 11.6 MiB，PSS 8,288 KiB |
| 录音进行中，按进程分别取样 | 托盘 11.6 MiB，面板 44.0 MiB，语音 101.7 MiB RSS |
| 独立进程转写 `0.wav`，时长 5.612 秒 | 5 次运行中位数 0.660 秒，实时率 0.118 |
| 独立进程转写 `1.wav`，时长 5.153 秒 | 5 次运行中位数 0.632 秒，实时率 0.123 |

从 `/proc/PID/smaps_rollup` 和 `ps` 取样，RSS 包含共享映射。每次文件转写均启动新进程，含初始化、推理、收尾和退出，重复运行可命中文件缓存。实时率等于处理耗时除以音频时长。数据不包含等待说话、停顿检测或视觉服务的时间。两条样本只用于验证链路及估算速度，未评估字错率和多种口音。

公开音频来自[模型示例目录](https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-small-ctc-zh-int8-2025-04-01/tree/main/test_wavs)。下载两个 WAV 文件后，用源码中的脚本复测。

```bash
python3 scripts/bench.py target/release/voxwing-voice 0.wav 1.wav
```

脚本同时验证 WAV 与原始 PCM 入口结果一致。首条样本的最终输出为「对我做了介绍那么我想说的是呢大家如果对我的研究感兴趣呢」。

## 通过的检查和范围

- Rust 工作区的 14 项测试、格式检查和 Clippy 检查通过。语音库关闭麦克风功能后 5 项单元测试通过。
- Linux 虚拟 X11 桌面验证了托盘打开、关闭、再唤起，快捷键启动，插件开关，复制中文和无托盘时的窗口模式。虚拟 ALSA 设备按播放速度送入第一段音频，核对了听写结果和语音子进程回收。未使用真实麦克风。
- 屏幕助手在测试桌面通过本地模拟视觉接口完成两轮操作。验证了截图、确认后向 GTK 测试按钮发出单击、第二次提交新截图和已执行步骤。单元测试还覆盖点击位置变化时拒绝执行。没有测量真实视觉模型的命中率。
- Wayland 路径使用隔离 D-Bus 和模拟截图门户验证交互请求、图像传递和答疑，真实合成器的授权体验仍需实机确认。
- Windows x64 交叉编译生成 PE 主程序和语音程序，检查了动态库依赖。macOS Apple Silicon 通过 Rust 目标检查，验证了 ARM64 动态库格式和打包脚本语法。未在 Windows 或 Mac 上启动程序，未生成 Mac 安装包。
