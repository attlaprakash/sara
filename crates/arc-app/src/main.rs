mod brand;
mod browser_view;
mod distill;
mod icons;
mod installer;
mod motion;
mod pages_ui;
mod settings_ui;
mod theme;
mod views;

use browser_view::SaraBrowserView;
use gpui_kit::{
    App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, application, px, size,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--install") {
        match installer::install_current_user() {
            Ok(path) => {
                println!("Sara Browser installed successfully at {}", path.display());
                return;
            }
            Err(err) => {
                eprintln!("Install failed: {err}");
                std::process::exit(1);
            }
        }
    }
    if args.iter().any(|a| a == "--uninstall") {
        match installer::uninstall_current_user() {
            Ok(()) => {
                println!("Sara Browser uninstalled cleanly. User data in %LOCALAPPDATA%\\sara was preserved.");
                return;
            }
            Err(err) => {
                eprintln!("Uninstall failed: {err}");
                std::process::exit(1);
            }
        }
    }

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Required on Windows so native WebView2 child HWNDs composite visibly inside GPUI windows.
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "1");
    }

    application().run(|cx: &mut App| {
        gpui_kit::init(cx);

        let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("sara.".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| SaraBrowserView::new(window, cx)),
        )
        .detach();

        cx.activate(true);
    });
}
