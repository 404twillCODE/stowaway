//! Home: greeting, featured hero, continue playing, favourites, discoveries and quick stats.

use super::common::*;
use crate::app::{greeting, Action, App, Page};
use crate::icons::Icon;
use crate::theme::{self, p, with_alpha};
use crate::widgets as w;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui,
};
use std::sync::Arc;
use stowaway_core::model::*;
use stowaway_core::process::RunState;
use stowaway_core::util::{human_bytes, human_duration};

fn featured(app: &App) -> Option<i64> {
    if let Some(id) = app.ui.home_pick.filter(|id| app.game(*id).is_some()) {
        return Some(id);
    }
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
        .or_else(|| {
            // a stable "game of the day" among those with art
            let day = chrono::Local::now()
                .format("%j")
                .to_string()
                .parse::<usize>()
                .unwrap_or(0);
            let c: Vec<&Game> = games
                .iter()
                .filter(|g| g.is_available() && !g.hidden && g.background().is_some())
                .collect();
            if c.is_empty() {
                games.iter().find(|g| g.is_available() && !g.hidden)
            } else {
                Some(c[day % c.len()])
            }
        })
        .map(|g| g.id)
}

pub fn ui(app: &mut App, ui: &mut Ui) {
    let pal = p();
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

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 28,
                    right: 28,
                    top: 8,
                    bottom: 112,
                })
                .show(ui, |ui| {
                    let (hello, tagline) = greeting();
                    ui.label(
                        egui::RichText::new(hello)
                            .font(theme::heading(34.0))
                            .color(pal.text),
                    );
                    ui.label(egui::RichText::new(tagline).size(14.5).color(pal.dim));
                    ui.add_space(14.0);

                    if visible.is_empty() {
                        empty_state(app, ui);
                        return;
                    }

                    // ---- hero
                    let fid = featured(app);
                    hero(
                        app,
                        ui,
                        fid.and_then(|id| games.iter().find(|g| g.id == id)),
                    );
                    app.ui.home_pick = None; // hover picks last one frame only

                    // ---- stat tiles
                    ui.add_space(18.0);
                    stat_tiles(app, ui, &visible);

                    // ---- platform chips
                    ui.add_space(16.0);
                    platform_chips(app, ui, &visible);

                    // ---- continue playing (wide cards)
                    let mut recent: Vec<&Game> = visible
                        .iter()
                        .copied()
                        .filter(|g| g.last_played.is_some() && g.is_available())
                        .collect();
                    recent.sort_by_key(|g| std::cmp::Reverse(g.last_played));
                    if !recent.is_empty() {
                        ui.add_space(10.0);
                        w::section_title(ui, "Continue playing");
                        let n = ((ui.available_width() / 330.0) as usize).clamp(1, 4);
                        let cw = ((ui.available_width() - 16.0 * (n as f32 - 1.0)) / n as f32)
                            .min(420.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            for g in recent.iter().take(n) {
                                wide_card(app, ui, g, cw);
                            }
                        });
                    }
                    let more: Vec<&Game> = recent
                        .iter()
                        .skip(((ui.available_width() / 330.0) as usize).clamp(1, 4))
                        .take(14)
                        .copied()
                        .collect();
                    card_strip(
                        app,
                        ui,
                        "recent_strip",
                        "Recently played",
                        &more,
                        150.0,
                        Some(("See all", Action::Goto(Page::Library))),
                    );
                    let mut favs: Vec<&Game> =
                        visible.iter().copied().filter(|g| g.favorite).collect();
                    favs.sort_by_key(|g| g.display_title().to_lowercase());
                    favs.truncate(18);
                    card_strip(app, ui, "fav_strip", "Favorites", &favs, 150.0, None);
                    let mut newest: Vec<&Game> = visible
                        .iter()
                        .copied()
                        .filter(|g| now_ts() - g.added_at < 30 * 86400)
                        .collect();
                    newest.sort_by_key(|g| std::cmp::Reverse(g.added_at));
                    newest.truncate(18);
                    card_strip(
                        app,
                        ui,
                        "new_strip",
                        "Recently discovered",
                        &newest,
                        150.0,
                        None,
                    );
                });
        });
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
                ui.label(w::dim(if app.scan_step.is_empty() { "Checking launchers and drives".to_string() } else { format!("Checking {}", app.scan_step) }));
                ui.add_space(14.0);
                ui.set_max_width(360.0);
                w::progress_bar(ui, 0.0, 6.0, true);
            } else {
                ui.label(egui::RichText::new("Your library is empty").font(theme::heading(24.0)));
                ui.label(w::dim("Run a scan to find the games installed across your launchers and drives, or add one yourself."));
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
                        app.dialog = crate::app::Dialog::AddGame { title: String::new(), exe: String::new(), args: String::new() };
                    }
                });
            }
        });
        ui.add_space(30.0);
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
}

fn hero(app: &mut App, ui: &mut Ui, g: Option<&Game>) {
    let pal = p();
    let ctx = ui.ctx().clone();
    let height = (ui.available_width() * 0.30).clamp(300.0, 400.0);
    // crossfade between the previous and the current featured game
    let cur_id = g.map(|g| g.id).unwrap_or(0);
    let now = ctx.input(|i| i.time);
    let key = egui::Id::new("hero_state");
    let (prev, cur, t0): (i64, i64, f64) =
        ctx.data_mut(|d| d.get_temp(key).unwrap_or((0, cur_id, now - 10.0)));
    let (prev, cur, t0) = if cur != cur_id {
        (cur, cur_id, now)
    } else {
        (prev, cur, t0)
    };
    ctx.data_mut(|d| d.insert_temp(key, (prev, cur, t0)));
    let k = if theme::reduced() {
        1.0
    } else {
        (((now - t0) / 0.45) as f32).clamp(0.0, 1.0)
    };
    if k < 1.0 {
        ctx.request_repaint();
    }

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let r = CornerRadius::same(14);
    ui.painter().rect_filled(rect, r, pal.bg2);
    let games = app.games.clone();
    let paint_bg = |app: &mut App, ui: &mut Ui, id: i64, alpha: f32| {
        let Some(gm) = games.iter().find(|g| g.id == id) else {
            return;
        };
        let clip = ui.painter().with_clip_rect(rect);
        match app.background(&ctx, gm).or_else(|| app.cover(&ctx, gm)) {
            Some(a) => w::image_cover(&clip, rect, &a, alpha, 0, 0.22),
            None => {
                let h = (w::hash_str(gm.display_title()) % 360) as f32;
                let a = (alpha * 255.0) as u8;
                w::gradient(
                    &clip,
                    rect,
                    with_alpha(w::hsl(h, 0.35, if pal.dark { 0.18 } else { 0.84 }), a),
                    with_alpha(
                        w::hsl(h + 40.0, 0.35, if pal.dark { 0.11 } else { 0.90 }),
                        a,
                    ),
                    crate::theme::veil(pal.bg1, a),
                    with_alpha(w::hsl(h, 0.3, if pal.dark { 0.12 } else { 0.88 }), a),
                );
            }
        }
    };
    if k < 1.0 && prev != 0 {
        paint_bg(app, ui, prev, 1.0);
    }
    paint_bg(app, ui, cur_id, if prev != 0 { k } else { 1.0 });
    let p2 = ui.painter();
    w::gradient(
        p2,
        rect,
        crate::theme::veil(pal.bg0, 240),
        crate::theme::veil(pal.bg0, 0),
        crate::theme::veil(pal.bg0, 0),
        crate::theme::veil(pal.bg0, 240),
    );
    w::gradient(
        p2,
        rect,
        crate::theme::veil(pal.bg0, 0),
        crate::theme::veil(pal.bg0, 0),
        crate::theme::veil(pal.bg0, 245),
        crate::theme::veil(pal.bg0, 245),
    );
    p2.rect_stroke(rect, r, Stroke::new(1.0, pal.line), StrokeKind::Inside);

    let Some(g) = g else { return };
    let rs = app.run_state(g.id);
    let label = match rs {
        RunState::Running => "NOW PLAYING",
        RunState::Launching => "LAUNCHING",
        _ if g.last_played.is_some() => "CONTINUE PLAYING",
        _ => "FEATURED",
    };
    let inner = Rect::from_min_max(rect.min + vec2(34.0, 28.0), rect.max - vec2(34.0, 30.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut child;
    ui.label(
        egui::RichText::new(label)
            .size(12.0)
            .color(pal.accent)
            .strong(),
    );
    ui.add_space(6.0);
    // logo or title
    match app.logo(&ctx, g) {
        Some(l) => {
            let max = vec2(340.0, 110.0);
            let s = (max.x / l.size.x).min(max.y / l.size.y).min(1.4);
            let (r, _) = ui.allocate_exact_size(l.size * s, Sense::hover());
            ui.painter().image(
                l.id,
                r,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::from_white_alpha((255.0 * l.fade) as u8),
            );
        }
        None => {
            ui.set_max_width(inner.width() * 0.62);
            ui.label(
                egui::RichText::new(g.display_title())
                    .font(theme::heading(40.0))
                    .color(if pal.dark { Color32::WHITE } else { pal.text }),
            );
        }
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let pl = g.primary_platform();
        let (br, _) = ui.allocate_exact_size(
            vec2(if pl == Platform::Gog { 32.0 } else { 26.0 }, 18.0),
            Sense::hover(),
        );
        w::platform_badge(ui.painter(), br, pl);
        let mut meta = vec![pl.label().to_string()];
        if g.total_playtime() > 0 {
            meta.push(format!("{} played", human_duration(g.total_playtime())));
        }
        if let Some(lp) = g.last_played {
            meta.push(format!("last played {}", rel_time(lp)));
        }
        ui.label(
            egui::RichText::new(meta.join("   ·   "))
                .size(13.5)
                .color(pal.dim),
        );
    });
    if let Some(d) = &g.description {
        ui.add_space(4.0);
        ui.set_max_width(inner.width() * 0.55);
        ui.label(egui::RichText::new(d).size(13.5).color(pal.dim));
    }
    // buttons pinned to the bottom-left
    let btn_rect = Rect::from_min_size(
        pos2(inner.left(), inner.bottom() - 46.0),
        vec2(inner.width(), 46.0),
    );
    let mut b = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(btn_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    play_controls(app, &mut b, g, true);
    if w::big_button(&mut b, "Details", Some(Icon::Chevron), true, false, 46.0).clicked() {
        app.actions.push(Action::Goto(Page::Details(g.id)));
    }
}

fn wide_card(app: &mut App, ui: &mut Ui, g: &Game, width: f32) {
    let pal = p();
    let ctx = ui.ctx().clone();
    let height = width * 0.5;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let t = theme::anim(&ctx, resp.id.with("h"), resp.hovered(), 0.16);
    if resp.hovered() {
        app.ui.home_pick = Some(g.id);
    }
    let r = CornerRadius::same(12);
    let lift = rect.translate(vec2(0.0, -2.0 * t));
    if t > 0.01 {
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 8],
                blur: 20,
                spread: 0,
                color: Color32::from_black_alpha((110.0 * t) as u8),
            }
            .as_shape(lift, r),
        );
    }
    ui.painter().rect_filled(lift, r, pal.bg2);
    let art = app.background(&ctx, g).or_else(|| app.cover(&ctx, g));
    match art {
        Some(a) => w::image_cover(&ui.painter().with_clip_rect(lift), lift, &a, 1.0, 12, 0.22),
        None => w::placeholder_cover(ui.painter(), lift, g.display_title(), 12),
    }
    w::gradient(
        ui.painter(),
        lift,
        Color32::TRANSPARENT,
        Color32::TRANSPARENT,
        Color32::from_black_alpha(215),
        Color32::from_black_alpha(215),
    );
    ui.painter().rect_stroke(
        lift,
        r,
        Stroke::new(1.0, theme::mix(pal.line, pal.accent, t)),
        StrokeKind::Inside,
    );
    w::paint_text_fit(
        ui.painter(),
        Rect::from_min_size(
            lift.left_bottom() + vec2(14.0, -48.0),
            vec2(width - 80.0, 22.0),
        ),
        g.display_title(),
        theme::heading(17.0),
        Color32::WHITE,
        Align2::LEFT_CENTER,
    );
    let sub = format!(
        "{}  ·  {}",
        g.last_played
            .map(|l| format!("Played {}", rel_time(l)))
            .unwrap_or_default(),
        playtime_label(g)
    );
    w::paint_text_fit(
        ui.painter(),
        Rect::from_min_size(
            lift.left_bottom() + vec2(14.0, -25.0),
            vec2(width - 80.0, 18.0),
        ),
        &sub,
        FontId::proportional(12.5),
        Color32::from_white_alpha(185),
        Align2::LEFT_CENTER,
    );
    let rs = app.run_state(g.id);
    let pr = Rect::from_center_size(lift.right_bottom() - vec2(30.0, 30.0), vec2(38.0, 38.0));
    let pres = ui.interact(pr, resp.id.with("play"), Sense::click());
    let ph = theme::anim(&ctx, pres.id.with("h"), pres.hovered(), 0.1);
    if rs == RunState::NotRunning {
        ui.painter().circle_filled(
            pr.center(),
            18.0 + ph * 2.0,
            theme::mix(pal.accent, Color32::WHITE, ph * 0.25),
        );
        crate::icons::paint(
            ui.painter(),
            Rect::from_center_size(pr.center() + vec2(1.0, 0.0), vec2(16.0, 16.0)),
            Icon::Play,
            pal.accent_text,
        );
        if pres.clicked() {
            app.actions.push(Action::Play(g.id));
        }
    } else if let Some((label, c)) = state_text(rs) {
        ui.painter()
            .circle_filled(pr.center() - vec2(30.0, 0.0), 4.0, c);
        ui.painter().text(
            pr.center() - vec2(22.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.5),
            Color32::WHITE,
        );
    }
    if resp.clicked() && !pres.hovered() {
        app.actions.push(Action::Goto(Page::Details(g.id)));
    }
    game_context_menu(app, &resp, g);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn stat_tiles(_app: &mut App, ui: &mut Ui, visible: &[&Game]) {
    let total_play: i64 = visible.iter().map(|g| g.total_playtime()).sum();
    let storage: u64 = visible.iter().map(|g| g.size_bytes()).sum();
    let installed = visible.iter().filter(|g| g.is_available()).count();
    let mut plats: Vec<Platform> = visible.iter().flat_map(|g| g.platforms()).collect();
    plats.sort();
    plats.dedup();
    let tiles = [
        (
            "Games",
            visible.len().to_string(),
            format!("{installed} installed now"),
        ),
        (
            "Playtime",
            if total_play > 0 {
                human_duration(total_play)
            } else {
                "—".into()
            },
            "recorded + imported".to_string(),
        ),
        (
            "Platforms",
            plats.len().to_string(),
            "with games in your library".to_string(),
        ),
        (
            "Storage",
            if storage > 0 {
                human_bytes(storage)
            } else {
                "—".into()
            },
            "known install sizes".to_string(),
        ),
    ];
    let n = tiles.len() as f32;
    let gap = 14.0;
    let wd = (ui.available_width() - gap * (n - 1.0)) / n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (title, value, sub) in tiles {
            let (rect, _) = ui.allocate_exact_size(vec2(wd, 84.0), Sense::hover());
            let pal = p();
            ui.painter()
                .rect_filled(rect, CornerRadius::same(10), pal.bg2);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                Stroke::new(1.0, pal.line),
                StrokeKind::Inside,
            );
            ui.painter().text(
                rect.left_top() + vec2(16.0, 14.0),
                Align2::LEFT_TOP,
                title.to_uppercase(),
                FontId::proportional(11.0),
                pal.faint,
            );
            ui.painter().text(
                rect.left_top() + vec2(16.0, 30.0),
                Align2::LEFT_TOP,
                value,
                theme::heading(26.0),
                pal.text,
            );
            ui.painter().text(
                rect.left_bottom() + vec2(16.0, -10.0),
                Align2::LEFT_BOTTOM,
                sub,
                FontId::proportional(11.5),
                pal.dim,
            );
        }
    });
}

fn platform_chips(app: &mut App, ui: &mut Ui, visible: &[&Game]) {
    let mut counts: Vec<(Platform, usize)> = Platform::ALL
        .into_iter()
        .map(|pl| {
            (
                pl,
                visible
                    .iter()
                    .filter(|g| {
                        g.installs
                            .iter()
                            .any(|i| i.platform == pl && i.status == InstallStatus::Confirmed)
                    })
                    .count(),
            )
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (pl, n) in counts {
            if w::chip(ui, &format!("{}  {}", pl.label(), n), false).clicked() {
                app.actions.push(Action::ShowInLibrary(pl));
            }
        }
    });
}
