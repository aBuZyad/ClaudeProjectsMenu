use claude_projects_menu::logic::config::{same_path, ProjectRule};
use claude_projects_menu::logic::discovery::Project;
use claude_projects_menu::logic::folder_dialog;
use eframe::egui::{self, collapsing_header::CollapsingState, RichText, Ui};

use crate::app::SettingsApp;
use crate::picture;
use crate::theme::{hex_picker, semibold};
use crate::widgets::{
    button, color_dot, command_rows, describe_command, page_title, plain_card, row, switch, text_field,
};

pub fn show(app: &mut SettingsApp, ui: &mut Ui) {
    page_title(ui, "Projects", "Click a project to change its name, color or what happens when it opens.");

    ui.horizontal(|ui| {
        if button(ui, "Add a folder…").on_hover_text("Show a folder in the menu even if you never used Claude in it.").clicked() {
            if let Some(path) = folder_dialog::pick_folder("Choose a project folder") {
                if app.projects().iter().any(|p| same_path(&p.path, &path)) {
                    app.set_status("This folder is already in the list.");
                } else {
                    app.cfg.rule_mut(&path).added = true;
                    app.refresh_projects();
                }
            }
        }
        if button(ui, "Refresh").on_hover_text("Look for projects again.").clicked() { app.refresh_projects(); }
        text_field(ui, &mut app.project_filter, "Search");
    });
    ui.add_space(8.0);

    let wanted = app.project_filter.trim().to_lowercase();
    let list: Vec<Project> = app.projects().iter()
        .filter(|p| [p.name.to_lowercase(), p.path.to_string_lossy().to_lowercase()].iter().any(|t| t.contains(&wanted)))
        .cloned().collect();
    if list.is_empty() {
        ui.label(RichText::new(if wanted.is_empty() {
            "No projects yet. A folder appears here after you use Claude in it, or when you add it."
        } else {
            "No project matches your search."
        }).weak());
    }
    for project in &list {
        project_card(app, ui, project);
        ui.add_space(6.0);
    }
}

fn project_card(app: &mut SettingsApp, ui: &mut Ui, project: &Project) {
    let id = ui.make_persistent_id(("project", &project.path));
    plain_card(ui, |ui| {
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let header = ui.horizontal(|ui| {
            let shown = project.icon.as_deref().is_some_and(|f| picture::show(ui, f, 18.0, project.hidden));
            if !shown { color_dot(ui, &project.color, project.hidden); }
            let mut tags = Vec::new();
            if project.pinned { tags.push("At the top"); }
            if project.hidden { tags.push("Hidden"); }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    let name = semibold(&project.name, 14.5);
                    ui.add(egui::Label::new(if project.hidden { name.weak() } else { name }).selectable(false));
                    if !tags.is_empty() {
                        ui.add(egui::Label::new(RichText::new(tags.join(" · ")).small().weak()).selectable(false));
                    }
                });
                let about = format!("{}  ·  {}", project.path.display(), describe_command(&project.command));
                ui.add(egui::Label::new(RichText::new(about).small().weak()).truncate().selectable(false));
            });
        }).response;
        let area = header.rect.with_max_x(ui.max_rect().right());
        let header = ui.interact(area, id.with("header"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        header.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &project.name));
        if header.has_focus() {
            ui.painter().rect_stroke(area.expand(3.0), 4.0, ui.visuals().widgets.hovered.bg_stroke, egui::StrokeKind::Outside);
        }
        let arrow = egui::Rect::from_center_size(area.right_center() - egui::vec2(8.0, 0.0), egui::Vec2::splat(14.0));
        egui::collapsing_header::paint_default_icon(
            &mut ui.new_child(egui::UiBuilder::new().max_rect(arrow)),
            state.openness(ui.ctx()),
            &header.clone().with_new_rect(arrow),
        );
        if header.clicked() { state.toggle(ui); }
        state.show_body_unindented(ui, |ui| {
            ui.add_space(4.0);
            ui.separator();
            edit(app, ui, project);
        });
    });
}

fn edit(app: &mut SettingsApp, ui: &mut Ui, project: &Project) {
    let before = app.cfg.rule(&project.path).cloned().unwrap_or_else(|| ProjectRule::new(&project.path));
    let mut rule = before.clone();

    row(ui, "Name", "Shown in the menu and on the terminal tab. The folder itself is not renamed. Leave empty to use the folder's name.", |ui| {
        let mut name = rule.name.clone().unwrap_or_default();
        text_field(ui, &mut name, &project.folder_name());
        rule.name = (!name.trim().is_empty()).then_some(name);
    });
    row(ui, "Color", "The color of the terminal tab, and of the dot in the menu. Automatic picks one that other projects do not use.", |ui| {
        let mut color = project.color.clone();
        if hex_picker(ui, &mut color) { rule.color = Some(color); }
        let old_choice = app.cfg.overrides.contains_key(&project.folder_name());
        if rule.color.is_some() || old_choice {
            if button(ui, "Automatic").clicked() {
                rule.color = None;
                app.cfg.overrides.remove(&project.folder_name());
                app.refresh_projects();
            }
        } else {
            ui.label(RichText::new("Automatic").weak());
        }
    });
    row(ui, "Icon", "A picture shown on the terminal tab, and in the menu instead of the colored dot. Clickzy keeps its own copy, so you may move or delete the file.", |ui| {
        if let Some(file) = &project.icon { picture::show(ui, file, 24.0, false); }
        if button(ui, "Choose a picture\u{2026}").on_hover_text("A PNG or ICO file. A square one looks best. Empty space around the drawing is cut off.").clicked() {
            if let Some(file) = folder_dialog::pick_file("Choose a picture", "Pictures (PNG, ICO)", "*.png;*.ico") {
                let copied = app.cfg.data_dir.as_deref()
                    .map_or_else(|| Err("The settings folder was not found.".into()), |dir| picture::import(dir, &file));
                match copied {
                    Ok(name) => rule.icon = Some(name),
                    Err(e) => app.set_status(e),
                }
            }
        }
        if rule.icon.is_none() {
            ui.label(RichText::new("None").weak());
        } else if button(ui, "Remove").clicked() {
            rule.icon = None;
        }
    });
    command_rows(ui, &project.path.to_string_lossy(), &mut rule.command, true);
    row(ui, "Keep at the top", "Always listed first in the menu, above the recent projects. The menu has room for 8 projects; the rest are under \u{201c}Other projects\u{201d}.", |ui| {
        switch(ui, &mut rule.pinned, "Keep at the top");
    });
    row(ui, "Hide from the menu", "The project stays in this list, so you can show it again. Its files are not touched.", |ui| {
        switch(ui, &mut rule.hidden, "Hide from the menu");
    });
    if rule.added {
        row(ui, "Added by you", "Takes the folder off this list. Its files are not touched.", |ui| {
            if button(ui, "Remove from the list").clicked() { rule = ProjectRule::new(&project.path); }
        });
    }

    if rule != before {
        if rule.is_default() {
            app.cfg.projects.retain(|r| r.path != before.path);
        } else {
            *app.cfg.rule_mut(&project.path) = rule;
        }
        app.refresh_projects();
    }
}
