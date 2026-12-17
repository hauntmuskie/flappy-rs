#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
mod game;
mod scene;
mod storage;
mod ui;

use std::borrow::Cow;

use gpui::{
    App, AppContext, Bounds, QuitMode, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use gpui_platform::application;

use crate::app::{FlappyApp, LaunchOptions};

fn main() {
    let mut options = LaunchOptions::default();
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--mute" | "-m" => options.muted = true,
            "--reset-best" => options.reset_best = true,
            "--autopilot" | "--demo" => options.autopilot = true,
            _ => {}
        }
    }
    if std::env::var("FLAPPY_AUTOPILOT").is_ok_and(|value| value == "1") {
        options.autopilot = true;
    }
    if std::env::var("FLAPPY_MUTE").is_ok_and(|value| value == "1") {
        options.muted = true;
    }

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            load_fonts(cx);
            let bounds = Bounds::centered(None, size(px(480.0), px(760.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(360.0), px(570.0))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Flappy Bird".into()),
                        ..Default::default()
                    }),
                    app_id: Some("flappy-bird".into()),
                    ..Default::default()
                },
                move |window, cx| cx.new(|cx| FlappyApp::new(window, cx, options)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

fn load_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/LilitaOne-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/MPLUSRounded1c-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/MPLUSRounded1c-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/MPLUSRounded1c-ExtraBold.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("failed to load embedded fonts: {error:#}");
    }
}
