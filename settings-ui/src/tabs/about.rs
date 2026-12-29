use claude_projects_menu::logic::notice;
use claude_projects_menu::logic::update::{self, Version};
use eframe::egui::{RichText, Ui};

use crate::app::SettingsApp;
use crate::widgets::{button, card, page_title, row, switch};

pub fn show(app: &mut SettingsApp, ui: &mut Ui) {
    page_title(ui, "Claude Projects Menu", concat!("Version ", env!("CARGO_PKG_VERSION"), " · by BuZyad Labs"));

    card(ui, "About", |ui| {
        ui.label("Right-click a folder or the desktop, then choose a project to open it in its own colored terminal tab.");
        ui.label(RichText::new("Your projects stay on your computer. The tool goes online only to look for a newer version.").weak());
    });

    card(ui, "Updates", |ui| {
        row(ui, "Look for updates", "Once a day, after you open a project, the tool asks GitHub which version is the newest. Nothing about you or your projects is sent, and nothing is installed by itself.", |ui| {
            switch(ui, &mut app.cfg.check_for_updates, "Look for updates");
        });
        row(ui, "Newest version", "To update, download the new Setup file and open it. Your settings are kept.", |ui| {
            let newer = app.latest.filter(|v| *v > Version::current());
            if app.is_checking_for_update() {
                ui.label(RichText::new("Checking…").weak());
                return;
            }
            match (newer, app.latest) {
                (Some(v), _) => {
                    ui.label(format!("Version {v} is available."));
                    if button(ui, "Open download page").clicked() {
                        if let Err(e) = update::open_download_page() { app.set_status(e); }
                    }
                }
                (None, Some(_)) => { ui.label("You have the newest version."); }
                (None, None) => { ui.label(RichText::new("Not checked yet.").weak()); }
            }
            if button(ui, "Check now").clicked() { app.check_for_update(); }
        });
    });

    card(ui, "Help with problems", |ui| {
        let data_dir = app.cfg.data_dir.clone();
        row(ui, "Error list", "When a project cannot be opened, the reason and the time are written here.", |ui| {
            let log = data_dir.as_deref().map(notice::error_log).filter(|f| f.is_file());
            match log {
                Some(file) => if button(ui, "Open").clicked() { open(app, "notepad.exe", &file) },
                None => { ui.label(RichText::new("No errors so far.").weak()); }
            }
        });
        row(ui, "Settings folder", "Where this window saves your settings. Copy it to keep a backup.", |ui| {
            match data_dir.filter(|d| d.is_dir()) {
                Some(dir) => if button(ui, "Open").clicked() { open(app, "explorer.exe", &dir) },
                None => { ui.label(RichText::new("Nothing saved yet.").weak()); }
            }
        });
    });
}

fn open(app: &mut SettingsApp, program: &str, target: &std::path::Path) {
    if let Err(e) = std::process::Command::new(program).arg(target).spawn() {
        app.set_status(format!("Could not open it: {e}"));
    }
}
