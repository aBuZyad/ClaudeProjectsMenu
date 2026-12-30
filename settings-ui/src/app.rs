//! Main application state + `eframe::App` impl.

use std::path::PathBuf;
use std::thread::JoinHandle;

use claude_projects_menu::logic::config::{self, Config, ConfigError};
use claude_projects_menu::logic::discovery::{self, Project};
use claude_projects_menu::logic::update::{self, Version};
use claude_projects_menu::logic::{terminal, wt_fragment};
use eframe::egui::{self, RichText};

use crate::{picture, tabs, theme, widgets};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab { General, Projects, Tools, Colors, About }

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::General, Tab::Projects, Tab::Tools, Tab::Colors, Tab::About];
    fn label(self) -> &'static str {
        match self {
            Tab::General  => "General",
            Tab::Projects => "Projects",
            Tab::Tools    => "Tools",
            Tab::Colors   => "Colors",
            Tab::About    => "About",
        }
    }
}

pub struct SettingsApp {
    pub cfg: Config,
    /// The settings as they are on disk, to tell whether something changed.
    saved: String,
    pub current_tab: Tab,
    status: Option<(String, f32)>, // (message, seconds remaining)
    /// Stays on screen until settings are saved, e.g. after damage.
    warning: Option<String>,
    /// Set when saving would destroy a damaged file that could not be copied.
    save_blocked: bool,
    /// All projects with the current (also unsaved) settings, by folder name.
    projects: Option<Vec<Project>>,
    pub project_filter: String,
    /// The newest version known; `None` = never checked.
    pub latest: Option<Version>,
    /// A running "Check now".
    update_check: Option<JoinHandle<Result<(), String>>>,
    asking_to_close: bool,
    closing: bool,
}

impl SettingsApp {
    pub fn new(ctx: &egui::Context) -> Self {
        // install_root hint = the EXE's directory (for icons resolution).
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
        let data_dir = config::user_data_dir();
        let (mut warning, mut save_blocked) = (None, false);
        let cfg = config::load(exe_dir.as_deref()).unwrap_or_else(|error| {
            (warning, save_blocked) = explain_damage(&error, data_dir.as_deref().map(config::keep_damaged_copy));
            Config { install_root: exe_dir.unwrap_or_default(), data_dir, ..Config::default() }
        });
        theme::install_fonts(ctx);
        theme::apply(ctx, cfg.theme);
        Self::with_config(cfg, warning, save_blocked)
    }

    fn with_config(cfg: Config, warning: Option<String>, save_blocked: bool) -> Self {
        Self {
            saved: config::serialize(&cfg),
            latest: cfg.data_dir.as_deref().and_then(update::latest),
            update_check: None,
            cfg,
            current_tab: Tab::General,
            status: None,
            warning,
            save_blocked,
            projects: None,
            project_filter: String::new(),
            asking_to_close: false,
            closing: false,
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), 5.0));
    }

    fn is_dirty(&self) -> bool {
        config::serialize(&self.cfg) != self.saved
    }

    /// Returns whether the settings are on disk.
    fn save(&mut self) -> bool {
        if self.save_blocked {
            self.set_status("Not saved. See the message at the top.");
            return false;
        }
        if let Err(e) = config::save_user(&self.cfg) {
            self.set_status(format!("Not saved: {e}"));
            return false;
        }
        self.saved = config::serialize(&self.cfg);
        self.warning = None;
        // Prepare the terminal tabs now, so that opening a project needs no wait.
        let synced = self.cfg.data_dir.as_deref().map_or(Ok(()), terminal::sync_tabs);
        // Only now: until the sync, the tab profiles still name the old icons.
        if let (Ok(()), Some(dir)) = (&synced, self.cfg.data_dir.as_deref()) {
            let used: Vec<&str> = self.cfg.projects.iter().filter_map(|r| r.icon.as_deref()).collect();
            picture::remove_unused(dir, &used);
        }
        self.set_status(match synced {
            Ok(()) => "Saved.".to_string(),
            Err(e) => format!("Saved, but some terminal tabs were not updated: {e}"),
        });
        true
    }

    pub fn projects(&mut self) -> &[Project] {
        self.projects.get_or_insert_with(|| {
            let mut list = discovery::discover_preview(&self.cfg);
            // By folder, so that rows do not move while a name is being typed.
            list.sort_by_key(|p| (p.folder_name().to_lowercase(), p.path.clone()));
            list
        })
    }

    /// Call after a change that affects the list of projects.
    pub fn refresh_projects(&mut self) {
        self.projects = None;
    }

    /// Asks GitHub in the background, so that the window stays usable.
    pub fn check_for_update(&mut self) {
        let Some(dir) = self.cfg.data_dir.clone() else { return };
        self.update_check = Some(std::thread::spawn(move || terminal::check_for_update(&dir)));
    }

    pub fn is_checking_for_update(&self) -> bool { self.update_check.is_some() }

    fn finish_update_check(&mut self, ctx: &egui::Context) {
        let Some(task) = self.update_check.take_if(|t| t.is_finished()) else {
            if self.is_checking_for_update() { ctx.request_repaint_after(std::time::Duration::from_millis(200)); }
            return;
        };
        self.latest = self.cfg.data_dir.as_deref().and_then(update::latest);
        if let Err(e) = task.join().unwrap_or_else(|_| Err("unexpected error".into())) {
            self.set_status(format!("Could not check for updates: {e}."));
        }
    }

    /// Removes the tab profiles of deleted projects and reports how many went.
    pub fn prune_stale_tabs(&mut self) {
        let before = wt_fragment::stale_fragments().len();
        if before == 0 {
            self.set_status("Nothing to clean up.");
            return;
        }
        let result = terminal::prune_stale_tabs();
        let removed = before.saturating_sub(wt_fragment::stale_fragments().len());
        self.set_status(match result {
            Ok(()) => format!("Cleaned up {removed} deleted project(s)."),
            Err(e) => format!("Cleaned up {removed} of {before} deleted projects: {e}"),
        });
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(theme::semibold("Clickzy", 17.0));
        });
        ui.add_space(12.0);
        for tab in Tab::ALL {
            let selected = self.current_tab == tab;
            let size = egui::vec2(ui.available_width(), 36.0);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, tab.label()));
            if selected || response.hovered() || response.has_focus() {
                ui.painter().rect_filled(rect, 5.0, ui.visuals().widgets.hovered.bg_fill);
            }
            if selected {
                let bar = egui::Rect::from_center_size(rect.left_center() + egui::vec2(1.5, 0.0), egui::vec2(3.0, 16.0));
                ui.painter().rect_filled(bar, 1.5, theme::accent(ui));
            }
            ui.painter().text(
                rect.left_center() + egui::vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, tab.label(),
                egui::FontId::proportional(14.5), ui.visuals().text_color(),
            );
            if response.clicked() {
                self.current_tab = tab;
                self.refresh_projects();
            }
        }
    }

    fn draw_footer(&mut self, ui: &mut egui::Ui) {
        let dirty = self.is_dirty();
        ui.horizontal(|ui| {
            let text = match &self.status {
                Some((msg, _)) => msg.clone(),
                None if dirty => "You have changes that are not saved.".to_string(),
                None => String::new(),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, "Close").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if widgets::primary_button(ui, "Save", dirty).clicked() { self.save(); }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(text).weak()).truncate());
                });
            });
        });
    }

    /// Closing with unsaved changes asks first.
    fn guard_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing && self.is_dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.asking_to_close = true;
        }
        if !self.asking_to_close { return; }
        let answer = widgets::ask(
            ctx, "Save your changes?", "You changed some settings but did not save them.",
            &["Save", "Don't save", "Cancel"],
        );
        let Some(choice) = answer else { return };
        self.asking_to_close = false;
        if choice == 1 || (choice == 0 && self.save()) {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub fn draw(&mut self, root: &mut egui::Ui) {
        self.finish_update_check(root.ctx());
        if let Some((_, secs)) = self.status.as_mut() {
            *secs -= root.input(|i| i.unstable_dt).min(0.5);
            if *secs <= 0.0 { self.status = None; }
            root.request_repaint_after(std::time::Duration::from_millis(500));
        }

        let window = root.visuals().panel_fill;
        egui::Panel::left("pages")
            .resizable(false)
            .exact_size(190.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(window).inner_margin(egui::Margin::symmetric(8, 0)))
            .show(root, |ui| self.draw_sidebar(ui));
        egui::Panel::bottom("footer")
            .frame(egui::Frame::new().fill(window).inner_margin(egui::Margin::symmetric(20, 10)))
            .show(root, |ui| self.draw_footer(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(window).inner_margin(egui::Margin { left: 20, right: 6, top: 14, bottom: 0 }))
            .show(root, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).id_salt(self.current_tab.label()).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 14.0);
                    if let Some(text) = self.warning.clone() {
                        widgets::plain_card(ui, |ui| ui.colored_label(theme::accent(ui), text));
                        ui.add_space(12.0);
                    }
                    match self.current_tab {
                        Tab::General  => tabs::general::show(self, ui),
                        Tab::Projects => tabs::projects::show(self, ui),
                        Tab::Tools    => tabs::tools::show(self, ui),
                        Tab::Colors   => tabs::colors::show(self, ui),
                        Tab::About    => tabs::about::show(self, ui),
                    }
                    ui.add_space(12.0);
                });
            });
        self.guard_close(&root.ctx().clone());
    }
}

/// The warning for settings that could not be read, and whether saving must be
/// refused because the old file could not be copied aside.
fn explain_damage(error: &ConfigError, copy: Option<std::io::Result<Option<PathBuf>>>) -> (Option<String>, bool) {
    let start = format!("Your saved settings could not be read, so the default settings are shown. ({error})");
    match copy {
        Some(Ok(Some(copy))) => (Some(format!("{start}\nThe old file was kept as {}.", copy.display())), false),
        Some(Err(e)) => (Some(format!(
            "{start}\nThe old file could not be copied ({e}). Saving is off so that it is not lost. Close this window and try again."
        )), true),
        _ => (Some(start), false),
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(app: &mut SettingsApp, ctx: &egui::Context) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(980.0, 700.0))),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.draw(ui)).textures_delta.clear();
    }

    /// Drawing a page must never change a setting by itself.
    #[test]
    fn every_page_draws_and_changes_nothing() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let mut cfg = Config { claude_home: Some(r"Z:\none".into()), ..Config::default() };
        cfg.rule_mut(&std::env::temp_dir()).added = true;
        cfg.open_command = "my command".into();
        for name in ["My IP", ""] {
            cfg.tools.push(config::Tool { name: name.into(), command: "ipconfig".into(), color: "#112233".into() });
        }
        theme::apply(&ctx, cfg.theme);
        let mut app = SettingsApp::with_config(cfg, Some("warning".into()), false);
        for tab in Tab::ALL {
            app.current_tab = tab;
            for _ in 0..3 { frame(&mut app, &ctx); }
            assert!(!app.is_dirty(), "{tab:?}");
        }
        assert_eq!(app.projects().len(), 1);
        app.cfg.recent_count = 7;
        assert!(app.is_dirty());
    }

    #[test]
    fn saving_is_refused_while_the_old_file_is_at_risk() {
        let error = ConfigError::NoUserDir;
        assert!(explain_damage(&error, Some(Err(std::io::ErrorKind::PermissionDenied.into()))).1);
        assert!(!explain_damage(&error, Some(Ok(Some("copy".into())))).1);
        let mut app = SettingsApp::with_config(Config::default(), None, true);
        assert!(!app.save());
    }
}
