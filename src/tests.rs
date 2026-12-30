//! 核心模块单元测试：农历/节气、假期、节日倒计时、JSON 持久化、壁纸变换、渲染合成

use crate::model::*;
use crate::render::lunar::LunarDate;
use crate::render::wallpaper::trans_and_size;
use crate::storage::*;
use chrono::NaiveDate;
use std::collections::HashSet;
use std::path::PathBuf;

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wpc-test-{}-{}", tag, uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn temp_paths(root: &std::path::Path) -> Paths {
    Paths {
        config_path: root.join("wallpapercalendar-rs.cfg"),
        legacy_config_path: root.join("MonthCander.sdt"),
        assets_dir: root.join("assets"),
        wallpaper_dir: root.join("wallpapers"),
        theme_file: root.join("wallpapers").join("壁纸月历.theme"),
    }
}

#[test]
fn lunar_spring_festival_and_day_names() {
    let l2024 = LunarDate::from_solar(date(2024, 2, 10));
    assert_eq!((l2024.year, l2024.month, l2024.day), (2024, 1, 1));
    assert!(!l2024.is_leap);
    assert_eq!(l2024.animal(), "龙");
    assert_eq!(l2024.lunar_month_text(), "正");

    let l2025 = LunarDate::from_solar(date(2025, 1, 29));
    assert_eq!((l2025.month, l2025.day), (1, 1));
    assert_eq!(l2025.animal(), "蛇");

    let l2026 = LunarDate::from_solar(date(2026, 2, 17));
    assert_eq!((l2026.month, l2026.day), (1, 1));
    assert_eq!(l2026.animal(), "马");

    let ny2024 = LunarDate::from_solar(date(2024, 1, 1));
    assert_eq!((ny2024.year, ny2024.month, ny2024.day), (2023, 11, 20));
    assert_eq!(ny2024.lunar_day_text(), "二十");
}

#[test]
fn lunar_solar_terms_and_leap_month() {
    assert_eq!(LunarDate::from_solar(date(2024, 2, 4)).term_name(date(2024, 2, 4)), "立春");
    assert_eq!(LunarDate::from_solar(date(2024, 6, 21)).term_name(date(2024, 6, 21)), "夏至");
    assert_eq!(LunarDate::from_solar(date(2024, 12, 21)).term_name(date(2024, 12, 21)), "冬至");
    // 2023 年农历闰二月
    let leap = LunarDate::from_solar(date(2023, 3, 22));
    assert_eq!(leap.month, 2);
    assert!(leap.is_leap);
}

#[test]
fn holiday_and_workday_table() {
    assert!(is_holiday(date(2024, 5, 1)));
    assert!(is_holiday(date(2024, 5, 5)));
    assert!(!is_holiday(date(2024, 5, 6)));
    assert!(is_workday(date(2024, 5, 11)));
    assert!(is_workday(date(2024, 2, 18)));
    assert!(!is_workday(date(2024, 2, 12)));
}

#[test]
fn festival_recent_date_and_countdown() {
    // 每年一次：跨年查找（同时验证修正了 C# y++ 循环 bug 后不死循环且正确递增月份）
    let f = Festival {
        name: "测试".into(),
        year: 0,
        month: 5,
        day: 1,
        auto_delete_when_expired: false,
        countdown: true,
        countdown_max_days: 100,
    };
    assert_eq!(f.recent_date(date(2025, 3, 1)), Some(date(2025, 5, 1)));
    assert_eq!(f.countdown_days(date(2025, 3, 1)), 61);
    assert_eq!(f.countdown_days(date(2025, 1, 1)), -1); // 超过 countdown_max_days
    assert!(f.on_time(date(2024, 5, 1)));
    assert!(!f.on_time(date(2024, 5, 2)));

    // 每月一次
    let m = Festival { month: 0, day: 15, countdown_max_days: 20, ..f.clone() };
    assert_eq!(m.recent_date(date(2025, 3, 1)), Some(date(2025, 3, 15)));
    assert_eq!(m.countdown_days(date(2025, 3, 1)), 14);
    assert_eq!(m.recent_date(date(2025, 3, 15)), Some(date(2025, 4, 15))); // 严格晚于参照日期

    // 指定年一次性且已过期
    let once = Festival { year: 2020, month: 1, day: 1, countdown: true, ..f };
    assert!(once.is_expired(date(2025, 3, 1)));
    assert_eq!(once.countdown_days(date(2025, 3, 1)), -1);
    assert!(!once.is_expired(date(2019, 12, 31)));
}

#[test]
fn json_store_roundtrip_and_exports() {
    let root = temp_root("json");
    let paths = temp_paths(&root);
    let mut group = ProgramsGroup::default();
    assert_eq!(group.sys_fextivals.len(), 1);
    assert!(group.sys_fextivals.get("法定假日").map(|g| g.enabled).unwrap_or(false));

    let templates = system_template_programs("tester");
    {
        let p = group.get_cur_user_programs("tester");
        p.programs = templates.clone();
        p.last_program_id = templates[0].id.clone();
    }

    save_config(&paths, &group).unwrap();
    assert!(paths.config_path.is_file());
    let loaded = load_config(&paths).unwrap();
    // load_config 会确保当前 OS 用户存在，因此比较目标用户与系统节日组
    assert_eq!(loaded.cur_user_programs("tester"), group.cur_user_programs("tester"));
    assert_eq!(loaded.sys_fextivals, group.sys_fextivals);
    assert!(loaded.sys_fextivals["法定假日"].enabled);

    // 兼容 MonthCander.sdt 存在但内容为旧二进制时从零建立，并在 save_config 时删除
    std::fs::write(&paths.legacy_config_path, [0u8, 1, 2, 3]).unwrap();
    let loaded2 = load_config(&paths).unwrap();
    assert_eq!(loaded2.sys_fextivals.len(), 1); // 主 cfg 仍在优先读取
    save_config(&paths, &loaded2).unwrap();
    assert!(!paths.legacy_config_path.exists());

    // 单方案 / 批量方案 / 节日组导入导出
    let pro_path = root.join("export.Pro");
    export_program(&pro_path, &templates[1]).unwrap();
    let imported = import_program(&pro_path).unwrap();
    assert_eq!(imported.name, templates[1].name);
    assert_eq!(imported.calendar, templates[1].calendar);

    let prs_path = root.join("export.Prs");
    export_programs(&prs_path, group.cur_user_programs("tester").unwrap()).unwrap();
    let batch = import_programs(&prs_path).unwrap();
    assert_eq!(batch.len(), templates.len());

    let fg_path = root.join("export.fg");
    export_festivals_group(&fg_path, "法定假日", &group.sys_fextivals["法定假日"]).unwrap();
    let (fg_name, fg_val) = import_festivals_group(&fg_path).unwrap();
    assert_eq!(fg_name, "法定假日");
    assert_eq!(fg_val.items.len(), 3);

    // 图片入库与相对路径解析
    let src_png = root.join("src.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255])).save(&src_png).unwrap();
    let rel = store_image(&paths, &src_png).unwrap();
    let resolved = crate::storage::json_store::resolve_image(&paths, &rel);
    assert!(resolved.is_file());
    assert_eq!(resolve_image_from(root.as_path(), "assets/a.png"), root.join("assets/a.png"));

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn wallpaper_trans_modes() {
    let mut s = WallpaperSetting::default();
    s.wallpaper_style = EnumWallpaperStyle::Tensile;
    let t = trans_and_size(400, 300, 1920, 1080, &s);
    assert_eq!((t.w, t.h), (1920, 1080));

    s.wallpaper_style = EnumWallpaperStyle::KeepSize;
    s.wallpaper_alignment = EnumWallpaperAlignment::Center;
    let t = trans_and_size(400, 300, 1920, 1080, &s);
    assert_eq!((t.w, t.h), (400, 300));
    assert_eq!((t.x, t.y), ((1920 - 400) / 2, (1080 - 300) / 2));

    s.wallpaper_style = EnumWallpaperStyle::KeepProportion;
    s.wallpaper_alignment_geometric = EnumWallpaperAlignmentGeometric::WidthEqualAndCenter;
    let t = trans_and_size(400, 300, 1000, 1000, &s);
    assert_eq!(t.w, 1000);
    assert_eq!(t.h, 750);
}

#[test]
fn render_four_calendars_compose_and_shadow() {
    let root = temp_root("render");
    let date = date(2024, 2, 10);
    let templates = system_template_programs("tester");
    assert_eq!(templates.len(), 4);

    for (idx, mut p) in templates.into_iter().enumerate() {
        p.shadow.enabled = true;
        p.shadow.radius = 3;
        let img = crate::render::compose::compose_for_screen(
            &p, date, date, &Festivals::default(), (1280, 720), "", true, &root,
        );
        assert_eq!((img.width(), img.height()), (1280, 720));
        let non_black = img.pixels().filter(|px| px[0] as u32 + px[1] as u32 + px[2] as u32 > 40).count();
        assert!(non_black > 2000, "日历 {} 合成结果应有可见内容，实际非黑像素 {}", idx, non_black);

        // 阴影开启前后应有像素差异（在含文字的中央区域比较）
        let mut p_no_shadow = p.clone();
        p_no_shadow.shadow.enabled = false;
        let img_no = crate::render::compose::compose_for_screen(
            &p_no_shadow, date, date, &Festivals::default(), (1280, 720), "", true, &root,
        );
        assert_ne!(img.as_raw(), img_no.as_raw(), "开启阴影后渲染结果应变化");

        let out_bmp = root.join(format!("wallpaper_{idx}.bmp"));
        img.save(&out_bmp).unwrap();
        assert!(out_bmp.is_file());
    }

    std::fs::remove_dir_all(&root).ok();
}

/// 手动运行生成 4 张 1920x1080 样张到 `target/sample_renders/` 供目视验收：
/// `cargo test export_sample_wallpapers -- --ignored`
#[test]
#[ignore = "manual visual snapshot export"]
fn export_sample_wallpapers() {
    let root = temp_root("samples-src");
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sample_renders");
    std::fs::create_dir_all(&out_dir).unwrap();

    // 生成一张带渐变与装饰矩形的测试背景壁纸
    let mut bg = image::RgbaImage::new(1920, 1080);
    for y in 0..1080u32 {
        for x in 0..1920u32 {
            let r = (30 + x * 50 / 1920) as u8;
            let g = (50 + y * 70 / 1080) as u8;
            let b = (100 + (x + y) * 60 / 3000) as u8;
            bg.put_pixel(x, y, image::Rgba([r, g, b, 255]));
        }
    }
    let bg_path = root.join("bg.png");
    bg.save(&bg_path).unwrap();

    let date = date(2026, 12, 30);
    let mood_text = String::from("山高月小，水落石出。\n纵有疾风起，人生不言弃。");
    let mut fests = Festivals { enabled: true, items: Vec::new() };
    fests.items.push(Festival { name: "元旦节".into(), year: 0, month: 1, day: 1, countdown: true, countdown_max_days: 30, ..Default::default() });
    fests.items.push(Festival { name: "纪念日".into(), year: 0, month: 12, day: 31, countdown: true, countdown_max_days: 30, ..Default::default() });

    for (idx, mut p) in system_template_programs("tester").into_iter().enumerate() {
        p.wallpaper.image_path = Some(bg_path.to_string_lossy().into_owned());
        p.mood_phrase.base.visible = true;
        p.mood_phrase.base.location = crate::model::element::Point { x: 120, y: 120 };
        p.mood_phrase.text = mood_text.clone();
        p.festival_phrase.base.visible = true;
        p.festival_phrase.base.location = crate::model::element::Point { x: 120, y: 820 };
        // 月历位置放到合适处
        match &mut p.calendar {
            CalendarConfig::Classic(_) => { p.calendar.base_mut().location = crate::model::element::Point { x: 1100, y: 220 }; }
            CalendarConfig::Horizontal(_) => { p.calendar.base_mut().location = crate::model::element::Point { x: 300, y: 500 }; }
            CalendarConfig::Week(_) => { p.calendar.base_mut().location = crate::model::element::Point { x: 900, y: 520 }; }
            CalendarConfig::Vertical(_) => { p.calendar.base_mut().location = crate::model::element::Point { x: 1250, y: 120 }; }
        }
        let cal_img = crate::render::compose::render_calendar_element(&p.calendar, date, date, &fests, &p.shadow);
        cal_img.save(out_dir.join(format!("{}_calendar_element.png", idx))).unwrap();

        let img = crate::render::compose::compose_for_screen(&p, date, date, &fests, (1920, 1080), "", true, &root);
        let short = match p.calendar {
            CalendarConfig::Classic(_) => "classic",
            CalendarConfig::Horizontal(_) => "horizontal",
            CalendarConfig::Week(_) => "week",
            CalendarConfig::Vertical(_) => "vertical",
        };
        let out = out_dir.join(format!("sample_{}_{short}.png", idx));
        img.save(&out).unwrap();
        println!("saved {}", out.display());
    }
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn program_switching_order_and_random() {
    let mut progs = system_template_programs("u");
    // 第三个方案标记为不参与轮换：next_program 是否过滤 selected？
    // 按当前模型 selected 表示勾选参与轮换，测试默认全部参与。
    let mut p = Programs {
        programs: std::mem::take(&mut progs),
        last_program_id: String::new(),
        ..Default::default()
    };
    p.last_program_id = p.programs[0].id.clone();
    let first_id = p.programs[0].id.clone();
    let second_id = p.programs[1].id.clone();
    assert_eq!(p.next_program().map(|x| x.id.clone()), Some(second_id.clone()));
    p.last_program_id = p.programs[p.programs.len() - 1].id.clone();
    assert_eq!(p.next_program().map(|x| x.id.clone()), Some(first_id));

    let ids: HashSet<String> = p.programs.iter().map(|x| x.id.clone()).collect();
    for _ in 0..50 {
        let next = p.next_program().unwrap();
        assert!(ids.contains(&next.id));
    }
}

#[test]
fn replace_calendar_maps_four_kinds_and_default_sizes() {
    use crate::ui::state::replace_calendar;
    let mut cal = CalendarConfig::Classic(Default::default());
    cal.base_mut().location.x = 123;
    cal.base_mut().location.y = 456;

    replace_calendar(&mut cal, 1);
    assert!(matches!(cal, CalendarConfig::Horizontal(_)));
    assert_eq!(cal.base().size.width, 1000);
    assert_eq!(cal.base().size.height, 60);
    assert_eq!(cal.base().location.x, 123);
    assert_eq!(cal.base().location.y, 456);

    replace_calendar(&mut cal, 2);
    assert!(matches!(cal, CalendarConfig::Week(_)));
    assert_eq!(cal.base().size.width, 400);
    assert_eq!(cal.base().size.height, 120);

    replace_calendar(&mut cal, 3);
    assert!(matches!(cal, CalendarConfig::Vertical(_)));
    assert_eq!(cal.base().size.height, 800);

    replace_calendar(&mut cal, 0);
    assert!(matches!(cal, CalendarConfig::Classic(_)));
    assert_eq!(cal.base().size.width, 400);
    assert_eq!(cal.base().size.height, 300);
}

#[test]
fn preview_drag_move_and_resize_geometry() {
    use crate::ui::preview::{compute_move_rect, compute_resize_rect};

    // 整体平移：尺寸不变，位置随鼠标位移
    assert_eq!(compute_move_rect(100, 200, 400, 300, 25, -10), (125, 190, 400, 300));

    // 拖右下角放大
    assert_eq!(compute_resize_rect(100, 200, 400, 300, 30, 20, false, true, false, true), (100, 200, 430, 320));
    // 拖左上角缩小/移动：右下角保持不动
    assert_eq!(compute_resize_rect(100, 200, 400, 300, 30, 20, true, false, true, false), (130, 220, 370, 280));
    // 左右两条边同时位移相同距离：宽度不变，整体平移
    assert_eq!(compute_resize_rect(100, 200, 400, 300, 10, 10, true, true, true, true), (110, 210, 400, 300));
    // 缩到最小尺寸被钳制为 40×40（左侧/上侧拖动时保持右/下边界不动）
    assert_eq!(compute_resize_rect(100, 200, 400, 300, 500, 500, true, false, true, false), (460, 460, 40, 40));
    assert_eq!(compute_resize_rect(100, 200, 400, 300, -500, -500, false, true, false, true), (100, 200, 40, 40));
}

#[test]
fn wallpaper_library_migration_and_operations() {
    use crate::model::{Wallpaper, WallpaperSetting};

    // 旧配置：只有 base 与副屏各自的图片，没有 library
    let mut wp = Wallpaper::default();
    wp.image_path = Some("assets/a.jpg".into());
    wp.monitor_settings.insert(
        r"\\.\DISPLAY2".into(),
        WallpaperSetting { image_path: Some("assets/b.png".into()), ..Default::default() },
    );
    wp.ensure_library();
    assert_eq!(wp.library.len(), 2);
    assert_eq!(wp.library[0].device, "");
    assert_eq!(wp.library[1].device, r"\\.\DISPLAY2");
    // 再次迁移不重复添加
    wp.ensure_library();
    assert_eq!(wp.library.len(), 2);

    let id_a = wp.library[0].id.clone();
    let id_b = wp.library[1].id.clone();
    assert!(wp.is_item_active(&wp.library[0]));
    // 新增一张主屏壁纸并选用
    let c = wp.add_item("", "c.jpg", "assets/c.jpg".into());
    assert!(wp.select_item(&c.id));
    assert_eq!(wp.active_image("").as_deref(), Some("assets/c.jpg"));
    assert_eq!(wp.active_image(r"\\.\DISPLAY2").as_deref(), Some("assets/b.png"));
    // 换图时当前使用中的图片同步更新
    assert!(wp.replace_item(&c.id, "d.jpg".into(), "assets/d.jpg".into()));
    assert_eq!(wp.active_image("").as_deref(), Some("assets/d.jpg"));
    assert_eq!(wp.item(&c.id).unwrap().name, "d.jpg");
    // 删除当前壁纸：自动改用同显示器下一张候选
    assert!(wp.remove_item(&c.id));
    assert_eq!(wp.active_image("").as_deref(), Some("assets/a.jpg"));
    assert!(wp.is_item_active(&wp.item(&id_a).unwrap()));
    // 删除最后一张主屏壁纸：主屏改为纯背景色，不影响副屏
    assert!(wp.remove_item(&id_a));
    assert_eq!(wp.active_image(""), None);
    assert!(wp.is_item_active(&wp.item(&id_b).unwrap()));
    // 清除当前选用不会删除列表项
    let before = wp.library.len();
    wp.set_active_image(r"\\.\DISPLAY2", None);
    assert_eq!(wp.active_image(r"\\.\DISPLAY2"), None);
    assert_eq!(wp.library.len(), before);
}

#[test]
fn wallpaper_backup_legacy_and_snapshot_and_thumb() {
    use crate::storage::thumbs::thumb_for;
    use crate::system::backup::{
        backup_files_dir, backup_path, load_backup, resolve_entry_file, restore_original_wallpaper,
        BackupEntry, WallpaperBackup,
    };

    let root = temp_root("backup");
    let paths = temp_paths(&root);
    let src = root.join("original.png");
    image::RgbaImage::from_pixel(320, 180, image::Rgba([10, 20, 30, 255]))
        .save(&src)
        .unwrap();

    // 无备份时还原返回 None，缩略图可生成且尺寸被限制在 192×108 内
    assert!(load_backup(&paths).is_none());
    assert_eq!(restore_original_wallpaper(&paths).unwrap(), None);
    let thumb = thumb_for(&paths, &src).expect("生成缩略图");
    assert!(thumb.is_file());
    let t = image::open(&thumb).unwrap();
    assert!(t.width() <= 192 && t.height() <= 108);
    // 缓存键稳定，重复获取返回同一路径
    assert_eq!(thumb_for(&paths, &src).unwrap(), thumb);
    // 源文件缺失时返回 None
    assert!(thumb_for(&paths, &root.join("not-exist.png")).is_none());

    // 旧版备份格式：Vec<(设备ID, 路径)> 可读取并解析尺寸/来源
    std::fs::write(
        backup_path(&paths),
        serde_json::to_vec(&vec![(String::new(), src.to_string_lossy().to_string())]).unwrap(),
    )
    .unwrap();
    let legacy = load_backup(&paths).expect("读取旧版备份");
    assert_eq!(legacy.version, 1);
    assert_eq!(legacy.entries.len(), 1);
    assert_eq!((legacy.entries[0].width, legacy.entries[0].height), (320, 180));
    assert!(!legacy.entries[0].monitor.is_empty());
    assert_eq!(resolve_entry_file(&paths, &legacy.entries[0]), Some(src.clone()));

    // 新版备份格式：优先使用备份目录内的文件快照，快照丢失时回退原路径
    let files = backup_files_dir(&paths);
    std::fs::create_dir_all(&files).unwrap();
    std::fs::copy(&src, files.join("snap.png")).unwrap();
    let backup = WallpaperBackup {
        version: 2,
        created_at: "2026-12-30 20:00:00".into(),
        entries: vec![BackupEntry {
            device: String::new(),
            monitor: "显示器 1（主显示器，320×180）".into(),
            source_path: src.to_string_lossy().to_string(),
            stored_file: Some("snap.png".into()),
            width: 320,
            height: 180,
        }],
    };
    std::fs::write(backup_path(&paths), serde_json::to_vec_pretty(&backup).unwrap()).unwrap();
    let loaded = load_backup(&paths).unwrap();
    assert_eq!(loaded.version, 2);
    assert_eq!(loaded.created_at, "2026-12-30 20:00:00");
    assert_eq!(resolve_entry_file(&paths, &loaded.entries[0]), Some(files.join("snap.png")));
    std::fs::remove_file(files.join("snap.png")).unwrap();
    assert_eq!(resolve_entry_file(&paths, &loaded.entries[0]), Some(src));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn wallpaper_library_names_migrated_uuid_friendly() {
    let mut wp = crate::model::Wallpaper::default();
    wp.image_path = Some("assets/56321e65-7626-410a-b70c-f5a638c10f22.jpg".into());
    wp.monitor_settings.insert(
        r"\\.\DISPLAY2".into(),
        crate::model::WallpaperSetting {
            image_path: Some("assets/我的风景.png".into()),
            ..Default::default()
        },
    );
    wp.ensure_library();
    assert_eq!(wp.library[0].name, "壁纸 5632");
    assert_eq!(wp.library[1].name, "我的风景.png");
}

#[test]
fn desktop_wallpaper_ids_unique_and_tolerant_to_dpi_or_phantom_entries() {
    use crate::system::monitors::{Monitor, match_desktop_wallpaper_ids};
    use windows::Win32::Foundation::RECT;
    let mon = |name: &str, left: i32, top: i32, w: i32, h: i32, primary: bool| Monitor {
        device_name: name.into(),
        left,
        top,
        width: w,
        height: h,
        primary,
    };
    let monitors = vec![
        mon(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true),
        mon(r"\\.\DISPLAY2", 1920, 0, 1920, 1080, false),
    ];
    // 顺序打乱 + 夹带一个空 ID 的伪条目
    let rects = vec![
        ("".to_string(), RECT { left: 0, top: 0, right: 3840, bottom: 1080 }),
        ("ID_B".to_string(), RECT { left: 1920, top: 0, right: 3840, bottom: 1080 }),
        ("ID_A".to_string(), RECT { left: 0, top: 0, right: 1920, bottom: 1080 }),
    ];
    let ids = match_desktop_wallpaper_ids(&monitors, &rects);
    assert_eq!(ids, vec!["ID_A".to_string(), "ID_B".to_string()]);

    // 模拟 DPI 缩放后坐标变小：按重叠面积仍能配对，且两台不会分到同一个 ID
    let scaled = vec![
        ("ID_A".to_string(), RECT { left: 0, top: 0, right: 1280, bottom: 720 }),
        ("ID_B".to_string(), RECT { left: 1280, top: 0, right: 2560, bottom: 720 }),
    ];
    let ids = match_desktop_wallpaper_ids(&monitors, &scaled);
    assert_eq!(ids, vec!["ID_A".to_string(), "ID_B".to_string()]);
    assert_ne!(ids[0], ids[1]);

    // 没有可用 ID 时返回空串（Win7 回退全局设置）
    let ids = match_desktop_wallpaper_ids(&monitors, &[]);
    assert_eq!(ids, vec![String::new(), String::new()]);
}

#[test]
fn primary_device_settings_are_normalized_to_base() {
    let mut wp = Wallpaper::default();
    wp.image_path = Some("assets/primary_old.jpg".into());
    wp.monitor_settings.insert(
        r"\\.\DISPLAY1".into(),
        WallpaperSetting {
            image_path: Some("assets/now_primary.png".into()),
            back_color: Rgba::WHITE,
            ..Default::default()
        },
    );
    wp.library.push(WallpaperItem {
        id: "1".into(),
        name: "旧主屏".into(),
        device: String::new(),
        image_path: "assets/primary_old.jpg".into(),
    });
    wp.library.push(WallpaperItem {
        id: "2".into(),
        name: "新主屏".into(),
        device: r"\\.\DISPLAY1".into(),
        image_path: "assets/now_primary.png".into(),
    });
    wp.monitor_settings.insert(
        r"\\.\DISPLAY2".into(),
        WallpaperSetting {
            image_path: Some("assets/second.png".into()),
            ..Default::default()
        },
    );
    wp.library.push(WallpaperItem {
        id: "3".into(),
        name: "副屏".into(),
        device: r"\\.\DISPLAY2".into(),
        image_path: "assets/second.png".into(),
    });

    wp.normalize_primary_device(r"\\.\DISPLAY1");
    assert_eq!(wp.monitor_settings.len(), 1);
    assert!(wp.monitor_settings.contains_key(r"\\.\DISPLAY2"));
    assert!(wp.monitor_settings.get(r"\\.\DISPLAY1").is_none());
    assert_eq!(wp.image_path.as_deref(), Some("assets/now_primary.png"));
    assert_eq!(wp.back_color, Rgba::WHITE);
    // 原主屏与现在的主屏壁纸项都归主屏，副屏项不受影响
    assert_eq!(wp.library.len(), 3);
    assert_eq!(wp.library.iter().filter(|i| i.device.is_empty()).count(), 2);
    assert_eq!(wp.library.iter().filter(|i| i.device == r"\\.\DISPLAY2").count(), 1);
    assert_eq!(wp.active_image("").as_deref(), Some("assets/now_primary.png"));
    assert_eq!(wp.active_image(r"\\.\DISPLAY2").as_deref(), Some("assets/second.png"));
}

#[test]
fn preview_refresh_does_not_remove_regenerated_tmp_wallpapers() {
    use crate::ui::preview::stale_tmp_files;
    let old = vec![
        PathBuf::from("x/MyWallPaperTmp_0.bmp"),
        PathBuf::from("x/MyWallPaperTmp_1.bmp"),
    ];
    // 原地覆盖写入同一批文件时，一个都不能删
    assert!(stale_tmp_files(&old, &old).is_empty());
    // 显示器减少时，只删多出来的旧文件
    let fewer = vec![PathBuf::from("x/MyWallPaperTmp_0.bmp")];
    assert_eq!(stale_tmp_files(&old, &fewer), vec![PathBuf::from("x/MyWallPaperTmp_1.bmp")]);
}
