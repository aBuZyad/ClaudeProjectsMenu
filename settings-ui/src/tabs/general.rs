use std::path::PathBuf;

use claude_projects_menu::logic::config::{Theme, MAX_RECENT};
use claude_projects_menu::logic::{discovery, folder_dialog};
use eframe::egui::{self, Ui};

use crate::app::SettingsApp;
use crate::theme;
use crate::widgets::{button, card, command_rows, page_title, row, text_field};

pub fn show(app: &mut SettingsApp, ui: &mut Ui) {
    page_title(ui, "General", "These settings apply to all projects.");

    card(ui, "Opening a project", |ui| {
        let mut command = Some(app.cfg.open_command.clone());
        if command_rows(ui, "general", &mut command, false) {
            app.cfg.open_command = command.unwrap_or_default();
        }
        window_row(app, ui);
    });

    card(ui, "Menu", |ui| {
        row(ui, "Recent projects at the top", "The projects you used last are listed first, above the others. Set 0 to turn this off.", |ui| {
            ui.add(egui::Slider::new(&mut app.cfg.recent_count, 0..=MAX_RECENT));
        });
        row(ui, "Menu name", "The name you see when you right-click a folder.", |ui| {
            text_field(ui, &mut app.cfg.menu_labels.projects_submenu, "Claude Projects");
        });
        row(ui, "Settings name", "The name of the menu entry that opens this window.", |ui| {
            text_field(ui, &mut app.cfg.menu_labels.settings_item, "Settings");
        });
    });

    card(ui, "Look of this window", |ui| {
        row(ui, "Theme", "\u{201c}Same as Windows\u{201d} follows the dark or light mode of your computer.", |ui| {
            for (label, value) in [("Dark", Theme::Dark), ("Light", Theme::Light), ("Same as Windows", Theme::System)] {
                if ui.selectable_label(app.cfg.theme == value, label).clicked() {
                    app.cfg.theme = value;
                    theme::apply(ui.ctx(), value);
                }
            }
        });
    });

    egui::CollapsingHeader::new("More options").show_unindented(ui, |ui| {
        ui.add_space(6.0);
        card(ui, "Finding projects", |ui| {
            row(ui, "Claude's folder", "The folder where Claude Code keeps its history. The project list comes from it. Leave empty to find it automatically.", |ui| {
                let mut text = app.cfg.claude_home.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "Choose…").clicked() {
                        if let Some(p) = folder_dialog::pick_folder("Choose Claude's folder") {
                            text = p.display().to_string();
                        }
                    }
                    text_field(ui, &mut text, "Automatic");
                });
                app.cfg.claude_home = if text.is_empty() { None } else { Some(PathBuf::from(&text)) };
            });
            if app.cfg.claude_home.as_deref().is_some_and(|p| discovery::find_claude_home(Some(p)).is_none()) {
                ui.colored_label(theme::accent(ui), "No Claude history was found in this folder.");
            }
            row(ui, "Name guesses", "Used only when Claude did not record a project's full path. The path is then guessed from its short name, trying up to this many matches. 5 is a good choice.", |ui| {
                ui.add(egui::Slider::new(&mut app.cfg.max_ambiguous_candidates, 1..=50));
            });
        });
        card(ui, "Cleaning up", |ui| {
            row(ui, "Deleted projects", "Windows Terminal remembers a tab name and color for each project. This removes them for projects whose folder no longer exists. Your files are not touched.", |ui| {
                if button(ui, "Clean up").clicked() { app.prune_stale_tabs(); }
            });
        });
    });
}

fn window_row(app: &mut SettingsApp, ui: &mut Ui) {
    const CHOICES: [(&str, &str); 3] =
        [("", "Let Windows Terminal decide"), ("last", "The window I used last"), ("new", "A new window")];
    let current = app.cfg.force_window_id.clone().unwrap_or_default();
    // A window name or number set by hand in the settings file is shown as it is.
    let label = CHOICES.iter().find(|c| c.0 == current)
        .map_or_else(|| format!("Window \u{201c}{current}\u{201d}"), |c| c.1.to_string());
    row(ui, "Open the tab in", "Which Windows Terminal window gets the new tab.", |ui| {
        egui::ComboBox::from_id_salt("window").selected_text(label).width(300.0).show_ui(ui, |ui| {
            for (value, text) in CHOICES {
                if ui.selectable_label(value == current, text).clicked() {
                    app.cfg.force_window_id = (!value.is_empty()).then(|| value.to_string());
                }
            }
        });
    });
}
