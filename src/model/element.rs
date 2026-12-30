use super::color::{FontStyle, Rgba};
use super::enums::{
    EnumWallpaperAlignment, EnumWallpaperAlignmentGeometric, EnumWallpaperStyle,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub fn clamp_min(&mut self) {
        if self.width < 10 { self.width = 10; }
        if self.height < 10 { self.height = 10; }
    }
}

/// 对应 ProgramElement 的公共字段
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementBase {
    pub visible: bool,
    pub monitor_device_name: String,
    pub location: Point,
    pub size: Size,
    pub alpha_value: u8,
}

impl Default for ElementBase {
    fn default() -> Self {
        Self {
            visible: true,
            monitor_device_name: String::new(),
            location: Point { x: 100, y: 100 },
            size: Size { width: 100, height: 100 },
            alpha_value: 255,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub enabled: bool,
    pub color: Rgba,
    pub radius: i32,
    pub distance: i32,
    pub angle: f64,
    pub alpha: u8,
    pub layers: u8,
}

impl Default for Shadow {
    fn default() -> Self {
        Self {
            enabled: false,
            color: Rgba::BLACK,
            radius: 3,
            distance: 3,
            angle: 45.0,
            alpha: 255,
            layers: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallpaperSetting {
    /// 相对配置文件目录的图片路径（对应 SourceImage）
    pub image_path: Option<String>,
    pub back_color: Rgba,
    pub wallpaper_style: EnumWallpaperStyle,
    pub wallpaper_alignment: EnumWallpaperAlignment,
    pub wallpaper_alignment_geometric: EnumWallpaperAlignmentGeometric,
}

impl Default for WallpaperSetting {
    fn default() -> Self {
        Self {
            image_path: None,
            back_color: Rgba::BLACK,
            wallpaper_style: EnumWallpaperStyle::Tensile,
            wallpaper_alignment: EnumWallpaperAlignment::LeftTop,
            wallpaper_alignment_geometric: EnumWallpaperAlignmentGeometric::WidthEqualAndTop,
        }
    }
}

/// 方案壁纸库中的一张候选壁纸（图片已复制到资源目录，以相对路径保存）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallpaperItem {
    pub id: String,
    /// 显示名称（默认取源文件名）
    pub name: String,
    /// 所属显示器：空串表示主显示器/默认，其余为显示器设备名
    #[serde(default)]
    pub device: String,
    /// 相对资源目录的图片路径（如 `assets/<uuid>.jpg`）
    pub image_path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wallpaper {
    pub base: ElementBase,
    pub image_path: Option<String>,
    pub back_color: Rgba,
    pub wallpaper_style: EnumWallpaperStyle,
    pub wallpaper_alignment: EnumWallpaperAlignment,
    pub wallpaper_alignment_geometric: EnumWallpaperAlignmentGeometric,
    pub monitor_settings: BTreeMap<String, WallpaperSetting>,
    /// 方案壁纸库：该方案下所有已添加的壁纸（按显示器区分）。旧配置没有此字段时自动从当前图片迁移
    #[serde(default)]
    pub library: Vec<WallpaperItem>,
}

impl Default for Wallpaper {
    fn default() -> Self {
        let d = WallpaperSetting::default();
        Self {
            base: ElementBase::default(),
            image_path: d.image_path,
            back_color: d.back_color,
            wallpaper_style: d.wallpaper_style,
            wallpaper_alignment: d.wallpaper_alignment,
            wallpaper_alignment_geometric: d.wallpaper_alignment_geometric,
            monitor_settings: BTreeMap::new(),
            library: Vec::new(),
        }
    }
}

impl Wallpaper {
    pub fn effective_setting(&self, monitor_device_name: &str) -> WallpaperSetting {
        if let Some(s) = self.monitor_settings.get(monitor_device_name) {
            return s.clone();
        }
        WallpaperSetting {
            image_path: self.image_path.clone(),
            back_color: self.back_color,
            wallpaper_style: self.wallpaper_style,
            wallpaper_alignment: self.wallpaper_alignment,
            wallpaper_alignment_geometric: self.wallpaper_alignment_geometric,
        }
    }

    pub fn get_or_create_monitor_setting(&mut self, monitor_device_name: &str) -> &mut WallpaperSetting {
        if !self.monitor_settings.contains_key(monitor_device_name) {
            let base = WallpaperSetting {
                image_path: self.image_path.clone(),
                back_color: self.back_color,
                wallpaper_style: self.wallpaper_style,
                wallpaper_alignment: self.wallpaper_alignment,
                wallpaper_alignment_geometric: self.wallpaper_alignment_geometric,
            };
            self.monitor_settings.insert(monitor_device_name.to_string(), base);
        }
        self.monitor_settings.get_mut(monitor_device_name).unwrap()
    }

    /// 设置指定显示器当前使用的图片；`device` 为空表示主显示器/默认
    pub fn set_active_image(&mut self, device: &str, path: Option<String>) {
        if device.is_empty() {
            self.image_path = path;
        } else {
            self.get_or_create_monitor_setting(device).image_path = path;
        }
    }

    /// 当前指定显示器实际生效的图片（与 `effective_setting` 一致）
    pub fn active_image(&self, device: &str) -> Option<String> {
        self.effective_setting(device).image_path.filter(|p| !p.is_empty())
    }

    /// 把 base 与各显示器的当前图片补进壁纸库（用于旧配置迁移与新建/导入后同步）
    pub fn ensure_library(&mut self) {
        self.library.retain(|i| !i.image_path.is_empty());
        let mut wanted: Vec<(String, String)> = Vec::new();
        if let Some(p) = self.image_path.clone().filter(|p| !p.is_empty()) {
            wanted.push((String::new(), p));
        }
        for (dev, set) in &self.monitor_settings {
            if let Some(p) = set.image_path.clone().filter(|p| !p.is_empty()) {
                let dev = if dev.is_empty() { String::new() } else { dev.clone() };
                if !wanted.iter().any(|(d, img)| *d == dev && *img == p) {
                    wanted.push((dev, p));
                }
            }
        }
        for (device, image_path) in wanted {
            let exists = self
                .library
                .iter()
                .any(|i| i.device == device && i.image_path == image_path);
            if !exists {
                let name = item_name_from_path(&image_path);
                self.library.push(WallpaperItem {
                    id: Uuid::new_v4().to_string(),
                    name,
                    device,
                    image_path,
                });
            }
        }
    }

    /// 主屏统一用空串设备名保存。若配置里残留了「当前主屏设备名」的独立条目
    /// （例如该显示器以前是副屏、或显示布局调整后成了主屏），把它合并回基础设置并清理壁纸库归属，
    /// 避免主屏设置出现“界面上改的是 base、合成时却读到旧条目”的错位。
    pub fn normalize_primary_device(&mut self, primary_device: &str) {
        if primary_device.is_empty() {
            return;
        }
        if let Some(set) = self.monitor_settings.remove(primary_device) {
            self.image_path = set.image_path;
            self.back_color = set.back_color;
            self.wallpaper_style = set.wallpaper_style;
            self.wallpaper_alignment = set.wallpaper_alignment;
            self.wallpaper_alignment_geometric = set.wallpaper_alignment_geometric;
        }
        let mut changed = false;
        for item in &mut self.library {
            if item.device == primary_device {
                item.device.clear();
                changed = true;
            }
        }
        if changed {
            let mut seen = std::collections::HashSet::new();
            self.library
                .retain(|i| seen.insert((i.device.clone(), i.image_path.clone())));
        }
    }

    pub fn item(&self, id: &str) -> Option<&WallpaperItem> {
        self.library.iter().find(|i| i.id == id)
    }

    /// 壁纸项是否是该显示器当前正在使用的壁纸
    pub fn is_item_active(&self, item: &WallpaperItem) -> bool {
        self.active_image(&item.device).as_deref() == Some(item.image_path.as_str())
    }

    /// 添加一张候选壁纸到库（不自动设为当前，由调用方决定）
    pub fn add_item(&mut self, device: &str, name: impl Into<String>, image_path: String) -> WallpaperItem {
        let item = WallpaperItem {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            device: device.to_string(),
            image_path,
        };
        self.library.push(item.clone());
        item
    }

    /// 选用某张壁纸作为它所属显示器的当前壁纸
    pub fn select_item(&mut self, id: &str) -> bool {
        let Some(item) = self.library.iter().find(|i| i.id == id).cloned() else {
            return false;
        };
        self.set_active_image(&item.device, Some(item.image_path));
        true
    }

    /// 从库中删除壁纸；若删除的是当前壁纸，则自动改用同显示器下一张候选，没有则清除
    pub fn remove_item(&mut self, id: &str) -> bool {
        let Some(idx) = self.library.iter().position(|i| i.id == id) else {
            return false;
        };
        let item = self.library.remove(idx);
        let was_active = self.active_image(&item.device).as_deref() == Some(item.image_path.as_str());
        if was_active {
            let fallback = self
                .library
                .iter()
                .find(|i| i.device == item.device)
                .map(|i| i.image_path.clone());
            self.set_active_image(&item.device, fallback);
        }
        true
    }

    /// 替换壁纸项的图片（换图）；若该项是当前壁纸，同步更新当前图片
    pub fn replace_item(&mut self, id: &str, name: String, new_image_path: String) -> bool {
        let Some(idx) = self.library.iter().position(|i| i.id == id) else {
            return false;
        };
        let device = self.library[idx].device.clone();
        let was_active =
            self.active_image(&device).as_deref() == Some(self.library[idx].image_path.as_str());
        self.library[idx].name = name;
        self.library[idx].image_path = new_image_path.clone();
        if was_active {
            self.set_active_image(&device, Some(new_image_path));
        }
        true
    }
}

fn item_name_from_path(path: &str) -> String {
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("壁纸");
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    // 旧配置迁移时只保留了随机文件名（UUID），显示为更友好的「壁纸 xxxx」
    let looks_uuid = stem.len() == 36
        && stem.chars().filter(|c| *c == '-').count() == 4
        && stem.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if looks_uuid {
        format!("壁纸 {}", stem[..4].to_ascii_uppercase())
    } else {
        name.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoodPhrase {
    pub base: ElementBase,
    pub font_style: FontStyle,
    pub text: String,
}

impl Default for MoodPhrase {
    fn default() -> Self {
        Self {
            base: ElementBase::default(),
            font_style: FontStyle::lishu(18.0, Rgba::WHITE),
            text: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FestivalPhrase {
    pub base: ElementBase,
    pub font_style: FontStyle,
}

impl Default for FestivalPhrase {
    fn default() -> Self {
        Self {
            base: ElementBase::default(),
            font_style: FontStyle::lishu(18.0, Rgba::WHITE),
        }
    }
}
