use claude_projects_menu::logic::config::{Tool, MAX_TOOLS};
use eframe::egui::{self, RichText, Ui};

use crate::app::SettingsApp;
use crate::theme::{accent, hex_picker};
use crate::widgets::{button, card, page_title, plain_card, row, switch, text_field};

const EXAMPLES: [(&str, &str); 6] = [
    ("Check connection", "ping 1.1.1.1"),
    ("My IP address", "ipconfig"),
    ("Clear the DNS cache", "ipconfig /flushdns"),
    ("Look up a domain", "nslookup example.com"),
    ("Ports in use", "netstat -ano"),
    ("Running containers", "docker ps"),
];

enum Change { Up, Down, Remove }

pub fn show(app: &mut SettingsApp, ui: &mut Ui) {
    page_title(ui, "Tools", "Commands you use often. They are listed under \u{201c}Tools\u{201d} in the menu.");

    card(ui, "Menu", |ui| {
        row(ui, "Show in the menu", "Turn this off to hide \u{201c}Tools\u{201d} without losing your commands. It is also hidden while there are no commands.", |ui| {
            switch(ui, &mut app.cfg.show_tools, "Show in the menu");
        });
    });

    ui.horizontal(|ui| {
        ui.add_enabled_ui(app.cfg.tools.len() < MAX_TOOLS, |ui| {
            if button(ui, "Add a command").clicked() { add(app, "", ""); }
            ui.menu_button("Add an example", |ui| {
                for (name, command) in EXAMPLES {
                    if ui.button(name).on_hover_text(command).clicked() { add(app, name, command); }
                }
            });
        });
        if app.cfg.tools.len() >= MAX_TOOLS {
            ui.label(RichText::new(format!("The list is full ({MAX_TOOLS} commands).")).weak());
        }
    });
    ui.add_space(8.0);

    if app.cfg.tools.is_empty() {
        ui.label(RichText::new("No commands yet. Each one opens in its own terminal tab, only when you click it.").weak());
    }
    let count = app.cfg.tools.len();
    let mut change = None;
    for (i, tool) in app.cfg.tools.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            if let Some(c) = tool_card(ui, tool, i > 0, i + 1 < count) { change = Some((i, c)); }
        });
        ui.add_space(6.0);
    }
    match change {
        Some((i, Change::Up)) => app.cfg.tools.swap(i, i - 1),
        Some((i, Change::Down)) => app.cfg.tools.swap(i, i + 1),
        Some((i, Change::Remove)) => { app.cfg.tools.remove(i); }
        None => {}
    }
}

fn add(app: &mut SettingsApp, name: &str, command: &str) {
    let palette = &app.cfg.palette;
    let color = palette.get(app.cfg.tools.len() % palette.len().max(1)).cloned().unwrap_or_else(|| "#64748B".into());
    app.cfg.tools.push(Tool { name: name.into(), command: command.into(), color });
}

fn tool_card(ui: &mut Ui, tool: &mut Tool, can_go_up: bool, can_go_down: bool) -> Option<Change> {
    let mut change = None;
    plain_card(ui, |ui| {
        row(ui, "Name", "Shown in the menu and on the terminal tab.", |ui| {
            text_field(ui, &mut tool.name, "for example: My IP address");
        });
        row(ui, "Command", "Typed into a new terminal tab for you, in your user folder. The tab stays open, so you can read the result.", |ui| {
            text_field(ui, &mut tool.command, "for example: ipconfig");
        });
        row(ui, "Color", "The color of the menu icon and the terminal tab.", |ui| {
            hex_picker(ui, &mut tool.color);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, "Remove").clicked() { change = Some(Change::Remove); }
                ui.add_enabled_ui(can_go_down, |ui| if button(ui, "Move down").clicked() { change = Some(Change::Down); });
                ui.add_enabled_ui(can_go_up, |ui| if button(ui, "Move up").clicked() { change = Some(Change::Up); });
            });
        });
        if !tool.is_usable() {
            ui.colored_label(accent(ui), "It appears in the menu once it has a name and a command.");
        }
    });
    change
}
