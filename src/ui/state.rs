//! GPUI 管理界面全局状态与业务操作

use crate::model::{
    CalendarConfig, ClassicCalendar, EnumSwitchingFrequency, EnumSwitchingMode, Festival,
    FestivalPhrase, Festivals, HorizontalCalendar, MoodPhrase, Program, ProgramInfo, ProgramsGroup,
    VerticalCalendar, WeekCalendar, system_template_programs,
};
use crate::storage::{Paths, current_user, load_config, save_config, store_image};
use crate::system::autostart::apply_program;
use crate::system::monitors::{device_display_label, enumerate_monitors};
use crate::system::registry::set_autorun;
use crate::system::scheduler::{create_midnight_task, delete_task};
use crate::system::theme;
use crate::ui::preview::{PreviewChange, PreviewElementKind, PreviewLayout, PreviewSession};
use anyhow::Result;
use chrono::Local;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// 后台线程完成后回到主线程执行的回调（用于把结果写回 AppState）
pub type MainCallback = Box<dyn FnOnce(&mut AppState) + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Programs,
    Festivals,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramView {
    List,
    Editor,
    NewDialog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorSection {
    Info,
    Wallpaper,
    Calendar,
    FestivalPhrase,
    MoodPhrase,
    Shadow,
}

/// 还原壁纸确认面板中的一条显示器备份信息
#[derive(Debug, Clone)]
pub struct RestorePanelItem {
    pub label: String,
    pub dimensions: String,
    pub file_name: String,
    pub source_path: String,
    pub thumb: Option<std::path::PathBuf>,
    pub thumb_pending: bool,
    pub available: bool,
}

/// 还原壁纸确认面板状态：先在面板中预览缩略图与来源，确认后再还原
#[derive(Debug, Clone, Default)]
pub struct RestorePanelState {
    pub backup_time: String,
    pub legacy: bool,
    pub items: Vec<RestorePanelItem>,
}

/// 全局状态：通过 `cx.update_global` 修改并 `cx.refresh_windows` 重绘
impl gpui::Global for AppState {}

/// 退出时自动还原预览并保存配置
impl Drop for AppState {
    fn drop(&mut self) {
        self.stop_preview();
        // 对应 C# App.OnExit：按 Preferences.AutoRun 同步开机自启注册表项并保存配置
        let auto_run = self.programs().map(|p| p.preferences.auto_run).unwrap_or(false);
        let exe = self.exe_path();
        let _ = crate::system::registry::set_autorun(&exe, auto_run);
        let _ = self.save();
    }
}

pub struct AppState {
    pub paths: Paths,
    pub group: ProgramsGroup,
    pub user: String,
    pub tab: Tab,
    pub program_view: ProgramView,
    pub editor_section: EditorSection,
    pub cur_index: Option<usize>,
    pub monitor_index: usize,
    pub festival_group_index: usize,
    pub festival_index: Option<usize>,
    pub message: Option<String>,
    pub new_template_index: usize,
    pub new_name: String,
    pub festival_form: Option<Festival>,
    pub festival_name_buffer: String,
    pub festival_edit_index: Option<usize>,
    pub preview: Option<PreviewSession>,
    pub restore_panel: Option<RestorePanelState>,
    pub applying: bool,
    pub theme_busy: bool,
    pub checking_update: bool,
    bg_tx: Sender<MainCallback>,
    bg_rx: Receiver<MainCallback>,
    save_dirty: bool,
    last_save: Instant,
}

impl AppState {
    pub fn new(paths: Paths) -> Result<Self> {
        let group = load_config(&paths)?;
        let user = current_user();
        let cur_index = {
            let programs = group.cur_user_programs(&user).map(|p| (p.last_program_id.clone(), p.programs.len()));
            match programs {
                Some((last_id, len)) if len > 0 => {
                    let found = if last_id.is_empty() { None } else {
                        group.cur_user_programs(&user).and_then(|p| p.programs.iter().position(|x| x.id == last_id))
                    };
                    // 从未应用过方案时默认选中第一个，便于直接调整位置/应用
                    Some(found.unwrap_or(0))
                }
                _ => None,
            }
        };
        let (bg_tx, bg_rx) = mpsc::channel();
        Ok(Self {
            paths,
            group,
            user,
            tab: Tab::Programs,
            program_view: ProgramView::List,
            editor_section: EditorSection::Info,
            cur_index,
            monitor_index: 0,
            festival_group_index: 0,
            festival_index: None,
            message: None,
            new_template_index: 0,
            new_name: String::new(),
            festival_form: None,
            festival_name_buffer: String::new(),
            festival_edit_index: None,
            preview: None,
            restore_panel: None,
            applying: false,
            theme_busy: false,
            checking_update: false,
            bg_tx,
            bg_rx,
            save_dirty: false,
            last_save: Instant::now(),
        })
    }

    pub fn programs_mut(&mut self) -> Option<&mut crate::model::Programs> {
        self.group.users.get_mut(&self.user)
    }

    pub fn programs(&self) -> Option<&crate::model::Programs> {
        self.group.cur_user_programs(&self.user)
    }

    pub fn cur_program(&self) -> Option<&Program> {
        self.programs()?.programs.get(self.cur_index?)
    }

    pub fn cur_program_mut(&mut self) -> Option<&mut Program> {
        let idx = self.cur_index?;
        self.programs_mut()?.programs.get_mut(idx)
    }

    pub fn is_current_in_use(&self) -> bool {
        let Some(p) = self.cur_program() else { return false };
        self.programs()
            .map(|ps| !ps.last_program_id.is_empty() && ps.last_program_id == p.id)
            .unwrap_or(false)
    }

    pub fn save(&self) -> Result<()> {
        save_config(&self.paths, &self.group)
    }

    pub fn notify_msg(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
    }

    /// 在后台线程执行耗时工作，工作结束后把一段回调送回主线程（由 `poll_background` 执行）。
    /// 闭包内只能使用可 `Send` 的快照数据，不能触碰 GPUI 或 `AppState`。
    pub fn spawn_bg<F>(&self, work: F)
    where
        F: FnOnce() -> MainCallback + Send + 'static,
    {
        let tx = self.bg_tx.clone();
        let _ = std::thread::Builder::new()
            .name("wpc-task".into())
            .spawn(move || {
                let cb = work();
                let _ = tx.send(cb);
            });
    }

    fn drain_bg(&mut self) -> bool {
        let mut cbs: Vec<MainCallback> = Vec::new();
        while let Ok(cb) = self.bg_rx.try_recv() {
            cbs.push(cb);
        }
        if cbs.is_empty() {
            return false;
        }
        for cb in cbs {
            cb(self);
        }
        true
    }

    /// 主线程定时轮询（约 30ms 一次）：取回预览拖动结果、预览渲染结果、后台任务回调与缩略图结果。
    /// 所有重 CPU 工作都在后台线程，因此 UI 点击始终即时响应。
    pub fn poll_background(&mut self) -> bool {
        let mut changed = false;

        // 1) 预览浮窗拖动/缩放产生的坐标与尺寸变更
        let pending = self
            .preview
            .as_ref()
            .and_then(|p| p.shared.lock().ok().map(|mut m| std::mem::take(&mut m.pending)))
            .unwrap_or_default();
        if !pending.is_empty() {
            self.apply_preview_changes(pending);
            self.save_dirty = true;
            // 提交后台重绘任务（位置变化只同步窗口，尺寸变化才会真正重绘）
            self.refresh_preview();
            changed = true;
        }
        if self.save_dirty && self.last_save.elapsed() >= Duration::from_millis(250) {
            let _ = self.save();
            self.save_dirty = false;
            self.last_save = Instant::now();
        }

        // 2) 后台预览线程渲染完成的图像/壁纸结果
        if let Some(mut session) = self.preview.take() {
            let layout = self.cur_program().map(PreviewLayout::from_program);
            let did = session.poll(layout.as_ref());
            self.preview = Some(session);
            changed |= did;
        }

        // 3) 其他后台任务（应用壁纸、主题、还原、计划任务、检查更新等）
        if self.drain_bg() {
            changed = true;
        }

        // 4) 缩略图后台生成完成
        if crate::storage::thumbs::take_updated() {
            if self.restore_panel.is_some() {
                self.open_restore_panel();
            }
            changed = true;
        }
        changed
    }

    /// 新建方案：克隆系统模板，设置名称及各显示器壁纸
    pub fn create_program(&mut self, name: &str, wallpapers: &[(String, String)]) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            anyhow::bail!("方案名称不能为空！");
        }
        for (_, path) in wallpapers {
            if !path.is_empty() && !std::path::Path::new(path).is_file() {
                anyhow::bail!("{path}不是有效的壁纸文件！");
            }
        }
        let templates = system_template_programs(&self.user);
        let mut program = templates
            .get(self.new_template_index)
            .cloned()
            .unwrap_or_else(|| templates.first().cloned().unwrap());
        program.name = name.to_string();
        program.program_info = ProgramInfo {
            name: name.to_string(),
            author: self.user.clone(),
            description: String::new(),
            create_time: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        };
        for (device, path) in wallpapers {
            if path.is_empty() {
                continue;
            }
            let rel = store_image(&self.paths, std::path::Path::new(path))?;
            if device.is_empty() {
                program.wallpaper.image_path = Some(rel);
            } else {
                program.wallpaper.get_or_create_monitor_setting(device).image_path = Some(rel);
            }
        }
        program.wallpaper.ensure_library();
        let p = self.group.get_cur_user_programs(&self.user);
        p.programs.push(program);
        self.cur_index = Some(p.programs.len() - 1);
        self.program_view = ProgramView::List;
        self.save()?;
        Ok(())
    }

    /// 当前编辑器选中的显示器设备名（主显示器为空串，与 `effective_setting` 约定一致）
    pub fn current_editor_device(&self) -> String {
        let monitors = enumerate_monitors();
        let idx = self.monitor_index.min(monitors.len().saturating_sub(1));
        match monitors.get(idx) {
            Some(m) if !m.primary => m.device_name.clone(),
            _ => String::new(),
        }
    }

    /// 向当前方案的壁纸库添加若干张已复制进资源目录的壁纸，并自动选用第一张
    pub fn add_wallpaper_items(&mut self, device: &str, items: &[(String, String)]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let first = {
            let Some(p) = self.cur_program_mut() else {
                anyhow::bail!("请先选择一个方案！");
            };
            let mut first: Option<(String, String)> = None;
            for (name, rel) in items {
                let item = p.wallpaper.add_item(device, name.clone(), rel.clone());
                if first.is_none() {
                    first = Some((item.id, item.name));
                }
            }
            if let Some((id, _)) = &first {
                p.wallpaper.select_item(id);
            }
            first
        };
        if let Some((_, name)) = first {
            self.message = None;
            self.save()?;
            self.refresh_preview();
            self.notify_msg(format!(
                "已为「{}」添加 {} 张壁纸，并选用「{name}」",
                device_display_label(device),
                items.len()
            ));
        }
        Ok(())
    }

    /// 选用方案壁纸库中的某张壁纸作为其所属显示器的当前壁纸
    pub fn select_wallpaper_item(&mut self, id: &str) -> Result<()> {
        let (device, name) = {
            let p = self.cur_program().ok_or_else(|| anyhow::anyhow!("请先选择一个方案！"))?;
            let item = p.wallpaper.item(id).ok_or_else(|| anyhow::anyhow!("壁纸不存在！"))?;
            (item.device.clone(), item.name.clone())
        };
        {
            let Some(p) = self.cur_program_mut() else {
                anyhow::bail!("请先选择一个方案！");
            };
            if !p.wallpaper.select_item(id) {
                anyhow::bail!("壁纸不存在！");
            }
        }
        // 同步编辑器中的显示器选择器到该壁纸所属显示器，方便继续调整背景色/布局
        let monitors = enumerate_monitors();
        if let Some(idx) = monitors.iter().position(|m| {
            if device.is_empty() { m.primary } else { m.device_name == device }
        }) {
            self.monitor_index = idx;
        }
        self.message = None;
        self.save()?;
        self.refresh_preview();
        self.notify_msg(format!(
            "已将「{name}」设为「{}」的背景",
            device_display_label(&device)
        ));
        Ok(())
    }

    /// 为方案壁纸库中的某项更换图片（resources 中已复制好的新相对路径）
    pub fn replace_wallpaper_item(&mut self, id: &str, name: String, rel: String) -> Result<()> {
        let Some(p) = self.cur_program_mut() else {
            anyhow::bail!("请先选择一个方案！");
        };
        if !p.wallpaper.replace_item(id, name.clone(), rel) {
            anyhow::bail!("壁纸不存在！");
        }
        self.message = None;
        self.save()?;
        self.refresh_preview();
        self.notify_msg(format!("已更换壁纸为「{name}」"));
        Ok(())
    }

    /// 从方案壁纸库删除一项；若它是当前壁纸会自动改用同显示器下一张候选
    pub fn delete_wallpaper_item(&mut self, id: &str) -> Result<()> {
        let name = {
            let p = self.cur_program().ok_or_else(|| anyhow::anyhow!("请先选择一个方案！"))?;
            let item = p.wallpaper.item(id);
            (
                item.map(|i| i.name.clone()).unwrap_or_else(|| "壁纸".into()),
                item.map(|i| i.device.clone()).unwrap_or_default(),
            )
        };
        let Some(p) = self.cur_program_mut() else {
            anyhow::bail!("请先选择一个方案！");
        };
        if !p.wallpaper.remove_item(id) {
            anyhow::bail!("壁纸不存在！");
        }
        self.message = None;
        self.save()?;
        self.refresh_preview();
        self.notify_msg(format!(
            "已从「{}」删除壁纸「{}」",
            device_display_label(&name.1),
            name.0
        ));
        Ok(())
    }

    /// 清除指定显示器当前使用的图片（改为纯背景色），壁纸仍保留在方案壁纸库中
    pub fn clear_active_wallpaper(&mut self, device: &str) -> Result<()> {
        let Some(p) = self.cur_program_mut() else {
            anyhow::bail!("请先选择一个方案！");
        };
        if p.wallpaper.active_image(device).is_none() {
            return Ok(());
        }
        p.wallpaper.set_active_image(device, None);
        self.message = None;
        self.save()?;
        self.refresh_preview();
        self.notify_msg(format!(
            "已清除「{}」的背景图片（改为纯背景色），壁纸仍保留在列表中",
            device_display_label(device)
        ));
        Ok(())
    }

    /// 应用当前方案并设为正在使用（异步：完整合成/写盘/设置壁纸在后台线程完成，UI 不阻塞）。
    /// 若正处于桌面位置预览，先同步拖动结果并结束预览，再把调整后的坐标/尺寸固化进最终壁纸。
    pub fn apply_current_async(&mut self) {
        if self.applying {
            self.notify_msg("正在应用到桌面，请稍候…");
            return;
        }
        // 先同步尚未被轮询取走的拖动/缩放结果，确保「调整好立刻点应用」也使用最新位置
        self.flush_preview_changes();
        let Some(program) = self.cur_program().cloned() else {
            self.notify_msg("请先选择一个方案！");
            return;
        };
        self.stop_preview();
        if self.save_dirty {
            let _ = self.save();
            self.save_dirty = false;
            self.last_save = Instant::now();
        }
        let group = self.group.clone();
        let user = self.user.clone();
        let paths = self.paths.clone();
        let today = Local::now().date_naive();
        let program_id = program.id.clone();
        let program_name = program.name.clone();
        self.applying = true;
        self.notify_msg(format!("正在应用「{program_name}」到桌面壁纸…"));
        self.spawn_bg(move || {
            let result = apply_program(&program, &group, &user, &paths, today);
            Box::new(move |s: &mut AppState| {
                s.applying = false;
                match result {
                    Ok(()) => {
                        let p = s.group.get_cur_user_programs(&s.user);
                        p.last_program_id = program_id;
                        p.set_last_apply_now();
                        p.is_use_theme = false;
                        let _ = s.save();
                        s.notify_msg(format!("已应用「{program_name}」到桌面壁纸"));
                    }
                    Err(e) => s.notify_msg(format!("应用壁纸失败：{e:#}")),
                }
            })
        });
    }

    pub fn delete_current(&mut self) -> Result<()> {
        let Some(idx) = self.cur_index else { return Ok(()) };
        if self.is_current_in_use() {
            anyhow::bail!("此方案正在使用，不能删除！");
        }
        if let Some(p) = self.programs_mut() {
            if idx < p.programs.len() {
                p.programs.remove(idx);
            }
        }
        self.cur_index = if self.programs().map(|p| p.programs.is_empty()).unwrap_or(true) {
            None
        } else {
            Some(idx.min(self.programs().unwrap().programs.len() - 1))
        };
        self.save()?;
        Ok(())
    }

    pub fn move_current(&mut self, delta: i32) {
        let Some(idx) = self.cur_index else { return };
        let Some(p) = self.programs_mut() else { return };
        let target = idx as i32 + delta;
        if target < 0 || target >= p.programs.len() as i32 {
            return;
        }
        p.programs.swap(idx, target as usize);
        self.cur_index = Some(target as usize);
        let _ = self.save();
    }

    /// 切换是否启用 Win7 主题幻灯片（异步构建主题与壁纸，不阻塞 UI）
    pub fn toggle_theme_async(&mut self) {
        if self.theme_busy {
            self.notify_msg("正在处理主题幻灯片，请稍候…");
            return;
        }
        let Some(p) = self.programs() else { return };
        if !p.programs.iter().any(|x| x.selected) {
            self.notify_msg("请先选择要使用的方案！");
            return;
        }
        let next = !p.is_use_theme;
        if !next {
            let p = self.group.get_cur_user_programs(&self.user);
            theme::clear_traces(&self.paths, p);
            self.group.get_cur_user_programs(&self.user).is_use_theme = false;
            let _ = self.save();
            self.notify_msg("已关闭主题幻灯片");
            return;
        }
        self.theme_busy = true;
        self.notify_msg("正在启用主题幻灯片（后台生成壁纸与 .theme 文件）…");
        let group = self.group.clone();
        let user = self.user.clone();
        let paths = self.paths.clone();
        let today = Local::now().date_naive();
        self.spawn_bg(move || {
            let monitors = enumerate_monitors();
            let result = theme::use_theme(&group, &user, &paths, &monitors, today);
            Box::new(move |s: &mut AppState| {
                s.theme_busy = false;
                match result {
                    Ok(_) => {
                        s.group.get_cur_user_programs(&s.user).is_use_theme = true;
                        let _ = s.save();
                        s.notify_msg("已启用主题幻灯片（正在通过系统个性化设置应用 .theme）");
                    }
                    Err(e) => s.notify_msg(format!("启用主题幻灯片失败：{e:#}")),
                }
            })
        });
    }

    /// 打开「还原壁纸」确认面板，先展示备份时间与各显示器原始壁纸的缩略图
    pub fn open_restore_panel(&mut self) {
        let Some(backup) = crate::system::backup::load_backup(&self.paths) else {
            self.restore_panel = Some(RestorePanelState::default());
            return;
        };
        let items = backup
            .entries
            .iter()
            .map(|entry| {
                let file = crate::system::backup::resolve_entry_file(&self.paths, entry);
                let thumb_state = file
                    .as_ref()
                    .map(|f| crate::storage::thumb_state(&self.paths, f));
                let thumb = match &thumb_state {
                    Some(crate::storage::ThumbState::Ready(p)) => Some(p.clone()),
                    _ => None,
                };
                let thumb_pending = matches!(thumb_state, Some(crate::storage::ThumbState::Pending));
                let file_name = file
                    .as_ref()
                    .and_then(|f| f.file_name())
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        std::path::Path::new(&entry.source_path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("未知文件")
                            .to_string()
                    });
                let dimensions = if entry.width > 0 && entry.height > 0 {
                    format!("{}×{}", entry.width, entry.height)
                } else {
                    String::new()
                };
                RestorePanelItem {
                    label: if entry.monitor.is_empty() {
                        "显示器".to_string()
                    } else {
                        entry.monitor.clone()
                    },
                    dimensions,
                    file_name,
                    source_path: entry.source_path.clone(),
                    thumb,
                    thumb_pending,
                    available: file.is_some(),
                }
            })
            .collect();
        self.restore_panel = Some(RestorePanelState {
            backup_time: backup.created_at.clone(),
            legacy: backup.version < 2,
            items,
        });
    }

    pub fn close_restore_panel(&mut self) {
        self.restore_panel = None;
    }

    /// 在确认面板点击「还原此壁纸」：结束预览并在后台还原备份的原始壁纸
    pub fn confirm_restore_original_wallpaper_async(&mut self) {
        self.restore_panel = None;
        self.stop_preview();
        let paths = self.paths.clone();
        self.notify_msg("正在还原原始壁纸…");
        self.spawn_bg(move || {
            let result = crate::system::backup::restore_original_wallpaper(&paths);
            Box::new(move |s: &mut AppState| match result {
                Ok(Some(n)) if n > 0 => {
                    s.notify_msg(format!("已将 {n} 个显示器还原为原始壁纸"));
                }
                Ok(Some(_)) => {
                    let _ = crate::system::shell_open("ms-settings:personalization-background");
                    s.notify_msg("备份的原始壁纸文件已丢失，已打开系统「个性化-背景」供手动选择");
                }
                Ok(None) => {
                    let _ = crate::system::shell_open("ms-settings:personalization-background");
                    s.notify_msg("未找到原始壁纸备份，已打开系统「个性化-背景」供手动选择");
                }
                Err(e) => s.notify_msg(format!("还原壁纸失败：{e:#}")),
            })
        });
    }

    /// 无备份时从面板打开系统「个性化-背景」设置
    pub fn open_windows_background_settings(&mut self) {
        self.restore_panel = None;
        let _ = crate::system::shell_open("ms-settings:personalization-background");
    }

    /// 清除运行痕迹
    pub fn clear_traces(&mut self) {
        let p = self.group.get_cur_user_programs(&self.user);
        theme::clear_traces(&self.paths, p);
        let _ = self.save();
        self.notify_msg("清除成功！");
    }

    pub fn exe_path(&self) -> String {
        std::env::current_exe()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub fn set_auto_run(&mut self, enabled: bool) {
        let _ = set_autorun(&self.exe_path(), enabled);
        let p = self.group.get_cur_user_programs(&self.user);
        p.preferences.auto_run = enabled;
        let _ = self.save();
    }

    pub fn set_switching_frequency(&mut self, freq: EnumSwitchingFrequency) {
        self.group.get_cur_user_programs(&self.user).preferences.switching_frequency = freq;
        let _ = self.save();
    }

    pub fn set_switching_mode(&mut self, mode: EnumSwitchingMode) {
        self.group.get_cur_user_programs(&self.user).preferences.switching_mode = mode;
        let _ = self.save();
    }

    /// 启用/关闭 0 点自动刷新计划任务（schtasks 进程调用放到后台线程）
    pub fn set_auto_refresh_async(&mut self, enabled: bool) {
        if self.applying {
            return;
        }
        let exe = self.exe_path();
        self.notify_msg(if enabled {
            "正在创建 0 点自动刷新计划任务…"
        } else {
            "正在删除 0 点自动刷新计划任务…"
        });
        self.spawn_bg(move || {
            let result = if enabled {
                create_midnight_task(&exe)
            } else {
                delete_task()
            };
            Box::new(move |s: &mut AppState| match result {
                Ok(()) => {
                    s.group.get_cur_user_programs(&s.user).preferences.auto_refresh = enabled;
                    let _ = s.save();
                    s.notify_msg(if enabled {
                        "已启用 0 点自动刷新月历（计划任务）"
                    } else {
                        "已关闭 0 点自动刷新月历"
                    });
                }
                Err(e) => s.notify_msg(format!("设置计划任务失败：{e:#}")),
            })
        });
    }

    /// 检查更新（网络请求放到后台线程，避免界面卡顿）
    pub fn check_update_async(&mut self) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        self.notify_msg("正在检查更新…");
        self.spawn_bg(move || {
            let msg = match crate::ui::system_settings::check_update() {
                Ok(Some(info)) => info,
                Ok(None) => "当前版本已经是最新！".into(),
                Err(e) => format!("检查更新失败：{e}（可在项目主页查看发布）"),
            };
            Box::new(move |s: &mut AppState| {
                s.checking_update = false;
                s.notify_msg(msg);
            })
        });
    }

    /// 取出预览浮窗的拖动/缩放变更队列并同步到当前方案
    pub fn flush_preview_changes(&mut self) {
        let pending = self.preview.as_ref().and_then(|p| {
            p.shared.lock().ok().map(|mut m| std::mem::take(&mut m.pending))
        }).unwrap_or_default();
        if !pending.is_empty() {
            self.apply_preview_changes(pending);
        }
    }

    /// 将一批拖动/缩放变更写回当前方案的对应元素
    pub fn apply_preview_changes(&mut self, changes: Vec<PreviewChange>) {
        let Some(p) = self.cur_program_mut() else { return };
        for change in changes {
            let base = match change.kind {
                PreviewElementKind::Calendar => p.calendar.base_mut(),
                PreviewElementKind::MoodPhrase => &mut p.mood_phrase.base,
                PreviewElementKind::FestivalPhrase => &mut p.festival_phrase.base,
            };
            base.location.x = change.location.0;
            base.location.y = change.location.1;
            base.size.width = change.size.0.max(10);
            base.size.height = change.size.1.max(10);
            base.monitor_device_name = change.device;
        }
    }

    /// 结束预览（若正在预览）；退出前先把最后一次拖动结果写回配置
    pub fn stop_preview(&mut self) {
        self.flush_preview_changes();
        if self.save_dirty {
            let _ = self.save();
            self.save_dirty = false;
            self.last_save = Instant::now();
        }
        if let Some(mut session) = self.preview.take() {
            session.stop();
        }
    }

    pub fn start_preview(&mut self) {
        if self.preview.is_some() {
            self.refresh_preview();
            return;
        }
        let Some(program) = self.cur_program().cloned() else { return };
        match PreviewSession::start(&program, &self.group, &self.user, &self.paths) {
            Ok(session) => self.preview = Some(session),
            Err(e) => self.notify_msg(format!("预览启动失败: {e:#}")),
        }
    }

    /// 启动时自动进入桌面位置预览：让桌面上的月历/短语直接可拖动，调整后再「应用到桌面」。
    pub fn start_startup_preview(&mut self) {
        if self.preview.is_some() || self.cur_program().is_none() {
            return;
        }
        self.start_preview();
    }

    /// 对应 C# `PropertyChanged -> DataToForm()`：仅在预览已开启时原地刷新
    pub fn refresh_preview(&mut self) {
        // 先吸收尚未轮询的拖动结果，避免刷新时把刚拖好的浮窗拉回旧坐标
        self.flush_preview_changes();
        let program = self.cur_program().cloned();
        if let (Some(session), Some(program)) = (self.preview.as_mut(), program) {
            session.refresh(&program, &self.group, &self.user, &self.paths);
        }
    }

    /// 所有节日组快照（系统组在前，用户组在后），避免持有借用阻碍后续修改
    pub fn festival_groups(&self) -> Vec<(String, Festivals, bool)> {
        let mut out: Vec<(String, Festivals, bool)> = self
            .group
            .sys_fextivals
            .iter()
            .map(|(name, f)| (name.clone(), f.clone(), true))
            .collect();
        if let Some(p) = self.programs() {
            for (name, f) in &p.user_festivals {
                out.push((name.clone(), f.clone(), false));
            }
        }
        out
    }

    pub fn festival_group_mut(&mut self, name: &str, is_sys: bool) -> Option<&mut Festivals> {
        if is_sys {
            self.group.sys_fextivals.get_mut(name)
        } else {
            let user = self.user.clone();
            self.group.get_cur_user_programs(&user).user_festivals.get_mut(name)
        }
    }

    pub fn current_festivals(&self) -> Option<Festivals> {
        self.festival_groups().into_iter().nth(self.festival_group_index).map(|(_, f, _)| f)
    }

    pub fn add_festival(&mut self, festival: Festival) -> Result<()> {
        let groups = self.festival_groups();
        let (name, is_sys) = groups.get(self.festival_group_index)
            .map(|(n, _, s)| (n.clone(), *s))
            .ok_or_else(|| anyhow::anyhow!("未选择节日组"))?;
        if is_sys {
            anyhow::bail!("系统节日不可编辑！");
        }
        let g = self.festival_group_mut(&name, false).ok_or_else(|| anyhow::anyhow!("节日组不存在"))?;
        g.items.push(festival);
        self.save()?;
        Ok(())
    }
}

/// 从默认配置构造用于新建方案的模板名称列表
pub fn template_names(user: &str) -> Vec<String> {
    system_template_programs(user)
        .iter()
        .map(|p| p.name.clone())
        .collect()
}

/// 供 UI 判断日历类型以显示对应设置项
pub fn calendar_kind(cal: &CalendarConfig) -> &'static str {
    match cal {
        CalendarConfig::Classic(_) => "经典月历",
        CalendarConfig::Horizontal(_) => "横向月历",
        CalendarConfig::Week(_) => "周历",
        CalendarConfig::Vertical(_) => "纵向月历",
    }
}

/// 切换当前方案的日历类型。`kind`：0=经典、1=横向、2=周历、3=纵向。
/// 保留位置/可见性等属性，并采用目标类型的合理默认尺寸，避免横向月历(1000×60)尺寸压扁其他月历。
pub fn replace_calendar(cal: &mut CalendarConfig, kind: usize) {
    let mut base = cal.base().clone();
    let (width, height) = match kind {
        0 => (400, 300),
        1 => (1000, 60),
        2 => (400, 120),
        _ => (400, 800),
    };
    base.size = crate::model::element::Size { width, height };
    *cal = match kind {
        0 => CalendarConfig::Classic(ClassicCalendar { base, ..Default::default() }),
        1 => CalendarConfig::Horizontal(HorizontalCalendar { base, ..Default::default() }),
        2 => CalendarConfig::Week(WeekCalendar { base, ..Default::default() }),
        _ => CalendarConfig::Vertical(VerticalCalendar { base, ..Default::default() }),
    };
}

pub fn default_mood_phrase() -> MoodPhrase {
    MoodPhrase::default()
}

pub fn default_festival_phrase() -> FestivalPhrase {
    FestivalPhrase::default()
}
