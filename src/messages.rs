//! User-facing strings emitted by the Rust host. Pass through unknown diagnostics.
pub fn text(english: bool, value: &str) -> &str {
    if !english {
        return value;
    }
    match value {
        "本地指令" => "Local command",
        "浏览器" => "Browser",
        "屏幕助手" => "Screen assistant",
        "本地语音就绪" => "Speech ready",
        "缺少语音组件，文字指令仍可用" => {
            "Voice unavailable · Text commands still work"
        }
        "关闭窗口后保留托盘" => "Closing hides the window",
        "未检测到托盘，关闭即退出" => "No tray · Closing quits",
        "未执行" => "Action stopped",
        "Wayland  ·  请在设置开启键鼠控制" => "Wayland · Enable input in Settings",
        "请先输入一条指令，最多 360 个字符" => {
            "Enter a command of up to 360 characters."
        }
        "听写完成   ·   可编辑或复制文字" => {
            "Dictation complete · Edit or copy the text"
        }
        "没有匹配的本地指令" => "No matching local command",
        "试试「向下滚动」「全选」「输入 你好」，也可以切换到屏幕助手。" => {
            "Try “scroll down”, “select all” or “type hello”."
        }
        "已停止" => "Stopped",
        "屏幕助手正在分析" => "Analyzing screenshot",
        "已截取一张画面。停止后会忽略返回的结果。" => {
            "One screenshot captured. Stop to ignore the response."
        }
        "请先生成操作预览" => "Preview an action first.",
        "操作已发出" => "Action sent",
        "点击「再看屏幕」发送新截图，检查结果或规划下一步。" => {
            "Choose Check again to send a new screenshot and review the result."
        }
        "已达 8 轮上限。请检查应用中的结果。" => {
            "Eight-step limit reached. Check the result in the app."
        }
        "锁屏状态下麦克风已暂停" | "锁屏期间语音已暂停" => {
            "Microphone paused while locked"
        }
        "未找到语音引擎、动态库或中文模型。请在设置中检查组件目录。" | "缺少本地语音组件" => {
            "Missing voice components. Check the components folder in Settings."
        }
        "正在打开麦克风…" => "Starting microphone…",
        "麦克风  ·  最长 20 秒" => "Microphone · Up to 20 seconds",
        "音频仅在本机处理。点击麦克风结束录音，点击停止丢弃录音。" => {
            "Audio stays on this device. Click the mic to finish or Stop to discard."
        }
        "无法录音" => "Recording failed",
        "没有听清" => "No speech detected",
        "请靠近麦克风再试一次。" => "Move closer to the microphone and try again.",
        "转写完成" => "Transcription complete",
        "检查文字后，点击「截屏并发送」继续。" => {
            "Review the text, then choose Send screen."
        }
        "已请求复制文字，请在目标窗口粘贴" => {
            "Text copied. Paste it in the target window."
        }
        "语音唤醒已关闭" => "Wake listening off",
        "插件列表已刷新" => "Plugins refreshed",
        "插件偏好已保存" => "Plugin settings saved",
        "Wayland  ·  在设置里开启语音唤醒" => {
            "Wayland · Enable voice activation in Settings"
        }
        "快捷键不可用，请点击麦克风" => "Shortcut unavailable. Click the mic.",
        "或按  ⌘  +  Shift  +  Space" => "Or press ⌘ + Shift + Space",
        "或按  Ctrl  +  Alt  +  Space" => "Or press Ctrl + Alt + Space",
        "语音唤醒已暂停，请检查麦克风" => {
            "Wake listening paused. Check your microphone."
        }
        "已执行 · 可以继续说" => "Done · Listening for the next command",
        "请说指令…" => "Say a command…",
        "正在操作，请稍后再说" => "Busy. Try again in a moment.",
        "设置已保存" => "Settings saved",
        "共享会话已结束" => "Screen sharing ended",
        "请在系统窗口授权，取消不会更改现有设置" => {
            "Grant access in the system dialog or cancel to keep current settings."
        }
        "已连接，本次授权可随时断开" => "Connected. Disconnect at any time.",
        "确认口令不匹配或已过期，已取消" => {
            "Canceled. The confirmation did not match or expired."
        }
        "目标已改变，已取消" | "窗口或控件已改变，已停止" => {
            "Canceled because the target changed."
        }
        "没有这个选项" | "没有找到对应的项目" => "That option is unavailable.",
        "这台电脑没有安装此应用" => "This application is not installed.",
        "应用未能启动" => "Failed to launch the application.",
        "网页尚未就绪或不在前台，请切回网页再试" => {
            "Switch to the page and try again when it is ready."
        }
        "无法判断控件用途，请说出按钮名称"
        | "看不到当前控件，请说出目标名称"
        | "未找到匹配的操作，请说出按钮名称" => "Say the exact name of the button.",
        "页面含敏感操作，请直接说出要点击的控件名称" => {
            "This page has sensitive actions. Name the control to click."
        }
        "请手动完成登录" | "账号、权限或身份验证需本人操作" => {
            "Handle sign-in and permissions manually."
        }
        "请勿向密码框语音输入" | "密码输入框请手动操作" => {
            "Enter passwords manually."
        }
        "不认识这个网址，请说站点名称或搜索词" => {
            "Unknown address. Try a site name or a search."
        }
        "当前页面没有可读控件，请用「打开网页」进入语音浏览器"
        | "没有读到前台控件，请先说「打开网页」或切回应用" => {
            "No accessible controls. Try “open the browser” or switch to the target app."
        }
        "目标与操作不符，已停止" => "The action does not match the target. Stopped.",
        "无法确定搜索结果的顺序，请说出标题" => {
            "Say the title of the search result."
        }
        "目标控件拒绝了操作" => "The control refused the action.",
        "请输入 1 到 360 个字符的单行指令" => "Enter 1–360 characters on one line.",
        "请填写模型名称" => "Enter a model name.",
        "只能沿一个方向移动 1 到 1000 像素" => "Move 1–1000 pixels in one direction.",
        "页面未正常载入" => "The page has not loaded.",
        "请输入 2 至 10 个汉字作为唤醒词" => {
            "Use 2–10 Chinese characters for the wake phrase."
        }
        _ => value,
    }
}
