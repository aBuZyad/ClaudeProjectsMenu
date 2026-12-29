//! Colors, fonts and spacing, close to Windows 11's own Settings app.

use claude_projects_menu::logic::config::Theme;
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, RichText, Stroke, TextStyle};

/// Background of the main button; dark enough for white text on it.
pub const ACCENT_FILL: Color32 = Color32::from_rgb(0x43, 0x38, 0xE0);
const SEMIBOLD: &str = "semibold";

pub fn accent(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(0x9C, 0x95, 0xFF) } else { ACCENT_FILL }
}

pub fn apply(ctx: &egui::Context, theme: Theme) {
    // Both are set, so egui can follow a system theme change while running.
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.set_theme(match theme {
        Theme::Dark   => egui::ThemePreference::Dark,
        Theme::Light  => egui::ThemePreference::Light,
        Theme::System => egui::ThemePreference::System,
    });
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, 12.5), (TextStyle::Body, 14.5), (TextStyle::Button, 14.5),
            (TextStyle::Heading, 22.0),
        ].map(|(style, size)| (style, FontId::proportional(size))).into();
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.tooltip_width = 340.0;
        s.interaction.tooltip_delay = 0.1;
    });
}

fn visuals(dark: bool) -> egui::Visuals {
    let gray = Color32::from_gray;
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (window, card, field, border, text) = if dark {
        (gray(0x20), gray(0x2B), gray(0x1C), gray(0x3D), gray(0xF2))
    } else {
        (gray(0xF3), gray(0xFC), gray(0xFF), gray(0xDC), gray(0x1B))
    };
    v.panel_fill = window;
    v.window_fill = card;
    v.window_stroke = Stroke::new(1.0, border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    v.faint_bg_color = card;
    v.extreme_bg_color = field;
    v.weak_text_color = Some(if dark { gray(0xAB) } else { gray(0x5E) });
    v.selection.bg_fill = if dark { Color32::from_rgb(0x34, 0x2E, 0x7A) } else { Color32::from_rgb(0xDA, 0xD7, 0xFC) };
    v.selection.stroke = Stroke::new(1.0, text);

    let hover = if dark { gray(0x3A) } else { gray(0xEC) };
    let w = &mut v.widgets;
    for (state, fill, line) in [
        (&mut w.noninteractive, card, border),
        (&mut w.inactive, if dark { gray(0x35) } else { gray(0xFE) }, if dark { gray(0x48) } else { gray(0xCC) }),
        (&mut w.hovered, hover, gray(0x80)),
        (&mut w.active, if dark { gray(0x30) } else { gray(0xE2) }, gray(0x90)),
        (&mut w.open, hover, gray(0x80)),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, line);
        state.fg_stroke = Stroke::new(1.0, text);
        state.corner_radius = CornerRadius::same(5);
        state.expansion = 0.0;
    }
    w.inactive.bg_fill = if dark { gray(0x55) } else { gray(0xC4) }; // slider rail
    v
}

pub fn semibold(text: &str, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name(SEMIBOLD.into())))
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    claude_projects_menu::logic::icon::parse_hex(s).map(|[r, g, b]| Color32::from_rgb(r, g, b))
}

/// Color picker button for a `#RRGGBB` string. Returns `true` if it changed.
pub fn hex_picker(ui: &mut egui::Ui, hex: &mut String) -> bool {
    let mut rgb = parse_hex(hex).map_or([128; 3], |c| [c.r(), c.g(), c.b()]);
    let changed = ui.color_edit_button_srgb(&mut rgb).on_hover_text("Click to choose a color").changed();
    if changed { *hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]); }
    changed
}

/// Uses Windows' own fonts first, which also cover Arabic project names. A missing
/// font file is skipped; egui's built-in fonts remain as a fallback.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

fn font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let dir = std::path::PathBuf::from(windir).join("Fonts");
    let mut load = |file: &str| {
        let bytes = std::fs::read(dir.join(file)).ok()?;
        fonts.font_data.insert(file.into(), egui::FontData::from_owned(bytes).into());
        Some(file.to_string())
    };
    let (regular, semibold, symbols) = (load("segoeui.ttf"), load("seguisb.ttf"), load("seguisym.ttf"));

    let mut text = fonts.families[&FontFamily::Proportional].clone();
    text.splice(0..0, regular.clone());
    text.extend(symbols.clone());
    let mut bold = text.clone();
    bold.splice(0..0, semibold);
    fonts.families.insert(FontFamily::Proportional, text);
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), bold);
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.extend(regular.into_iter().chain(symbols));
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_we_show_has_a_glyph() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        for font in [FontId::proportional(14.0), FontId::monospace(12.0), FontId::new(14.0, FontFamily::Name(SEMIBOLD.into()))] {
            for c in "Az09?·…“”✖مشروع".chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyph(&font, c)), "no glyph for {c:?} in {font:?}");
            }
        }
    }
}
