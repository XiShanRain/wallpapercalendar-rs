# 壁纸月历 3 — Rust + GPUI 0.3.0 复刻版

对原 C# 开源项目 [wallpapercalendar](https://gitee.com/zmr689/wallpapercalendar)（版本 3.7.0.0，GPLv3）的 **Rust + GPUI 0.3.0** 复刻。项目与原版 `WallPaperCalendar3/` 并列位于 `wallpapercalendar-rs/`，许可证为 **GPL-3.0-only**。

它不是常驻桌面的日历软件，而是把月历、农历、节气、法定节假日/调休、心情短语与自定义节日倒计时叠加到壁纸图片上，并设为 Windows 桌面壁纸；关闭管理窗口后不占用后台内存，靠开机 `-a` 参数与 0 点计划任务静默刷新和轮换。

## 一、构建与运行

### 环境要求

- Windows 10 / Windows 11（`IDesktopWallpaper` COM 多显示器；Win7 走 `SystemParametersInfoW` 与 `.theme` 幻灯片）
- 稳定版 Rust **1.99.0+**（开发验证版本：`rustc 1.99.0` stable，无需 nightly）
- 已配置 MSVC 链接器（Visual Studio Build Tools C++ 工作负载）

### 为什么 `vendor/` 下有两个本地补丁包

`gpui 0.3.0` 发布时依赖了当时在 Rust 尚未稳定的两个标准库接口（在稳定版 Rust 1.99.0 上仍报 E0658）：

1. `gpui-macros 0.3.0` 的 `derive_inspector_reflection.rs` 使用了 `str::trim_prefix`；
2. `gpui 0.3.0` 的 `src/app.rs` 使用了 `std::mem::DropGuard`。

本项目将这两个 crate 的源码复制到 `vendor/gpui-macros` 与 `vendor/gpui`，**仅做等价替换**（`line.trim_prefix(' ')` → `line.strip_prefix(' ')`；手写 `GpuiDropGuard` 包装 `(Lease<T>, &mut App)` 并在 `Drop` 中执行原闭包），其余代码与官方 0.3.0 完全一致，并通过 `Cargo.toml` 的 `[patch.crates-io]` 引入。

另外 `.cargo/config.toml` 配置了 `rsproxy.cn` 稀疏镜像，避免国内直连 crates.io 索引超时。

### 编译命令

```bash
cd wallpapercalendar-rs

# 检查（0 警告通过）
cargo check

# 运行单元测试（18 项通过，1 项手动样张导出默认忽略）
cargo test

# 生成 Release 可执行文件
cargo build --release
# 产物：target/release/wallpapercalendar-rs.exe
```

### 运行模式

- **直接双击 / 无参数运行**：检查单实例互斥（`Global\WallPaperCalendarRsSingleInstance`）→ 若已有实例则激活已有主窗口 → 调用 `ShowDesktop()` 显示桌面并打开 300×640 无边框黑色管理窗口（最小 280×360，内容区可纵向滚动）。
- **带任意参数运行（如 `-a`）**：不打开任何窗口，读取配置后执行 `AutoUseProgram()`（按切换频率、顺序/随机方式选择方案并合成壁纸）→ 保存配置后退出。开机自启注册表值格式为 `"<exe路径>" -a`。

## 二、功能覆盖

- **方案管理**：方案列表（勾选 `Selected`、当前方案 ● 标记、新建 4 类系统模板、复制/删除/导入 `.Pro`、批量导入 `.Prs`、导出当前/全部方案、导出日历图片 PNG、**应用到桌面**、**一键还原原桌面壁纸**）。说明：勾选框 `Selected` 与原版一致，仅用于 Win7 主题幻灯片筛选；桌面当前显示哪张月历由「应用到桌面」生成的壁纸决定。启动程序会自动进入位置预览，桌面上的月历/短语可直接拖动调整；编辑器日历类型为「经典 / 横向 / 周 / 纵向」四选一按钮。
- **方案设置页**：方案信息、壁纸设置（逐显示器选图/清除/原生颜色对话框选背景色/拉伸、保持尺寸、保持比例及 10 项或 6 项对齐）、4 种月历各自的显示开关/星期顺序/星期样式/农历位置/显示区间、节日短语与心情短语、阴影设置（颜色、半径、距离、角度、透明度、层数），全部接 Windows 原生 `ChooseFontW`（含颜色与粗斜体）和 `ChooseColorW` 对话框。
- **桌面位置预览（P5）**：启动后自动备份当前各显示器壁纸并替换为仅背景临时壁纸 `MyWallPaperTmp_<i>.bmp`；月历/心情短语/节日短语各为一个顶层底部 `WS_EX_LAYERED | WS_EX_NOACTIVATE` 浮窗（`UpdateLayeredWindow` 预乘 BGRA 绘制，透明像素 alpha 置 1 保证整块可命中），按住可直接拖动移动、拖四边/四角缩放（8 向命中，最小 40×40），跨显示器自动判定归属并实时写回配置；点「应用到桌面」结束预览并把调整后的位置/尺寸固化为最终壁纸，退出程序/关闭预览则还原原壁纸。
- **节日管理**：系统节日组（法定假日：元旦节、劳动节、国庆节）与用户节日组（增删改、启用勾选、过期状态显示、导入导出 `.fg`、过期自动删除标记、倒计时开关与最大天数）。
- **系统设置**：开机自启（写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\WallPaperMonthlyCalendar`）、切换频率（不自动/每天/每周/每月/每次开机）与方式（顺序/随机）、0 点计划任务（`schtasks.exe`，任务名 `WallPaperMonthlyCalendar`）、离开时窗口透明度、Win7 主题幻灯片（生成 `壁纸月历.theme` 并批量渲染 `Selected` 方案）、检查更新（拉取 Gitee `version.xml`）、清除使用痕迹。

## 三、文件与数据位置

| 项目 | 路径 / 格式 |
| --- | --- |
| 主配置文件 | `<exe名>.cfg`（与 exe 同目录，UTF-8 JSON） |
| 旧数据文件迁移 | `MonthCander.sdt`（仅当内容是 JSON 时读取；退出保存后删除该文件） |
| 导入导出 | `.Pro`（单方案）、`.Prs`（方案集 `Programs`）、`.fg`（节日组）——全部 UTF-8 JSON，导入方案自动重分配 UUID |
| 方案图片资源 | `<exe目录>/assets/`，配置中保存相对路径 |
| 生成的桌面壁纸 | `%USERPROFILE%\Documents\壁纸月历\MyWallPaperNew_<i>.bmp`（32 位 BMP） |
| Win7 主题文件 | `%USERPROFILE%\Documents\壁纸月历\壁纸月历.theme` |
| 自启注册表 | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` → `WallPaperMonthlyCalendar` |

**不兼容原 C# `.NET BinaryFormatter` 二进制配置**（已确认决策），首次运行自动创建含「法定假日」节日组的默认配置。

## 四、源码目录结构

```text
src/
├── main.rs                 # 入口：参数分流（-a 静默 / GUI）、单实例、窗口创建
├── model/                  # 数据模型、全部枚举整数值、农历无关的纯配置与默认模板
│   ├── enums.rs / color.rs / festival.rs / holiday.rs
│   ├── element.rs / calendar.rs / program.rs
├── storage/json_store.rs   # JSON 读写、图片入库（assets/）、导入导出、路径解析
├── render/                 # CPU 离屏渲染引擎
│   ├── canvas.rs           # tiny-skia 图形绘制 + cosmic-text/swash 字形光栅化
│   ├── lunar.rs            # 农历、干支、生肖、闰月、24 节气（1900–2049 位表）
│   ├── shadow.rs           # 高斯模糊阴影（Q=radius/2，*1000 归一化）、双三次缩放
│   ├── calendar_classic.rs / calendar_horizontal.rs / calendar_week.rs / calendar_vertical.rs
│   ├── phrase.rs / wallpaper.rs / compose.rs
├── system/                 # Win32 系统层
│   ├── wallpaper_win.rs    # IDesktopWallpaper COM + SystemParametersInfoW 回退、备份还原、ShowDesktop
│   ├── monitors.rs / registry.rs / scheduler.rs / single_instance.rs
│   ├── theme.rs / autostart.rs / dialogs.rs
│   └── mod.rs（shell_open：ShellExecuteW 打开 .theme 与 URL）
└── ui/                     # GPUI 0.3.0 界面
    ├── root.rs / state.rs / widgets.rs / text_input.rs
    ├── program_list.rs / program_editor.rs / festival_manage.rs / system_settings.rs
    └── preview.rs          # Win32 分层浮窗桌面预览会话
```

## 五、测试与目视样张

- `cargo test`：覆盖农历正月初一/闰二月/干支生肖/24 节气、2023–2027 节假日与调休补班、节日跨月/跨年最近日期与倒计时天数（含修正 C# `GetRecentDate` 内层 `y++` 死循环 bug 的回归测试）、JSON 持久化往返与 `.Pro/.Prs/.fg` 导入导出及导入重分配 UUID、三种壁纸布局变换、4 种月历 1280×720 合成与阴影差异、顺序/随机轮换。
- 目视样张导出（输出到 `target/sample_renders/sample_*.png`）：

  ```bash
  cargo test export_sample_wallpapers -- --ignored
  ```

## 六、与 C# 原版的已知差异说明

1. 字体光栅化由 GDI+（`Graphics.DrawString`）改为 `cosmic-text` + `swash`，字体家族/字号/粗斜体/颜色一致，但像素级字形边缘与 GDI+ 略有差异；农历月历列宽/行高按 C# 的测量逻辑与 `_BaseSize=12` 计算。
2. 修正了 C# `Festival.GetRecentDate` 内层循环写成 `y++` 导致跨年查找逻辑错误的缺陷，改为 `m += 1`。
3. C# 原版 `EnabledSysFextivals` 从不回填导致每次启动都把系统节日 `Enabled` 重置为 `false`；本复刻在首次为空时以已持久化的 `Enabled` 状态回填，并在勾选时同步维护该列表，保证法定假日默认启用且重启后保持用户选择。
