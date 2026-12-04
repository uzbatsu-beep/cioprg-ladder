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
pub fn toolbar(ui:&mut egui::Ui,s:Settings,kind:&str,active:bool)->egui::Response{
    let (r,response)=ui.allocate_exact_size(egui::vec2(24.0,24.0),egui::Sense::click());
    let c=colors(s);let p=ui.painter();let center=r.center();
    let fg=color(if active{c.accent}else{c.text});
    let fill=color(if active{c.selection}else if response.hovered(){c.hover}else{c.panel});
    p.rect_filled(r,3.0,fill);p.rect_stroke(r,3.0,Stroke::new(1.0,color(c.line)),egui::StrokeKind::Inside);
    let q=|x:f32,y:f32|center+egui::vec2(x,y);
    let st=Stroke::new(1.4,fg);
    let line=|a,b|{p.line_segment([a,b],st);};
    match kind{
        "align-left"|"align-center"|"align-right"=>{
            let anchor=match kind{"align-left"=>-7.0,"align-right"=>7.0,_=>0.0};
            line(q(anchor,-8.0),q(anchor,8.0));
            for (y,width) in [(-5.0,11.0),(0.0,7.0),(5.0,13.0)]{
                let (x1,x2)=match kind{"align-left"=>(-7.0,-7.0+width),"align-right"=>(7.0-width,7.0),_=>(-width/2.0,width/2.0)};
                line(q(x1,y),q(x2,y));
            }
        }
        "palette"=>{p.circle_filled(center,4.5,color(c.accent));}
        "sun"=>{p.circle_stroke(center,4.0,st);for i in 0..8{let a=i as f32*std::f32::consts::FRAC_PI_4;line(q(a.cos()*6.0,a.sin()*6.0),q(a.cos()*8.0,a.sin()*8.0));}}
        "moon"=>{p.add(egui::Shape::line(vec![q(2.0,-7.0),q(-4.0,-5.0),q(-7.0,0.0),q(-4.0,5.0),q(1.0,7.0),q(6.0,4.0),q(0.0,3.0),q(-1.0,-2.0),q(2.0,-7.0)],st));}
        "book"=>{for sign in [-1.0,1.0]{p.add(egui::Shape::line(vec![q(0.0,-5.0),q(sign*7.0,-7.0),q(sign*7.0,5.0),q(0.0,7.0),q(0.0,-5.0)],st));}}
        _=>{
            p.rect_stroke(egui::Rect::from_min_max(q(-8.0,-6.0),q(8.0,6.0)),1.0,st,egui::StrokeKind::Inside);
            match kind{"left"=>line(q(-3.0,-6.0),q(-3.0,6.0)),"right"=>line(q(3.0,-6.0),q(3.0,6.0)),"bottom"=>line(q(-8.0,2.0),q(8.0,2.0)),_=>line(q(1.0,-6.0),q(1.0,6.0))}
        }
    }
    response
}
pub fn palette_button(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    let before = *settings;
    let response=toolbar(ui,*settings,"palette",false).on_hover_text("Акцентный цвет");
    egui::Popup::menu(&response).show(|ui| {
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
    });
    *settings != before
}
#[cfg(test)]
mod tests {
    #[test]
    fn colorref_is_not_rgb() {
        assert_eq!(super::color(0x563412),eframe::egui::Color32::from_rgb(0x12,0x34,0x56));
    }
}
