use claude_projects_menu::logic::config;
use eframe::egui::{self, RichText, Ui};

use crate::app::SettingsApp;
use crate::theme::{accent, hex_picker, parse_hex};
use crate::widgets::{ask, button, card, page_title, row};

pub fn show(app: &mut SettingsApp, ui: &mut Ui) {
    page_title(ui, "Colors", "Each project gets its own color from this list and keeps it.");

    let projects = app.projects().iter().filter(|p| !p.hidden).count();
    let colors = app.cfg.palette.len();
    let mut changed = false;

    card(ui, "Color list", |ui| {
        if projects > colors {
            ui.colored_label(accent(ui), format!(
                "You have {projects} projects and {colors} colors, so some projects share a color. Add more colors to avoid this."
            ));
            ui.add_space(4.0);
        }
        let mut remove = None;
        let columns = ((ui.available_width() / 215.0) as usize).max(1);
        egui::Grid::new("palette").num_columns(columns).spacing([18.0, 8.0]).show(ui, |ui| {
            for (i, color) in app.cfg.palette.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= hex_picker(ui, color);
                    let valid = parse_hex(color).is_some();
                    let field = egui::TextEdit::singleline(color).desired_width(92.0)
                        .text_color_opt((!valid).then_some(accent(ui)));
                    changed |= ui.add(field).on_hover_text(if valid {
                        "The color's code: # and six letters or digits."
                    } else {
                        "This is not a color code. Use # and six letters or digits, such as #27AE60."
                    }).changed();
                    if colors > 1 && ui.small_button("✖").on_hover_text("Remove this color").clicked() { remove = Some(i); }
                });
                if (i + 1) % columns == 0 { ui.end_row(); }
            }
        });
        if let Some(i) = remove { app.cfg.palette.remove(i); changed = true; }

        ui.add_space(8.0);
        let asking = egui::Id::unique("restore colors");
        ui.horizontal(|ui| {
            if button(ui, "Add a color").clicked() { app.cfg.palette.push("#888888".to_string()); changed = true; }
            if app.cfg.palette != config::default_palette() && button(ui, "Restore the original colors").clicked() {
                ui.data_mut(|d| d.insert_temp(asking, true));
            }
        });
        if ui.data(|d| d.get_temp::<bool>(asking)).unwrap_or(false) {
            let answer = ask(ui.ctx(), "Restore the original colors?", "The colors you added or changed in this list will be removed.", &["Restore", "Cancel"]);
            if answer.is_some() { ui.data_mut(|d| d.insert_temp(asking, false)); }
            if answer == Some(0) { app.cfg.palette = config::default_palette(); changed = true; }
        }
    });

    card(ui, "Icons", |ui| {
        row(ui, "Icon quality", "How sharp the round icons in the menu are. Choose a larger one if they look blurry on a big or high-resolution screen.", |ui| {
            for (label, size) in [("Normal", 32u32), ("High", 48), ("Highest", 64)] {
                if ui.selectable_label(app.cfg.icon_size == size, label).clicked() { app.cfg.icon_size = size; }
            }
        });
        ui.label(RichText::new("Changes appear the next time you open the menu.").small().weak());
    });

    if changed { app.refresh_projects(); }
}
