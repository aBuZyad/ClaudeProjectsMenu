// Settings UI entry point.
//
// Uses eframe (egui framework). Four pages: General, Projects, Colors, About.
// Changes are saved to `config.json` in the folder `config::user_data_dir()` names.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod theme;
mod tabs;
mod widgets;

use eframe::{egui, NativeOptions};

fn main() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([940.0, 700.0])
            .with_min_inner_size([760.0, 500.0])
            .with_title("Claude Projects Settings"),
        ..Default::default()
    };

    eframe::run_native(
        "Claude Projects Settings",
        options,
        Box::new(|cc| {
            // Load config + apply theme on first draw.
            #[cfg_attr(not(debug_assertions), allow(unused_mut))]
            let mut app = app::SettingsApp::new(&cc.egui_ctx);
            // Development builds can start on a given page, for screenshots.
            #[cfg(debug_assertions)]
            if let Some(i) = std::env::args().nth(1).and_then(|a| a.parse::<usize>().ok()) {
                app.current_tab = app::Tab::ALL[i % app::Tab::ALL.len()];
            }
            Ok(Box::new(app))
        }),
    )
}
