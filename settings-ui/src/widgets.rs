//! Building blocks shared by the pages, so that they look and behave alike.

use eframe::egui::{self, Align, Color32, Layout, Response, RichText, Sense, Ui, Vec2};

use crate::theme;

const LABEL_WIDTH: f32 = 210.0;

pub fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(theme::semibold(title, 24.0));
    ui.label(RichText::new(subtitle).weak());
    ui.add_space(14.0);
}

/// A rounded box with a heading.
pub fn card<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    let result = plain_card(ui, |ui| {
        ui.label(theme::semibold(title, 15.5));
        ui.add_space(6.0);
        content(ui)
    });
    ui.add_space(12.0);
    result
}

pub fn plain_card<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}

/// A label with a "?" that explains it, then the control.
pub fn row(ui: &mut Ui, label: &str, help: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        ui.allocate_ui_with_layout(Vec2::new(LABEL_WIDTH, 34.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(LABEL_WIDTH);
            ui.label(label);
            help_mark(ui, help);
        });
        control(ui);
    });
}

/// Small round "?"; its explanation shows on hover or keyboard focus.
pub fn help_mark(ui: &mut Ui, text: &str) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::click());
    let lit = response.hovered() || response.has_focus();
    let color = if lit { theme::accent(ui) } else { ui.visuals().weak_text_color() };
    ui.painter().circle_stroke(rect.center(), 7.5, egui::Stroke::new(1.0, color));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(11.0), color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    if response.has_focus() { response.show_tooltip_text(text); } else { response.on_hover_text(text); }
}

pub fn color_dot(ui: &mut Ui, color: &str, faded: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let c = theme::parse_hex(color).unwrap_or(Color32::GRAY);
    ui.painter().circle_filled(rect.center(), 7.5, if faded { c.gamma_multiply(0.35) } else { c });
}

/// An on/off switch in the Windows 11 style.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::click());
    if response.clicked() { *on = !*on; response.mark_changed(); }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, name));
    let t = ui.ctx().animate_bool(response.id, *on);
    let border = if *on { theme::accent(ui) } else { ui.visuals().weak_text_color() };
    let fill = if *on { theme::accent(ui) } else { Color32::TRANSPARENT };
    let outline = if response.has_focus() { ui.visuals().strong_text_color() } else { border };
    ui.painter().rect(rect, 10.0, fill, egui::Stroke::new(1.0, outline), egui::StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 5.5, if *on { Color32::WHITE } else { border });
    response
}

/// The accent-colored button for the main action.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let label = RichText::new(text).color(if enabled { Color32::WHITE } else { ui.visuals().weak_text_color() });
    let mut button = egui::Button::new(label).min_size(Vec2::new(96.0, 32.0));
    if enabled { button = button.fill(theme::ACCENT_FILL); }
    ui.add_enabled(enabled, button)
}

pub fn button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(text).min_size(Vec2::new(0.0, 32.0)))
}

pub fn text_field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let width = ui.available_width();
    ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(width).margin(egui::Margin::symmetric(8, 6)))
}

/// What happens in the new tab.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnOpen { General, Terminal, Claude, Resume, Own }

const START: &str = "claude";
const RESUME: &str = "claude --continue";

impl OnOpen {
    fn of(command: Option<&str>) -> Self {
        match command.map(str::trim) {
            None => Self::General,
            Some("") => Self::Terminal,
            Some(START) => Self::Claude,
            Some(RESUME) => Self::Resume,
            Some(_) => Self::Own,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::General  => "Same as the General page",
            Self::Terminal => "Only open the terminal",
            Self::Claude   => "Start Claude",
            Self::Resume   => "Continue the last Claude conversation",
            Self::Own      => "Run my own command",
        }
    }
}

/// Short description of a command for lists and hints.
pub fn describe_command(command: &str) -> String {
    match OnOpen::of(Some(command)) {
        OnOpen::Own => format!("Runs: {}", command.trim()),
        other => other.label().to_string(),
    }
}

/// Rows for choosing a command. `None` means "same as general" and is offered only
/// if `offer_general`. Returns whether `command` changed.
pub fn command_rows(ui: &mut Ui, salt: &str, command: &mut Option<String>, offer_general: bool) -> bool {
    // "My own command" stays selected while its text is empty or equals a preset.
    let id = egui::Id::unique(("own command", salt));
    let own = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let mut choice = if own { OnOpen::Own } else { OnOpen::of(command.as_deref()) };
    let before = command.clone();

    row(ui, "When a project opens", "What happens in the new terminal tab after you click a project in the menu.", |ui| {
        let previous = choice;
        egui::ComboBox::from_id_salt((salt, "on open")).selected_text(choice.label()).width(300.0).show_ui(ui, |ui| {
            let all = [OnOpen::General, OnOpen::Terminal, OnOpen::Claude, OnOpen::Resume, OnOpen::Own];
            for option in all.into_iter().filter(|o| *o != OnOpen::General || offer_general) {
                ui.selectable_value(&mut choice, option, option.label());
            }
        });
        if choice != previous {
            ui.data_mut(|d| d.insert_temp(id, choice == OnOpen::Own));
            match choice {
                OnOpen::General => *command = None,
                OnOpen::Terminal => *command = Some(String::new()),
                OnOpen::Claude => *command = Some(START.into()),
                OnOpen::Resume => *command = Some(RESUME.into()),
                OnOpen::Own => { command.get_or_insert_default(); }
            }
        }
    });
    if choice == OnOpen::Own {
        row(ui, "Command", "Typed into the new tab for you, exactly as you would type it yourself. Shortcuts from your PowerShell profile work too.", |ui| {
            text_field(ui, command.get_or_insert_default(), "for example: claude --model opus");
        });
    }
    *command != before
}

/// A question in front of the window. Returns the index of the chosen button; the
/// last one is also the answer when the user presses Esc.
pub fn ask(ctx: &egui::Context, title: &str, text: &str, buttons: &[&str]) -> Option<usize> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique(title)).show(ctx, |ui| {
        ui.set_width(400.0);
        ui.label(theme::semibold(title, 17.0));
        ui.add_space(6.0);
        ui.label(text);
        ui.add_space(14.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (i, label) in buttons.iter().enumerate().rev() {
                let clicked = if i == 0 { primary_button(ui, label, true) } else { button(ui, label) }.clicked();
                if clicked { answer = Some(i); }
            }
        });
    });
    if answer.is_none() && modal.should_close() { answer = Some(buttons.len() - 1); }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_described_in_plain_words() {
        assert_eq!(describe_command(""), "Only open the terminal");
        assert_eq!(describe_command(" claude "), "Start Claude");
        assert_eq!(describe_command("mycmd"), "Runs: mycmd");
    }
}
