//! Launched's visual identity: warm "ship's-hold" ink surfaces with a single signal accent.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use parking_lot::RwLock;
use stowaway_core::config::Theme;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Translucent window: fills carry alpha and the desktop shows through.
    pub glass: bool,
    pub bg0: Color32, // window
    pub bg1: Color32, // rail / panels
    pub bg2: Color32, // cards
    pub bg3: Color32, // raised / hover
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_text: Color32, // text drawn on top of accent
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

pub const ACCENTS: [(&str, Color32); 7] = [
    ("Signal", Color32::from_rgb(0xF2, 0xA9, 0x3B)),
    ("Ember", Color32::from_rgb(0xF2, 0x6B, 0x4F)),
    ("Lagoon", Color32::from_rgb(0x2F, 0xC4, 0xB2)),
    ("Tide", Color32::from_rgb(0x4F, 0x9D, 0xF2)),
    ("Orchid", Color32::from_rgb(0xB5, 0x7B, 0xF2)),
    ("Moss", Color32::from_rgb(0x8F, 0xCF, 0x5B)),
    ("Rose", Color32::from_rgb(0xF2, 0x6B, 0xA6)),
];

pub fn palette(theme: Theme, accent_ix: usize, clarity: f32) -> Palette {
    let accent = ACCENTS[accent_ix.min(ACCENTS.len() - 1)].1;
    match theme {
        Theme::Dark => Palette {
            dark: true,
            glass: false,
            bg0: Color32::from_rgb(0x14, 0x16, 0x1C),
            bg1: Color32::from_rgb(0x1A, 0x1D, 0x25),
            bg2: Color32::from_rgb(0x1D, 0x20, 0x29),
            bg3: Color32::from_rgb(0x2A, 0x2F, 0x3D),
            line: Color32::from_rgb(0x2D, 0x31, 0x3D),
            text: Color32::from_rgb(0xEC, 0xEE, 0xF4),
            dim: Color32::from_rgb(0x9A, 0xA1, 0xB4),
            faint: Color32::from_rgb(0x6E, 0x74, 0x88),
            accent,
            accent_text: Color32::from_rgb(0x10, 0x12, 0x18),
            ok: Color32::from_rgb(0x5C, 0xD6, 0x8A),
            warn: Color32::from_rgb(0xF2, 0xC2, 0x4B),
            danger: Color32::from_rgb(0xF2, 0x62, 0x62),
        },
        Theme::Light => Palette {
            dark: false,
            glass: false,
            bg0: Color32::from_rgb(0xEC, 0xEE, 0xF3),
            bg1: Color32::from_rgb(0xE3, 0xE6, 0xED),
            bg2: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg3: Color32::from_rgb(0xDF, 0xE2, 0xEA),
            line: Color32::from_rgb(0xD3, 0xD7, 0xE1),
            text: Color32::from_rgb(0x16, 0x18, 0x1F),
            dim: Color32::from_rgb(0x55, 0x5B, 0x6E),
            faint: Color32::from_rgb(0x8A, 0x90, 0xA2),
            accent: darken(accent, 0.12),
            accent_text: Color32::WHITE,
            ok: Color32::from_rgb(0x1E, 0x9E, 0x57),
            warn: Color32::from_rgb(0xB9, 0x82, 0x0A),
            danger: Color32::from_rgb(0xC8, 0x3A, 0x3A),
        },
        Theme::Glass => {
            // `clarity` 0..1: how much of the desktop shows through. The window gets clearer
            // than cards, the dock and the palette, so text always sits on enough tint.
            let k = clarity.clamp(0.0, 1.0);
            let a = |solid: f32, clear: f32| (solid + (clear - solid) * k).round() as u8;
            Palette {
                dark: true,
                glass: true,
                bg0: Color32::from_rgba_unmultiplied(0x0C, 0x0E, 0x14, a(238.0, 140.0)),
                bg1: Color32::from_rgba_unmultiplied(0x10, 0x12, 0x1A, a(240.0, 166.0)),
                bg2: Color32::from_rgba_unmultiplied(0x1C, 0x20, 0x2C, a(242.0, 196.0)),
                bg3: Color32::from_rgba_unmultiplied(0x2C, 0x32, 0x44, a(246.0, 222.0)),
                line: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, a(34.0, 54.0)),
                text: Color32::from_rgb(0xF4, 0xF6, 0xFB),
                dim: Color32::from_rgb(0xC0, 0xC6, 0xD6),
                faint: Color32::from_rgb(0x93, 0x9A, 0xAE),
                accent,
                accent_text: Color32::from_rgb(0x10, 0x12, 0x18),
                ok: Color32::from_rgb(0x5C, 0xD6, 0x8A),
                warn: Color32::from_rgb(0xF2, 0xC2, 0x4B),
                danger: Color32::from_rgb(0xF2, 0x62, 0x62),
            }
        }
    }
}

pub fn darken(c: Color32, f: f32) -> Color32 {
    let m = |v: u8| (v as f32 * (1.0 - f)) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// The same colour with its alpha raised to at least `min`: keeps floating chrome (dock,
/// palette, toasts) legible when the surrounding theme is see-through.
pub fn solid(c: Color32, min: u8) -> Color32 {
    with_alpha(c, c.a().max(min))
}

/// Like `with_alpha`, but scales by the colour's own alpha so a translucent (glass) surface
/// colour fades out instead of snapping to a solid veil.
pub fn veil(c: Color32, a: u8) -> Color32 {
    with_alpha(c, (a as f32 * c.a() as f32 / 255.0).round() as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    // A fully transparent end carries no colour of its own: fade the other end instead of darkening.
    if a.a() == 0 {
        return with_alpha(b, (b.a() as f32 * t).round() as u8);
    }
    if b.a() == 0 {
        return with_alpha(a, (a.a() as f32 * (1.0 - t)).round() as u8);
    }
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(l(ar, br), l(ag, bg), l(ab, bb), l(aa, ba))
}

static CURRENT: RwLock<Option<Palette>> = RwLock::new(None);

pub fn p() -> Palette {
    CURRENT
        .read()
        .unwrap_or_else(|| palette(Theme::Dark, 0, 0.5))
}

pub fn set_palette(pal: Palette) {
    *CURRENT.write() = Some(pal);
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // Use Windows 11's own typefaces when present (nothing is bundled or redistributed).
    let win = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into())
        .join("Fonts");
    let load = |fonts: &mut FontDefinitions, key: &str, file: &str| -> bool {
        match std::fs::read(win.join(file)) {
            Ok(b) => {
                fonts.font_data.insert(
                    key.to_string(),
                    std::sync::Arc::new(FontData::from_owned(b)),
                );
                true
            }
            Err(_) => false,
        }
    };
    let body =
        load(&mut fonts, "seg-var", "SegUIVar.ttf") || load(&mut fonts, "seg", "segoeui.ttf");
    let semi = load(&mut fonts, "seg-semibold", "seguisb.ttf");
    let sym = load(&mut fonts, "seg-symbol", "seguisym.ttf");
    if body {
        let key = if fonts.font_data.contains_key("seg-var") {
            "seg-var"
        } else {
            "seg"
        };
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, key.to_string());
    }
    let display_key = if semi {
        "seg-semibold"
    } else if body {
        if fonts.font_data.contains_key("seg-var") {
            "seg-var"
        } else {
            "seg"
        }
    } else {
        ""
    };
    let mut disp = vec![];
    if !display_key.is_empty() {
        disp.push(display_key.to_string());
    }
    disp.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name("display".into()), disp);
    if sym {
        for fam in [FontFamily::Proportional, FontFamily::Name("display".into())] {
            fonts
                .families
                .entry(fam)
                .or_default()
                .push("seg-symbol".to_string());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, pal: Palette, reduce_motion: bool, scale: f32) {
    set_palette(pal);
    let mut v = if pal.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = pal.bg0;
    // dialogs, menus and dropdowns must stay readable even on the see-through theme
    v.window_fill = solid(pal.bg2, 245);
    v.extreme_bg_color = solid(pal.bg1, 235);
    v.faint_bg_color = pal.bg2;
    v.override_text_color = Some(pal.text);
    v.hyperlink_color = pal.accent;
    v.selection.bg_fill = with_alpha(pal.accent, 90);
    v.selection.stroke = Stroke::new(1.0, pal.accent);
    v.window_stroke = Stroke::new(1.0, pal.line);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(if pal.dark { 150 } else { 50 }),
    };
    v.popup_shadow = v.window_shadow;
    let r = CornerRadius::same(6);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.line);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.dim);
    v.widgets.inactive.bg_fill = pal.bg3;
    v.widgets.inactive.weak_bg_fill = pal.bg2;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.line);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.hovered.bg_fill = mix(pal.bg3, pal.accent, 0.12);
    v.widgets.hovered.weak_bg_fill = pal.bg3;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, with_alpha(pal.accent, 160));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.active.bg_fill = with_alpha(pal.accent, 70);
    v.widgets.active.weak_bg_fill = with_alpha(pal.accent, 60);
    v.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.open.bg_fill = pal.bg3;
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);

    let mut st = (*ctx.style()).clone();
    st.spacing.item_spacing = egui::vec2(10.0, 10.0);
    st.spacing.button_padding = egui::vec2(14.0, 8.0);
    st.spacing.interact_size.y = 30.0;
    st.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        ..egui::style::ScrollStyle::floating()
    };
    st.animation_time = if reduce_motion { 0.0 } else { 0.18 };
    st.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(28.0, FontFamily::Name("display".into())),
        ),
        (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Name("display".into())),
        ),
        (
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(st);
    ctx.set_zoom_factor(scale.clamp(0.75, 2.0));
}

static REDUCE_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_reduce_motion(v: bool) {
    REDUCE_MOTION.store(v, std::sync::atomic::Ordering::Relaxed);
}

pub fn reduced() -> bool {
    REDUCE_MOTION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Animation duration that collapses to zero when the user reduces motion.
pub fn dur(seconds: f32) -> f32 {
    if reduced() {
        0.0
    } else {
        seconds
    }
}

/// Eased 0..1 animation toward `on`.
pub fn anim(ctx: &egui::Context, id: egui::Id, on: bool, seconds: f32) -> f32 {
    let t = ctx.animate_bool_with_time(id, on, dur(seconds));
    t * t * (3.0 - 2.0 * t)
}

pub fn anim_to(ctx: &egui::Context, id: egui::Id, target: f32, seconds: f32) -> f32 {
    ctx.animate_value_with_time(id, target, dur(seconds))
}
