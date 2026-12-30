//! Desktop launcher of Not Another Business System: connect to a server and open it in the
//! browser. The launcher holds no business data and no passwords.

// No console window next to the launcher on Windows.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod address;
mod app;
mod certificate;
mod config;
mod desktop;
mod discovery;
mod network;
mod server;
mod texts;
mod theme;

use std::{process::ExitCode, sync::Arc};

use eframe::egui::{Vec2, ViewportBuilder};

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("nabs-launcher {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let store = match config::Store::user() {
        Ok(store) => store,
        Err(error) => return failed(&error),
    };
    let Some(workshop) = server::Workshop::user() else {
        return failed(&config::ConfigError::NoHome);
    };
    let mut viewport = ViewportBuilder::default()
        .with_app_id(desktop::APP_ID)
        .with_inner_size(Vec2::new(640.0, 700.0))
        .with_min_inner_size(Vec2::new(480.0, 420.0));
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let run = eframe::run_native(
        "Not Another Business System",
        options,
        Box::new(|context| {
            Ok(Box::new(app::App::new(
                &context.egui_ctx,
                store,
                Arc::new(network::Https),
                Arc::new(desktop::Native),
                Arc::new(discovery::Mdns),
                workshop,
                texts::Language::of_desktop(),
            )))
        }),
    );
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => failed(&error),
    }
}

fn failed(error: &dyn std::error::Error) -> ExitCode {
    eprintln!("nabs-launcher: {error}");
    ExitCode::FAILURE
}
