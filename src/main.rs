#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod app;
mod automation;
mod cleanup;
mod config;
mod junction;
mod persistence;
mod relocation;
mod scanner;
mod storage;
mod ui;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = config::AppConfig::load().unwrap_or_else(|error| {
        tracing::warn!(%error, "Could not load settings; using defaults");
        config::AppConfig::default()
    });
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([980.0, 660.0])
            .with_min_inner_size([
                ui::tokens::layout::MIN_WINDOW_WIDTH,
                ui::tokens::layout::MIN_WINDOW_HEIGHT,
            ])
            .with_title("DiskPilot")
            .with_icon(ui::icons::app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "DiskPilot",
        options,
        Box::new(move |creation_context| {
            if !ui::theme::install_system_font(&creation_context.egui_ctx) {
                tracing::debug!("Segoe UI was not found; using the bundled interface font");
            }
            let app: Box<dyn eframe::App> = Box::new(app::DiskPilotApp::new(config));
            Ok(app)
        }),
    )
}
