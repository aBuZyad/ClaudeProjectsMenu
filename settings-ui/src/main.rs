// Settings UI entry point.
//
// Uses eframe (egui framework). Five pages: General, Projects, Tools, Colors, About.
// Changes are saved to `config.json` in the folder `config::user_data_dir()` names.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod theme;
mod tabs;
mod widgets;

use eframe::{egui, NativeOptions};

/// Without it the window shows the icon of the egui library.
const ICON: &[u8] = include_bytes!("../../package/Assets/Square44x44Logo.targetsize-256.png");

fn main() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([940.0, 700.0])
            .with_min_inner_size([760.0, 500.0])
            .with_title("Claude Projects Settings")
            .with_icon(eframe::icon_data::from_png_bytes(ICON).expect("the icon is a valid PNG")),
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

#[cfg(test)]
mod tests {
    #[test]
    fn window_icon_is_valid() {
        let icon = eframe::icon_data::from_png_bytes(super::ICON).unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}
