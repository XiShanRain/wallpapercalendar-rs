mod model;
mod render;
mod storage;
mod system;
mod ui;
#[cfg(test)]
mod tests;

use anyhow::Result;
use gpui::{
    App, AppContext, BorrowAppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(args) {
        eprintln!("壁纸月历3：{e:#}");
    }
}

fn run(args: Vec<String>) -> Result<()> {
    let paths = storage::Paths::from_executable()?;

    // 带任意参数（如开机自启 `-a` / 计划任务）：静默应用后退出，不打开窗口
    if !args.is_empty() {
        let mut group = storage::load_config(&paths)?;
        system::autostart::auto_use_program(&mut group, &paths)?;
        storage::save_config(&paths, &group)?;
        return Ok(());
    }

    if !system::single_instance::acquire_single_instance() {
        system::single_instance::activate_existing_window();
        return Ok(());
    }

    // 对应 C# App.OnStartup：正常启动先调用 ShowDesktop() 显示桌面
    system::wallpaper_win::show_desktop();

    let state = ui::state::AppState::new(paths.clone())?;
    application().run(move |cx: &mut App| {
        cx.set_global(state);
        let bounds = Bounds::centered(None, size(px(300.0), px(640.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(280.0), px(360.0))),
                is_resizable: true,
                ..Default::default()
            },
            |window, cx| {
                // Alt+F4 / 系统关闭消息也先还原预览并保存配置
                window.on_window_should_close(cx, |_, cx| {
                    cx.update_global(|s: &mut ui::state::AppState, _| {
                        s.stop_preview();
                        let _ = s.save();
                    });
                    true
                });
                cx.new(|cx| ui::root::RootView::new(cx))
            },
        )
        .detach_and_log_err(cx);
        // 启动即进入桌面位置预览：桌面显示可直接拖动的月历/短语，调好位置后点「应用到桌面」固化壁纸
        cx.update_global(|s: &mut ui::state::AppState, _| s.start_startup_preview());
        cx.activate(true);
    });
    Ok(())
}
