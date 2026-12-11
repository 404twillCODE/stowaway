//! Home: a time-aware greeting, the latest game as a borderless hero, a stats row,
//! three flat "continue playing" cards and every other game underneath.

use super::common::*;
use crate::app::{Action, App, Page};
use crate::chrome::TOP_PAD;
use crate::icons::Icon;
use crate::theme::{self, p, with_alpha};
use crate::widgets as w;
use chrono::Timelike;
use eframe::egui::{
    self, epaint::TextShape, pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense,
    Ui,
};
use std::sync::Arc;
use stowaway_core::model::*;
use stowaway_core::process::RunState;
use stowaway_core::util::{human_bytes, human_duration};

const SIDE: f32 = 64.0;

fn featured(app: &App) -> Option<i64> {
    let games = &app.games;
    if let Some((id, _)) = app
        .running
        .iter()
        .find(|(_, s)| matches!(s, RunState::Running | RunState::Launching))
    {
        return Some(*id);
    }
    games
        .iter()
        .filter(|g| g.is_available() && !g.hidden && g.last_played.is_some())
        .max_by_key(|g| g.last_played)
        .or_else(|| {
            games
                .iter()
                .find(|g| g.is_available() && !g.hidden && g.favorite)
        })
        .or_else(|| games.iter().find(|g| g.is_available() && !g.hidden))
        .map(|g| g.id)
}

/// (kicker, headline, sub-line) for the hour of the day.
fn greeting_for(hour: u32, name: &str) -> (&'static str, String, &'static str) {
    match hour {
        0..=4 => (
            "Late night",
            format!("Still up, {name}?"),
            "The house is quiet. Pick up where you left off.",
        ),
        5..=7 => (
            "First light",
            format!("Early start, {name}."),
            "The world is asleep. Your save file is not.",
        ),
        8..=11 => (
            "Morning",
            format!("Good morning, {name}."),
            "Coffee first, then back into it.",
        ),
        12..=16 => (
            "Afternoon",
            format!("Afternoon, {name}."),
            "A good window for a long session.",
        ),
        17..=20 => (
            "Evening",
            format!("Evening, {name}."),
            "Golden hour. Time to disappear into a world.",
        ),
        _ => (
            "Night shift",
            format!("Night shift, {name}."),
            "The day is done. The game is not.",
        ),
    }
}

fn user_name(app: &App) -> String {
    let set = app.settings.read().display_name.trim().to_string();
    if !set.is_empty() {
        return set;
    }
    std::env::var("USERNAME")
        .ok()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .map(|n| {
            let mut c = n.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => n,
            }
        })
        .unwrap_or_else(|| "there".to_string())
}

/// Wide letter-spacing for small uppercase labels.
fn spaced(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .map(|c| {
            if c == ' ' {
                "  ".to_string()
            } else {
                format!("{c}\u{200A}\u{200A}")
            }
        })
        .collect()
}

fn block(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover())
        .0
}

fn ambient(app: &App, ctx: &egui::Context) -> bool {
    !theme::reduced() && ctx.input(|i| i.focused) && app.running.is_empty()
}

/// One letter of the headline: drops in from above, overshoots, settles.
fn drop_in(u: f32) -> (f32, f32, f32) {
    if u <= 0.0 {
        return (-0.9, -14.0, 0.0);
    }
    if u < 0.6 {
        let k = u / 0.6;
        let e = 1.0 - (1.0 - k) * (1.0 - k);
        (-0.9 * (1.0 - e) + 0.09 * e, -14.0 * (1.0 - e) + 3.0 * e, e)
    } else {
        let k = ((u - 0.6) / 0.4).min(1.0);
        let e = k * k * (3.0 - 2.0 * k);
        (0.09 * (1.0 - e), 3.0 * (1.0 - e), 1.0)
    }
}

fn headline(ui: &Ui, rect: Rect, text: &str, age: f32, col: Color32) {
    let painter = ui.painter();
    let measure = |size: f32| -> (Vec<Arc<egui::Galley>>, f32) {
        let gs: Vec<_> = text
            .chars()
            .map(|c| painter.layout_no_wrap(c.to_string(), theme::heading(size), col))
            .collect();
        let tw = gs.iter().map(|g| g.size().x).sum::<f32>();
        (gs, tw)
    };
    let (mut gs, mut tw) = measure(68.0);
    for size in [56.0, 46.0, 38.0] {
        if tw <= rect.width() {
            break;
        }
        (gs, tw) = measure(size);
    }
    let mut x = rect.center().x - tw / 2.0;
    let h = gs.first().map_or(0.0, |g| g.size().y);
    let y = rect.center().y - h / 2.0;
    for (i, g) in gs.into_iter().enumerate() {
        let wd = g.size().x;
        let delay = 0.1 + 0.045 * (i as f32 + 1.0);
        let u = if theme::reduced() {
            1.0
        } else {
            ((age - delay) / 0.7).clamp(0.0, 1.0)
        };
        if u > 0.0 {
            let (dy, rot, a) = drop_in(u);
            let mut shape =
                TextShape::new(pos2(x, y + dy * h), g, col).with_angle(rot.to_radians());
            shape.opacity_factor = a;
            painter.add(shape);
        }
        x += wd;
    }
}

/// The big outlined time-of-day word behind the greeting.
fn ghost_word(ui: &Ui, pos: Pos2, text: &str, age: f32, wob: f32) {
    let pal = p();
    let painter = ui.painter();
    let intro = if theme::reduced() {
        1.0
    } else {
        (age / 0.8).clamp(0.0, 1.0)
    };
    let e = 1.0 - (1.0 - intro) * (1.0 - intro);
    let angle = ((-5.0 * (1.0 - e)) + (-1.0 + 2.0 * wob)).to_radians();
    let font = theme::heading(150.0);
    let up = text.to_uppercase();
    let pos = pos + vec2(0.0, -7.0 * wob + (1.0 - e) * 18.0);
    let line = theme::mix(pal.bg0, pal.text, if pal.dark { 0.18 } else { 0.2 });
    let g = painter.layout_no_wrap(up.clone(), font.clone(), line);
    for (dx, dy) in [
        (1.6, 0.0),
        (-1.6, 0.0),
        (0.0, 1.6),
        (0.0, -1.6),
        (1.1, 1.1),
        (-1.1, -1.1),
        (1.1, -1.1),
        (-1.1, 1.1),
    ] {
        let mut s = TextShape::new(pos + vec2(dx, dy), g.clone(), line).with_angle(angle);
        s.opacity_factor = e;
        painter.add(s);
    }
    // hollow the inside with the page colour (the Glass theme keeps a faint fill instead)
    let fill = if pal.glass {
        theme::wash(0.039)
    } else {
        pal.bg0
    };
    let gi = painter.layout_no_wrap(up, font, fill);
    let mut s = TextShape::new(pos, gi, fill).with_angle(angle);
    s.opacity_factor = e;
    painter.add(s);
}

/// A title set as a logo: a vertical colour gradient built from clipped bands.
fn title_logo(ui: &Ui, center: Pos2, title: &str, size: f32, hue: f32, appear: f32) {
    let painter = ui.painter();
    let g = painter.layout_no_wrap(title.to_uppercase(), theme::heading(size), Color32::WHITE);
    let rect = Rect::from_center_size(center, g.size());
    let (light, deep) = (
        w::hsl(hue - 10.0, 0.92, 0.74),
        w::hsl(hue + 30.0, 0.8, 0.48),
    );
    // soft glow behind
    let glow_c = w::hsl(hue, 0.85, 0.55);
    for i in 0..9 {
        let k = i as f32 / 8.0;
        let r = Rect::from_center_size(
            center,
            vec2(rect.width() * (0.62 + 0.46 * k), 120.0 + 70.0 * k),
        );
        painter.rect_filled(
            r,
            CornerRadius::same(((r.height() / 2.0) as u8).min(250)),
            with_alpha(glow_c, (7.0 * appear) as u8),
        );
    }
    let bands = 8;
    for b in 0..bands {
        let t = b as f32 / (bands - 1) as f32;
        let top = rect.top() + rect.height() * b as f32 / bands as f32;
        let bot = if b == bands - 1 {
            rect.bottom() + 40.0
        } else {
            rect.top() + rect.height() * (b + 1) as f32 / bands as f32
        };
        let col = theme::mix(light, deep, t);
        let clip = Rect::from_min_max(
            pos2(rect.left() - 20.0, top),
            pos2(rect.right() + 20.0, bot),
        );
        painter
            .with_clip_rect(clip)
            .galley_with_override_text_color(
                rect.min,
                g.clone(),
                with_alpha(col, (255.0 * appear) as u8),
            );
    }
}

fn pick_title_size(title_len: usize, avail: f32) -> f32 {
    let est = |s: f32| 0.64 * s * title_len as f32;
    for s in [112.0, 96.0, 80.0, 64.0, 48.0] {
        if est(s) <= avail {
            return s;
        }
    }
    40.0
}

pub fn ui(app: &mut App, ui: &mut Ui) {
    let pal = p();
    let ctx = ui.ctx().clone();
    let games: Arc<Vec<Game>> = app.games.clone();
    let visible: Vec<&Game> = games
        .iter()
        .filter(|g| {
            !g.hidden
                && g.installs
                    .iter()
                    .any(|i| i.status == InstallStatus::Confirmed)
        })
        .collect();
    let name = user_name(app);
    let now_t = ctx.input(|i| i.time);
    let age = (now_t - app.page_t0).max(0.0) as f32;
    let amb = ambient(app, &ctx);

    egui::ScrollArea::vertical().id_salt(("scroll", app.page_t0.to_bits())).drag_to_scroll(false)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let origin = ui.next_widget_position();
            let full_w = ui.available_width();
            let cx = origin.x + full_w / 2.0;
            let (kick, head, sub) = greeting_for(chrono::Local::now().hour(), &name);

            if visible.is_empty() {
                ui.add_space(TOP_PAD + 10.0);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(SIDE as i8, 0))
                    .show(ui, |ui| empty_state(app, ui));
                return;
            }

            // the big outlined word, behind everything
            let wob = if theme::reduced() {
                0.5
            } else {
                0.5 - 0.5 * ((now_t / 10.0) * std::f64::consts::TAU).cos() as f32
            };
            ghost_word(ui, origin + vec2(30.0, 84.0), kick, age, wob);

            ui.add_space(TOP_PAD + 14.0);
            // kicker
            let r = block(ui, 20.0);
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                spaced(kick),
                FontId::new(13.0, egui::FontFamily::Name("display".into())),
                pal.accent,
            );
            ui.add_space(10.0);
            // headline
            let r = block(ui, 78.0);
            let inner = Rect::from_center_size(r.center(), vec2(full_w - SIDE * 2.0, r.height()));
            headline(ui, inner, &head, age, pal.text);
            // sub-line
            let r = block(ui, 30.0);
            let a = (((age - 0.7) / 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            ui.painter().text(
                r.center() + vec2(0.0, (1.0 - a as f32 / 255.0) * 10.0),
                Align2::CENTER_CENTER,
                sub,
                FontId::proportional(18.0),
                with_alpha(pal.dim, if theme::reduced() { 255 } else { a }),
            );

            // ---- hero: the most recent game, set as its title logo
            let fid = featured(app);
            let hero = fid
                .and_then(|id| games.iter().find(|g| g.id == id))
                .or_else(|| visible.first().copied());
            let Some(g) = hero else { return };
            ui.add_space(14.0);
            let r = block(ui, 196.0);
            let appear = if theme::reduced() {
                1.0
            } else {
                ((age - 0.5) / 0.6).clamp(0.0, 1.0)
            };
            let hue = (w::hash_str(g.display_title()) % 360) as f32;
            match app.logo(&ctx, g) {
                Some(l) => {
                    let max = vec2((full_w - SIDE * 2.0).min(560.0), 170.0);
                    let s = (max.x / l.size.x).min(max.y / l.size.y).min(2.0);
                    let lr = Rect::from_center_size(r.center(), l.size * s);
                    ui.painter().image(
                        l.id,
                        lr,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::from_white_alpha((255.0 * l.fade * appear) as u8),
                    );
                }
                None => {
                    let size =
                        pick_title_size(g.display_title().chars().count(), full_w - SIDE * 2.0);
                    title_logo(ui, r.center(), g.display_title(), size, hue, appear);
                }
            }
            let hover_logo = ui.interact(r, egui::Id::new("hero_logo"), Sense::click());
            if hover_logo.clicked() {
                app.actions.push(Action::Goto(Page::Details(g.id)));
            }
            hover_logo.on_hover_cursor(egui::CursorIcon::PointingHand);

            // meta line
            let mut meta = vec![g.primary_platform().label().to_string()];
            if let Some(lp) = g.last_played {
                meta.push(format!("played {}", rel_time(lp)));
            }
            if g.total_playtime() > 0 {
                meta.push(format!("{} total", human_duration(g.total_playtime())));
            }
            let r = block(ui, 30.0);
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                meta.join("  ·  "),
                FontId::proportional(15.0),
                pal.dim,
            );
            ui.add_space(8.0);
            // buttons
            let r = block(ui, 54.0);
            hero_buttons(app, ui, r, g, now_t as f32, amb);

            // ---- stats
            ui.add_space(46.0);
            stats_row(ui, &visible, full_w, age);

            // ---- continue playing: three flat cards, never the hero itself
            let mut recent: Vec<&Game> = visible
                .iter()
                .copied()
                .filter(|x| x.id != g.id && x.last_played.is_some() && x.is_available())
                .collect();
            recent.sort_by_key(|x| std::cmp::Reverse(x.last_played));
            let cont: Vec<&Game> = recent.iter().take(3).copied().collect();
            if !cont.is_empty() {
                ui.add_space(52.0);
                section_label(ui, "Continue playing");
                ui.add_space(20.0);
                continue_row(app, ui, &cont, full_w, cx);
            }

            // ---- everything else, most recently played first
            let shown: Vec<i64> = std::iter::once(g.id)
                .chain(cont.iter().map(|x| x.id))
                .collect();
            let mut rest: Vec<&Game> = visible
                .iter()
                .copied()
                .filter(|x| !shown.contains(&x.id))
                .collect();
            rest.sort_by_key(|x| std::cmp::Reverse((x.last_played.unwrap_or(0), x.added_at)));
            if !rest.is_empty() {
                ui.add_space(50.0);
                section_label(ui, "Recently played");
                ui.add_space(22.0);
                let (cols, gap) = (6usize, 20.0);
                let avail = full_w - SIDE * 2.0;
                let cw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(110.0);
                for row in rest.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                        ui.add_space(SIDE - ui.spacing().item_spacing.x + 0.0);
                        for gm in row {
                            game_card(app, ui, gm, cw);
                        }
                    });
                    ui.add_space(26.0);
                }
            }
            ui.add_space(crate::chrome::DOCK_H);
        });
    if amb {
        ctx.request_repaint_after(std::time::Duration::from_millis(40));
    } else if age < 2.2 {
        ctx.request_repaint();
    }
}

fn section_label(ui: &mut Ui, text: &str) {
    let pal = p();
    let r = block(ui, 16.0);
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        spaced(text),
        FontId::new(12.0, egui::FontFamily::Name("display".into())),
        pal.dim,
    );
}

fn stats_row(ui: &mut Ui, visible: &[&Game], full_w: f32, age: f32) {
    let pal = p();
    let total_play: i64 = visible.iter().map(|g| g.total_playtime()).sum();
    let storage: u64 = visible.iter().map(|g| g.size_bytes()).sum();
    let mut plats: Vec<Platform> = visible.iter().flat_map(|g| g.platforms()).collect();
    plats.sort();
    plats.dedup();
    let items = [
        (visible.len().to_string(), "Games installed"),
        (
            if total_play > 0 {
                human_duration(total_play)
            } else {
                "—".into()
            },
            "Total playtime",
        ),
        (plats.len().to_string(), "Platforms"),
        (
            if storage > 0 {
                human_bytes(storage)
            } else {
                "—".into()
            },
            "Storage used",
        ),
    ];
    let r = block(ui, 74.0);
    let width = (full_w - SIDE * 2.0).min(900.0);
    let col_w = width / items.len() as f32;
    let left = r.center().x - width / 2.0;
    for (i, (v, l)) in items.into_iter().enumerate() {
        let delay = 1.05 + 0.07 * i as f32;
        let a = if theme::reduced() {
            1.0
        } else {
            ((age - delay) / 0.5).clamp(0.0, 1.0)
        };
        let c = pos2(
            left + col_w * (i as f32 + 0.5),
            r.center().y + (1.0 - a) * 24.0,
        );
        ui.painter().text(
            c - vec2(0.0, 12.0),
            Align2::CENTER_CENTER,
            v,
            theme::heading(38.0),
            with_alpha(pal.text, (255.0 * a) as u8),
        );
        ui.painter().text(
            c + vec2(0.0, 26.0),
            Align2::CENTER_CENTER,
            l,
            FontId::proportional(13.0),
            with_alpha(pal.dim, (255.0 * a) as u8),
        );
        if i > 0 {
            let x = left + col_w * i as f32;
            ui.painter().vline(
                x,
                (r.top() + 6.0)..=(r.bottom() - 6.0),
                egui::Stroke::new(1.0, with_alpha(pal.line, (255.0 * a) as u8)),
            );
        }
    }
    if age < 2.0 {
        ui.ctx().request_repaint();
    }
}

fn hero_buttons(app: &mut App, ui: &mut Ui, r: Rect, g: &Game, t: f32, amb: bool) {
    let pal = p();
    let ctx = ui.ctx().clone();
    let rs = app.run_state(g.id);
    let (pw, dw, gap, h) = (150.0, 122.0, 12.0, 54.0);
    let left = r.center().x - (pw + gap + dw) / 2.0;
    let play_r = Rect::from_min_size(pos2(left, r.top()), vec2(pw, h));
    let det_r = Rect::from_min_size(pos2(left + pw + gap, r.top()), vec2(dw, h));
    if rs == RunState::NotRunning && g.is_available() {
        let id = egui::Id::new("hero_play");
        let resp = ui.interact(play_r, id, Sense::click());
        let hv = theme::anim(&ctx, id.with("h"), resp.hovered(), 0.14);
        let pr = play_r.expand(4.0 * hv);
        let rad = pr.height() / 2.0;
        let painter = ui.painter();
        // pulsing ring
        if amb {
            let k = (t % 1.9) / 1.9;
            let ring = pr.expand2(vec2(0.14 * pr.width() * k, 0.25 * pr.height() * k));
            painter.rect_stroke(
                ring,
                CornerRadius::same(((ring.height() / 2.0) as u8).min(250)),
                egui::Stroke::new(2.0, with_alpha(pal.accent, (200.0 * (1.0 - k)) as u8)),
                egui::StrokeKind::Outside,
            );
        }
        painter.circle_filled(pr.left_center() + vec2(rad, 0.0), rad, pal.accent);
        painter.circle_filled(pr.right_center() - vec2(rad, 0.0), rad, pal.accent2);
        w::gradient(
            painter,
            Rect::from_min_max(pr.min + vec2(rad, 0.0), pr.max - vec2(rad, 0.0)),
            pal.accent,
            pal.accent2,
            pal.accent2,
            pal.accent,
        );
        crate::icons::paint(
            painter,
            Rect::from_center_size(pr.center() - vec2(28.0, 0.0), vec2(17.0, 17.0)),
            Icon::Play,
            pal.accent_text,
        );
        painter.text(
            pr.center() + vec2(8.0, 0.0),
            Align2::CENTER_CENTER,
            "Play",
            theme::heading(16.0),
            pal.accent_text,
        );
        if resp.clicked() {
            app.actions.push(Action::Play(g.id));
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    } else {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(play_r.expand2(vec2(40.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        play_controls(app, &mut child, g, true);
    }
    let id = egui::Id::new("hero_details");
    let resp = ui.interact(det_r, id, Sense::click());
    let hv = theme::anim(&ctx, id.with("h"), resp.hovered(), 0.14);
    let dr = det_r.expand(3.0 * hv);
    ui.painter().rect_filled(
        dr,
        CornerRadius::same(27),
        theme::wash(if pal.dark { 0.09 } else { 0.075 }),
    );
    ui.painter().text(
        dr.center(),
        Align2::CENTER_CENTER,
        "Details",
        theme::heading(15.0),
        pal.text,
    );
    if resp.clicked() {
        app.actions.push(Action::Goto(Page::Details(g.id)));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn continue_row(app: &mut App, ui: &mut Ui, cont: &[&Game], full_w: f32, cx: f32) {
    let pal = p();
    let ctx = ui.ctx().clone();
    let gap = 24.0;
    let cw = ((full_w - SIDE * 2.0 - gap * 2.0) / 3.0).clamp(180.0, 352.0);
    let ch = cw * 9.0 / 16.0;
    let total = cw * cont.len() as f32 + gap * (cont.len() as f32 - 1.0);
    let r = block(ui, ch + 62.0);
    let left = cx - total / 2.0;
    for (i, g) in cont.iter().enumerate() {
        let x = left + (cw + gap) * i as f32;
        let card = Rect::from_min_size(pos2(x, r.top() + 14.0), vec2(cw, ch + 48.0));
        if !ui.is_rect_visible(card) {
            continue;
        }
        let id = egui::Id::new(("cont", g.id));
        let resp = ui.interact(card, id, Sense::click());
        let hv = theme::anim(&ctx, id.with("h"), ui.rect_contains_pointer(card), 0.16);
        let lift = 12.0 * hv;
        let art_r = Rect::from_min_size(card.min, vec2(cw, ch)).translate(vec2(0.0, -lift));
        let rr = CornerRadius::same(18);
        if hv > 0.01 {
            ui.painter().add(
                egui::epaint::Shadow {
                    offset: [0, 16],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_black_alpha((110.0 * hv) as u8),
                }
                .as_shape(art_r, rr),
            );
        }
        match app.background(&ctx, g).or_else(|| app.cover(&ctx, g)) {
            Some(a) => w::image_cover(
                &ui.painter().with_clip_rect(art_r),
                art_r,
                &a,
                1.0,
                18,
                0.22,
            ),
            None => w::placeholder_cover(ui.painter(), art_r, g.display_title(), 18),
        }
        w::paint_text_fit(
            ui.painter(),
            Rect::from_min_size(pos2(x, card.top() + ch + 10.0 - lift), vec2(cw, 22.0)),
            g.display_title(),
            theme::heading(16.0),
            pal.text,
            Align2::LEFT_CENTER,
        );
        let sub = format!(
            "{}  ·  {}",
            g.primary_platform().label(),
            g.last_played.map(rel_time).unwrap_or_default()
        );
        w::paint_text_fit(
            ui.painter(),
            Rect::from_min_size(pos2(x, card.top() + ch + 32.0 - lift), vec2(cw, 18.0)),
            &sub,
            FontId::proportional(13.0),
            pal.dim,
            Align2::LEFT_CENTER,
        );
        // Play pill pops in top-right on hover
        let mut play_clicked = false;
        if hv > 0.02 && app.run_state(g.id) == RunState::NotRunning {
            let pc = pos2(art_r.right() - 14.0 - 38.0, art_r.top() + 14.0 + 17.0);
            let pr = Rect::from_center_size(pc, vec2(76.0 * hv, 34.0 * hv));
            let presp = ui.interact(pr, id.with("play"), Sense::click());
            ui.painter()
                .rect_filled(pr, CornerRadius::same(17), pal.accent);
            if hv > 0.7 {
                crate::icons::paint(
                    ui.painter(),
                    Rect::from_center_size(pr.center() - vec2(15.0, 0.0), vec2(12.0, 12.0)),
                    Icon::Play,
                    pal.accent_text,
                );
                ui.painter().text(
                    pr.center() + vec2(8.0, 0.0),
                    Align2::CENTER_CENTER,
                    "Play",
                    theme::heading(13.0),
                    pal.accent_text,
                );
            }
            play_clicked = presp.clicked();
        }
        if play_clicked {
            app.actions.push(Action::Play(g.id));
        } else if resp.clicked() {
            app.actions.push(Action::Goto(Page::Details(g.id)));
        }
        game_context_menu(app, &resp, g);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

fn empty_state(app: &mut App, ui: &mut Ui) {
    let scanning = app
        .backend
        .quick_running
        .load(std::sync::atomic::Ordering::Relaxed);
    let pal = p();
    w::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            crate::app::paint_logo(ui.painter(), r, pal.accent);
            ui.add_space(10.0);
            if scanning {
                ui.label(egui::RichText::new("Looking for your games…").font(theme::heading(24.0)));
                ui.label(w::dim(if app.scan_step.is_empty() {
                    "Checking launchers and drives".to_string()
                } else {
                    format!("Checking {}", app.scan_step)
                }));
                ui.add_space(14.0);
                ui.set_max_width(360.0);
                w::progress_bar(ui, 0.0, 6.0, true);
            } else {
                ui.label(egui::RichText::new("Your library is empty").font(theme::heading(24.0)));
                ui.label(w::dim(
                    "Run a scan to find the games installed across your launchers and drives, or add one yourself.",
                ));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() / 2.0 - 250.0).max(0.0));
                    if w::accent_button(ui, "Quick scan", Some(Icon::Discovery), true).clicked() {
                        app.actions.push(Action::QuickScan);
                    }
                    if w::ghost_button(ui, "Open Discovery", Some(Icon::Drive)).clicked() {
                        app.actions.push(Action::Goto(Page::Discovery));
                    }
                    if w::ghost_button(ui, "Add a game", Some(Icon::Plus)).clicked() {
                        app.dialog = crate::app::Dialog::AddGame {
                            title: String::new(),
                            exe: String::new(),
                            args: String::new(),
                        };
                    }
                });
            }
        });
        ui.add_space(30.0);
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
}
