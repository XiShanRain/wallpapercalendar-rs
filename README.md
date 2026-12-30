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

# 运行单元测试（24 项通过，1 项手动样张导出默认忽略）
cargo test

# 生成 Release 可执行文件
cargo build --release
# 产物：target/release/wallpapercalendar-rs.exe
```

> 说明：`Cargo.toml` 的 `[profile.dev]` 将优化级别设为 2（依赖为 3），因此 debug 构建也保留优化，
> 避免未优化时 CPU 渲染（图片缩放、文字排版、阴影模糊）慢上百倍导致按钮卡顿；代价是首次 debug 编译较慢，
> 后续增量编译仍只需数十秒。

### 运行模式

- **直接双击 / 无参数运行**：检查单实例互斥（`Global\WallPaperCalendarRsSingleInstance`）→ 若已有实例则激活已有主窗口 → 调用 `ShowDesktop()` 显示桌面并打开 360×700 无边框黑色管理窗口（最小 320×400，内容区可纵向滚动）。
- **带任意参数运行（如 `-a`）**：不打开任何窗口，读取配置后执行 `AutoUseProgram()`（按切换频率、顺序/随机方式选择方案并合成壁纸）→ 保存配置后退出。开机自启注册表值格式为 `"<exe路径>" -a`。

## 二、功能覆盖

- **方案管理**：方案列表（每行显示「月历类型 · 壁纸 N 张/纯背景色」、勾选 `Selected`、当前方案 ● 标记、新建 4 类系统模板、复制/删除/导入 `.Pro`、批量导入 `.Prs`、导出当前/全部方案、导出日历图片 PNG、**应用到桌面**、**还原壁纸预览确认面板**）。说明：勾选框 `Selected` 与原版一致，仅用于 Win7 主题幻灯片筛选；桌面当前显示哪张月历由「应用到桌面」生成的壁纸决定。启动程序会自动进入位置预览，桌面上的月历/短语可直接拖动调整；方案行内「设」直接进入该方案的壁纸库页面；编辑器日历类型为「经典 / 横向 / 周 / 纵向」四选一按钮。
- **方案壁纸库**：每个方案维护一组候选壁纸（卡片式列表：缩略图 + 名称 + 所属显示器 + 当前使用标记），点击条目即可设为该显示器当前背景；**＋ 添加壁纸**（支持一次多选，复制进 `assets/` 并自动选用第一张）、**换**（更换该项图片并同步当前背景）、**删**（移出列表，删除当前壁纸时自动改用同显示器下一张候选）、**清除当前选用**（改为纯背景色但保留列表项）。旧配置中已选图片在加载时自动迁入壁纸库（UUID 文件名显示为「壁纸 XXXX」）。
- **主副屏分别设置壁纸**：壁纸页顶部以并排标签展示所有显示器（`1 主屏（N）` / `2 副屏（N）`，主屏固定排第一，括号内为该屏壁纸数量），点击标签切换要编辑的屏幕；下方壁纸列表只显示当前屏幕的壁纸，`＋ 添加壁纸`、选用、换图、删除、清除当前选用都只作用于当前屏幕；当前屏幕的背景色、拉伸/保持尺寸/保持比例及对齐也分别保存在 `Wallpaper.monitor_settings`，合成与预览时按显示器逐台取各自设置。
- **方案设置页**：方案信息、壁纸设置（主/副屏标签切换、方案壁纸库、原生颜色对话框选背景色、拉伸/保持尺寸/保持比例及 10 项或 6 项中文对齐名称）、4 种月历各自的显示开关/星期顺序/星期样式/农历位置/显示区间、节日短语与心情短语、阴影设置（颜色、半径、距离、角度、透明度、层数），全部接 Windows 原生 `ChooseFontW`（含颜色与粗斜体）和 `ChooseColorW` 对话框。
- **原始壁纸备份与还原确认面板**：首次应用月历壁纸前，自动把各显示器原始壁纸**文件快照**复制到 `<exe名>.wallpaper_backup_files/`，并把备份时间、显示器描述、分辨率、原始路径写入 `<exe名>.wallpaper_backup.json`；点击「还原壁纸」先弹出遮罩确认面板，逐个显示器展示原始壁纸缩略图、分辨率、文件名、原始路径与备份时间，确认后才还原（兼容旧版纯 `Vec<(设备ID, 路径)>` 备份文件）。
- **桌面位置预览（P5）**：启动后自动备份当前各显示器壁纸并替换为仅背景临时壁纸 `MyWallPaperTmp_<i>.bmp`；月历/心情短语/节日短语各为一个顶层底部 `WS_EX_LAYERED | WS_EX_NOACTIVATE` 浮窗（`UpdateLayeredWindow` 预乘 BGRA 绘制，透明像素 alpha 置 1 保证整块可命中），按住可直接拖动移动、拖四边/四角缩放（8 向命中，最小 40×40），跨显示器自动判定归属并实时写回配置；点「应用到桌面」结束预览并把调整后的位置/尺寸固化为最终壁纸，退出程序/关闭预览则还原原壁纸。预览的壁纸合成、月历/短语绘制、BMP 写盘与设置桌面壁纸全部在后台预览线程完成，主线程只负责移动/更新分层窗口，拖动缩放与参数调整不会卡住界面。
- **节日管理**：系统节日组（法定假日：元旦节、劳动节、国庆节）与用户节日组（增删改、启用勾选、过期状态显示、导入导出 `.fg`、过期自动删除标记、倒计时开关与最大天数）。
- **系统设置**：开机自启（写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\WallPaperMonthlyCalendar`）、切换频率（不自动/每天/每周/每月/每次开机）与方式（顺序/随机）、0 点计划任务（`schtasks.exe`，任务名 `WallPaperMonthlyCalendar`）、离开时窗口透明度、Win7 主题幻灯片（生成 `壁纸月历.theme` 并批量渲染 `Selected` 方案）、检查更新（拉取 Gitee `version.xml`）、清除使用痕迹。

- **界面响应与性能优化**：
  - 主线程只处理 GPUI 交互与轻量窗口操作；预览壁纸/月历/短语渲染、`应用到桌面` 合成与写盘、主题幻灯片生成、计划任务、检查更新、还原原始壁纸、缩略图生成全部放到后台线程，完成后由约 30ms 的一次统一轮询把结果写回状态并刷新界面。
  - 预览后台线程对连续快速点击只渲染最新的方案状态（中间状态直接丢弃）；仅当壁纸实际生效设置变化时才重新合成壁纸，仅当元素配置/尺寸/阴影/日期变化时才重绘对应元素，位置移动只同步窗口不重绘。
  - 渲染缓存（`render/cache.rs`）缓存已解码源图与已缩放结果，反复切换对齐/布局或刷新预览不再重复解码与缩放；文字排版只 shaping 一次并复用缓存字体族查询；缩略图缓存未命中时在后台单线程队列生成，列表先显示占位符。
  - 预览会话与后台任务互斥保护壁纸还原：退出预览/关闭程序会等待当前后台渲染步骤结束（可被取消标志中断）后再还原原壁纸、清理临时文件。

## 三、文件与数据位置

| 项目 | 路径 / 格式 |
| --- | --- |
| 主配置文件 | `<exe名>.cfg`（与 exe 同目录，UTF-8 JSON） |
| 旧数据文件迁移 | `MonthCander.sdt`（仅当内容是 JSON 时读取；退出保存后删除该文件） |
| 导入导出 | `.Pro`（单方案）、`.Prs`（方案集 `Programs`）、`.fg`（节日组）——全部 UTF-8 JSON，导入方案自动重分配 UUID |
| 方案图片资源 | `<exe目录>/assets/`，配置中保存相对路径 |
| 壁纸缩略图缓存 | `<exe目录>/thumb_cache/`（按源路径+大小+修改时间哈希命名，可随时删除后自动重建） |
| 原始壁纸备份元数据 | `<exe名>.wallpaper_backup.json`（含备份时间、显示器描述、分辨率、原始路径、快照文件名） |
| 原始壁纸文件快照 | `<exe目录>/<exe名>.wallpaper_backup_files/` |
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
├── storage/                # 持久化与缩略图缓存
│   ├── json_store.rs       # JSON 读写、图片入库（assets/）、导入导出、路径解析
│   └── thumbs.rs           # 壁纸缩略图缓存（thumb_cache/）
├── render/                 # CPU 离屏渲染引擎
│   ├── canvas.rs           # tiny-skia 图形绘制 + cosmic-text/swash 字形光栅化
│   ├── lunar.rs            # 农历、干支、生肖、闰月、24 节气（1900–2049 位表）
│   ├── shadow.rs           # 高斯模糊阴影（Q=radius/2，*1000 归一化）、双三次缩放
│   ├── calendar_classic.rs / calendar_horizontal.rs / calendar_week.rs / calendar_vertical.rs
│   ├── cache.rs            # 已解码源图与已缩放结果的内存缓存
│   ├── phrase.rs / wallpaper.rs / compose.rs
├── system/                 # Win32 系统层
│   ├── wallpaper_win.rs    # IDesktopWallpaper COM + SystemParametersInfoW 回退、ShowDesktop
│   ├── backup.rs           # 原始壁纸文件快照备份、旧格式兼容、缩略信息与还原
│   ├── monitors.rs / registry.rs / scheduler.rs / single_instance.rs
│   ├── theme.rs / autostart.rs / dialogs.rs
│   └── mod.rs（shell_open：ShellExecuteW 打开 .theme 与 URL）
└── ui/                     # GPUI 0.3.0 界面
    ├── root.rs / state.rs / widgets.rs / text_input.rs
    ├── program_list.rs / program_editor.rs / festival_manage.rs / system_settings.rs
    ├── restore_panel.rs    # 还原壁纸预览确认覆盖层
    └── preview.rs          # Win32 分层浮窗桌面预览会话
```

## 五、测试与目视样张

- `cargo test`：覆盖农历正月初一/闰二月/干支生肖/24 节气、2023–2027 节假日与调休补班、节日跨月/跨年最近日期与倒计时天数（含修正 C# `GetRecentDate` 内层 `y++` 死循环 bug 的回归测试）、JSON 持久化往返与 `.Pro/.Prs/.fg` 导入导出及导入重分配 UUID、三种壁纸布局变换、4 种月历 1280×720 合成与阴影差异、顺序/随机轮换、预览拖动/缩放几何、预览刷新不误删临时壁纸、方案壁纸库迁移与增选换删、主屏残留设备键归一化、多显示器与桌面壁纸 ID 唯一匹配、原始壁纸旧版/快照备份解析与缩略图缓存。
- 目视样张导出（输出到 `target/sample_renders/sample_*.png`）：

  ```bash
  cargo test export_sample_wallpapers -- --ignored
  ```

## 六、与 C# 原版的已知差异说明

1. 字体光栅化由 GDI+（`Graphics.DrawString`）改为 `cosmic-text` + `swash`，字体家族/字号/粗斜体/颜色一致，但像素级字形边缘与 GDI+ 略有差异；农历月历列宽/行高按 C# 的测量逻辑与 `_BaseSize=12` 计算。
2. 修正了 C# `Festival.GetRecentDate` 内层循环写成 `y++` 导致跨年查找逻辑错误的缺陷，改为 `m += 1`。
3. C# 原版 `EnabledSysFextivals` 从不回填导致每次启动都把系统节日 `Enabled` 重置为 `false`；本复刻在首次为空时以已持久化的 `Enabled` 状态回填，并在勾选时同步维护该列表，保证法定假日默认启用且重启后保持用户选择。
4. **方案壁纸库为新增能力**：C# 原版每个方案每显示器只保存一张图片；本复刻在 `Wallpaper` 中新增 `library` 字段（旧配置缺省为空，加载时自动从当前图片迁移）以支持候选壁纸列表与添加/换图/删除/选用。删除列表项不会删除 `assets/` 中已复制的图片文件（避免误删被其它方案引用的资源）。
5. 修正原复刻中「保持尺寸 / 保持比例」对齐字段错位：`KeepSize` 现正确循环 `wallpaper_alignment`（10 项含平铺），`KeepProportion` 循环 `wallpaper_alignment_geometric`（6 项），与 `render/wallpaper.rs::trans_and_size` 的实际取值一致。
