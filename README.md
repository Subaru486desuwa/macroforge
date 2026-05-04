# macroforge

> 终端版"按键精灵" + 鼠标连点器，纯 Rust + TUI，跨平台 (macOS / Linux / Windows)

把全局键鼠操作录制成宏文件，按时间轴回放；同时内置一个支持 CPS / 抖动 / 固定坐标 / 限定次数的鼠标连点器。一切在 ratatui TUI 里完成。

## 技术栈

| 组件 | 作用 |
| ---- | ---- |
| [`rdev`](https://crates.io/crates/rdev) | 全局键鼠事件**监听**（录制） |
| [`enigo`](https://crates.io/crates/enigo) | 跨平台键鼠**模拟**（回放、连点） |
| [`ratatui`](https://crates.io/crates/ratatui) + [`crossterm`](https://crates.io/crates/crossterm) | TUI 渲染与终端事件 |
| [`crossbeam-channel`](https://crates.io/crates/crossbeam-channel) | 录制/回放后台线程到 TUI 的事件管道 |
| `serde` / `serde_json` | 宏文件 JSON 序列化 |

## 构建

```bash
cargo build --release
./target/release/mforge     # 启动 TUI
```

开发态：

```bash
cargo run
```

## 平台权限

### macOS

首次运行会被系统拦截，需要在 **系统设置 → 隐私与安全性** 里**两个开关都开**：

1. **辅助功能 (Accessibility)** — 让 enigo 能模拟键鼠
2. **输入监控 (Input Monitoring)** — 让 rdev 能监听全局事件

把当前终端 (Terminal / iTerm2 / Ghostty / VS Code) 加进去并勾选，重启程序生效。

### Linux

- X11：开箱即用
- Wayland：rdev 在 Wayland 下监听受限，目前只在 X11 下完整可用
- WSL2：可编译，但需要 WSLg + X11；监听的是 WSL 内部窗口事件，不能跨到 Windows 主机

### Windows

无需特殊权限。

## 使用

启动后看到主菜单，方向键选择，回车确认：

```
macroforge · 终端按键精灵 + 鼠标连点器

  ▶ 录制宏 (Record)
    回放宏 (Play)
    鼠标连点 (Auto Clicker)
    退出 (Quit)
```

### 录制宏

1. 主菜单选 `录制宏` → 3 秒倒计时 → **切换到目标窗口**
2. 操作鼠标键盘，TUI 实时显示事件计数
3. 按 **F8**（默认停止热键）结束录制
4. 输入文件名，回车保存。文件落在 `~/.config/macroforge/macros/<name>.json`

> 录制中**不要在终端按 ESC**——那会被记录进宏。F8 是 rdev 在系统层捕获的，触发后会被自动剔除。

### 回放宏

1. 主菜单选 `回放宏` → 列表里 ↑/↓ 选宏 → Enter
2. 配置回放参数：
   - **速度倍数** (0.1× – 10×)
   - **循环次数** (1 – 9999)
3. Enter 开始 → 进度条显示当前事件
4. ESC 中断

### 鼠标连点器

主菜单选 `鼠标连点` → 配置：

| 字段 | 调整方式 |
| ---- | -------- |
| 鼠标按键 | ←/→ 切换 Left/Middle/Right |
| 点击间隔 (ms) | ←/→ 步进 5–25 ms |
| 抖动 (ms) | ←/→ 让间隔在 ±jitter 范围内随机 |
| 固定坐标 | 直接输入 `x,y`；留空 = 跟随当前光标 |
| 最大点击次数 | ←/→ 步进；归零 = 无限 |

Enter 启动，ESC 停止。

CPS = `1000 / interval_ms`（10 ms = 100 CPS）。

## 宏文件格式

```jsonc
{
  "name": "demo",
  "schema_version": 1,
  "platform": "macos",
  "created_at": "2026-05-04T14:20:13+08:00",
  "duration_ms": 4520,
  "events": [
    { "t_ms": 0,    "kind": { "type": "mouse_move",    "x": 512.0, "y": 384.0 } },
    { "t_ms": 250,  "kind": { "type": "button_press",  "button": "left" } },
    { "t_ms": 320,  "kind": { "type": "button_release","button": "left" } },
    { "t_ms": 1100, "kind": { "type": "key_press",     "key": "KeyA" } },
    { "t_ms": 1180, "kind": { "type": "key_release",   "key": "KeyA" } },
    { "t_ms": 4520, "kind": { "type": "wheel",         "dx": 0, "dy": -3 } }
  ]
}
```

- `t_ms`：相对录制起点的毫秒时间戳
- `kind.type`：`key_press` / `key_release` / `mouse_move` / `button_press` / `button_release` / `wheel`
- 键名沿用 `rdev::Key` 的 Debug 名（`KeyA`、`Num1`、`F8`、`ShiftLeft`、`Space` 等）

可以手写宏 JSON 让回放器跑——`schema_version=1` 之后的版本会保持向后兼容。

## 设计要点 / 已知限制

- **录制时高频 `MouseMove` 节流**：每 8 ms 至多采样一条，避免几十 KB/s 的事件洪流。鼠标轨迹略有阶梯感，但回放视觉无差异。
- **rdev 的 `listen` 没有干净停止 API**：当前实现用原子标志位让回调早退；监听线程会在进程结束时随之退出。多次录制不会泄漏 channel，但底层线程会复用一次启动后的 RunLoop。
- **键映射不是 1:1**：`rdev::Key` 与 `enigo::Key` 不完全对应，常用键（字母 / 数字 / F 键 / 修饰键 / 方向 / Tab / Esc / Space / 标点）已映射，冷门键（如 `Insert` 在某些后端）会被忽略。
- **macOS 子线程 `listen`**：rdev 0.5 已支持子线程启动 RunLoop；如果发现录制收不到事件，多半是权限问题，不是线程问题。

## 路线图

- [ ] 宏编辑器：在 TUI 里直接增删 / 调整 t_ms / 改变事件类型
- [ ] 全局热键暂停回放
- [ ] 录制后自动剔除"切回终端"的尾部抖动事件
- [ ] CLI 子命令模式（`mforge record name.json` / `mforge play name.json`）便于脚本化

## 致谢

参考过的开源项目：

- [rusty-autoclicker](https://github.com/MrTanoshii/rusty-autoclicker) — 纯 Rust 自动点击器
- [macro-recorder (rdev)](https://github.com/kant-github/macro-recorder) — 基于 rdev 的录制器
- [CrossMacro](https://github.com/alper-han/CrossMacro) — 跨平台宏录制 + 编辑

## License

MIT
