# 写一个声羽插件

打开「插件 → 新建插件」，在弹出的目录中找到 `my-1.rhai` 或更新编号的文件。用下面两行替换内容，保存为 UTF-8。回到插件页刷新列表，打开开关，再点「试一试」。内置的三个示例由程序首次创建，新增文件默认关闭。

```rhai
// {"name":"会议标题","trigger":"会议","about":"输入带前缀的会议主题","permissions":["type","answer"]}
if arg == "" { [answer("请说出会议主题")] } else { [write("【会议】" + arg)] }
```

输入「会议 项目例会」会生成「输入【会议】项目例会」的预览。使用 `voxwing plan "会议 项目例会"` 也能检查 JSON 结果，不会执行操作。

第一行必须是 `//` 加一行 JSON。`name` 和 `trigger` 各最多 24 字，`about` 最多 84 字。`arg` 为移除触发词和两端空白后的文字。触发词按前缀匹配。若多个已启用插件同时匹配，声羽会提示解决冲突。本地内置指令优先。设置中的启用状态以文件名为准，替换已启用的同名脚本会沿用原状态。

| 用法 | 清单权限 | 范围 |
| --- | --- | --- |
| `answer("文本")` | `answer` | 单独返回简短答复，不执行系统操作 |
| `write(arg)` | `type` | 单行 1 到 240 字 |
| `key("find")` | `key` | 仅限下列键名 |
| `scroll(4)` | `scroll` | 正数向下，负数向上，幅度 1 到 12 |
| `move_pointer(dx, dy)` | `pointer` | 水平或垂直移动 1 到 1000 像素，须单独返回 |
| `left_click()`、`right_click()`、`double_click()` | `pointer` | 在当前指针位置点击，须单独返回 |
| `open_url("https://example.com/?q=" + encode(arg))` | `open` | 单独打开一个 HTTPS 网址。`encode` 对查询参数编码 |

手动工作台对插件结果进行预览。语音唤醒后，普通动作直接执行，重要操作由宿主要求单独确认。创建并启用 `nudge.rhai` 后说「小羽小羽，微调左边」，鼠标将左移 6 像素。

```rhai
// {"name":"微调左边","trigger":"微调左边","about":"让指针向左微调 6 像素","permissions":["pointer"]}
[move_pointer(-6, 0)]
```

允许的键名为 `copy`、`paste`、`select_all`、`undo`、`find`、`new_tab`、`next_tab`、`prev_tab`、`reload`、`zoom_in`、`zoom_out`、`page_up`、`page_down`、`home`、`end`、`escape`、`tab`、`left`、`right`、`up`、`down`、`backspace`、`space`、`enter`。

每个脚本最多 16 KiB，单次求值限制 12,000 次操作。结果须为 1 到 5 个动作组成的数组。脚本没有直接截图、发送输入、读写文件、网络或进程接口。插件在面板进程内求值，有运行限制但没有独立的操作系统沙箱。请核对脚本内容、权限及预览中的实际网址。


## English triggers

English plugin triggers match whole words at the beginning of a command, ignoring ASCII letter case. Arguments retain their original case when typed. The English speech model produces lowercase text.

```rhai
// {"name":"Nudge left","trigger":"nudge left","about":"Move the pointer left six pixels","permissions":["pointer"]}
[move_pointer(-6, 0)]
```

Open **Plugins → New plugin**, replace the sample with this script, refresh and enable it. Check the plan with `./voxwing plan "nudge left"` before speaking the command. Existing scripts keep their original names and trigger language.
