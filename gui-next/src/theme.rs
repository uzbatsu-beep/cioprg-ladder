//! Reuse the verified legacy settings and colour tokens. Convert COLORREF to RGB.
use cioprg_ladder::theme::{Colors, Mode, Palette, Settings};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::path::PathBuf;

pub fn color(c: u32) -> Color32 {
    Color32::from_rgb((c & 255) as u8, ((c >> 8) & 255) as u8, ((c >> 16) & 255) as u8)
}
pub fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").filter(|p| !p.is_empty())
        .map(|p| PathBuf::from(p).join("cioprg-ladder").join("appearance.conf"))
}
pub fn load() -> (Settings, Option<String>) {
    let mut settings = Settings { mode: Mode::Dark, palette: Palette::Blue };
    let mut error = None;
    if let Some(path) = path() {
        match std::fs::metadata(&path) {
            Ok(_) => match Settings::load(&path) {
                Ok(s) => settings = s,
                Err(e) => error = Some(format!("Настройки оформления: {e}")),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
            Err(e) => error = Some(format!("Настройки оформления: {e}")),
        }
    }
    // Legacy System maps to Dark in NEXT; do not rewrite disk until user changes settings.
    if settings.mode == Mode::System {
        settings.mode = Mode::Dark;
    }
    (settings, error)
}
pub fn save(s: Settings) -> std::io::Result<()> {
    let p = path().ok_or_else(||std::io::Error::new(std::io::ErrorKind::NotFound,"LOCALAPPDATA отсутствует"))?;
    s.save(&p)
}
pub fn colors(s: Settings) -> Colors { Colors::new(s.mode == Mode::Dark, s.palette) }
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(windir) = std::env::var_os("WINDIR") {
        let dir = PathBuf::from(windir).join("Fonts");
        for (family, name, file) in [
            (FontFamily::Proportional, "Segoe UI", "segoeui.ttf"),
            (FontFamily::Monospace, "Consolas", "consola.ttf"),
        ] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                fonts.font_data.insert(name.into(), FontData::from_owned(bytes).into());
                fonts.families.entry(family).or_default().insert(0,name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}
pub fn apply(ctx: &egui::Context, settings: Settings) {
    let c = colors(settings);
    let theme = if c.dark {egui::Theme::Dark} else {egui::Theme::Light};
    ctx.set_theme(theme);
    let mut visuals = if c.dark {egui::Visuals::dark()} else {egui::Visuals::light()};
    visuals.override_text_color = Some(color(c.text));
    visuals.panel_fill = color(c.panel);
    visuals.window_fill = color(c.panel);
    visuals.extreme_bg_color = color(c.canvas);
    visuals.faint_bg_color = color(c.header);
    visuals.selection.bg_fill = color(c.selection);
    visuals.selection.stroke = Stroke::new(1.0, color(c.accent));
    visuals.hyperlink_color = color(c.accent);
    for (state, fill) in [
        (&mut visuals.widgets.inactive, c.panel),
        (&mut visuals.widgets.hovered, c.hover),
        (&mut visuals.widgets.active, c.pressed),
        (&mut visuals.widgets.noninteractive, c.panel),
    ] {
        state.bg_fill = color(fill);
        state.weak_bg_fill = color(fill);
        state.bg_stroke = Stroke::new(1.0,color(c.line));
        state.fg_stroke = Stroke::new(1.0,color(c.text));
        state.corner_radius = egui::CornerRadius::same(4);
    }
    ctx.set_visuals_of(theme, visuals);
    ctx.style_mut_of(theme, |style| {
        style.spacing.item_spacing = egui::vec2(5.0, 3.0);
        style.spacing.button_padding = egui::vec2(6.0, 3.0);
        style.spacing.interact_size.y = 21.0;
        for (kind, size, family) in [
            (TextStyle::Body, 13.0, FontFamily::Proportional),
            (TextStyle::Button, 13.0, FontFamily::Proportional),
            (TextStyle::Small, 11.0, FontFamily::Proportional),
            (TextStyle::Heading, 15.0, FontFamily::Proportional),
            (TextStyle::Monospace, 12.0, FontFamily::Monospace),
        ] { style.text_styles.insert(kind, FontId::new(size,family)); }
    });
}
pub fn palette_button(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    let before = *settings;
    let accent = color(colors(*settings).accent);
    ui.menu_button(egui::RichText::new("●").color(accent).size(17.0), |ui| {
        ui.horizontal(|ui| {
            for palette in Palette::ALL {
                let c = color(Colors::new(settings.mode == Mode::Dark, palette).accent);
                let label = if settings.palette == palette {"✓"} else {" "};
                let b = egui::Button::new(egui::RichText::new(label).color(Color32::BLACK))
                    .fill(c).min_size(egui::vec2(24.0,24.0));
                if ui.add(b).on_hover_text(palette.name()).clicked() {
                    settings.palette = palette;
                    ui.close();
                }
            }
        });
    }).response.on_hover_text("Акцентный цвет");
    *settings != before
}
#[cfg(test)]
mod tests {
    #[test]
    fn colorref_is_not_rgb() {
        assert_eq!(super::color(0x563412),eframe::egui::Color32::from_rgb(0x12,0x34,0x56));
    }
}
