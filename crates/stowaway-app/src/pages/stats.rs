//! Statistics: playtime charts from recorded sessions. Recorded and imported playtime are shown separately.

use super::common::*;
use crate::app::App;
use crate::theme::{self, p, with_alpha};
use crate::widgets as w;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, FontId, Rect, Sense, Ui};
use std::collections::HashMap;
use stowaway_core::model::*;
use stowaway_core::util::human_duration;

const RANGES: [(&str, i64); 4] = [
    ("7 days", 7),
    ("30 days", 30),
    ("90 days", 90),
    ("1 year", 365),
];

pub fn ui(app: &mut App, ui: &mut Ui) {
    let pal = p();
    let games = app.games.clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 8, bottom: 112 }).show(ui, |ui| {
            page_header(ui, "Statistics", "Playtime Launched recorded itself is kept apart from totals imported from launchers.");
            let days = RANGES[app.ui.stats_range.min(3)].1;
            ui.horizontal(|ui| {
                for (i, (l, _)) in RANGES.iter().enumerate() {
                    if w::chip(ui, l, app.ui.stats_range == i).clicked() {
                        app.ui.stats_range = i;
                    }
                }
            });
            ui.add_space(12.0);
            let since = now_ts() - days * 86400;
            let sessions = app.db.sessions_since(since).unwrap_or_default();
            let total_rec: i64 = sessions.iter().map(|s| s.1).sum();
            let all_local: i64 = games.iter().map(|g| g.local_playtime_secs).sum();
            let all_imported: i64 = games.iter().map(|g| g.imported_playtime_secs).sum();

            let tiles = [
                (format!("Recorded, last {}", RANGES[app.ui.stats_range.min(3)].0), if total_rec > 0 { human_duration(total_rec) } else { "—".into() }, format!("{} sessions", sessions.len())),
                ("Recorded, all time".to_string(), if all_local > 0 { human_duration(all_local) } else { "—".into() }, "tracked by Launched".to_string()),
                ("Imported from launchers".to_string(), if all_imported > 0 { human_duration(all_imported) } else { "—".into() }, "reported by Steam and others".to_string()),
                ("Games played".to_string(), games.iter().filter(|g| g.total_playtime() > 0).count().to_string(), format!("of {}", games.len())),
            ];
            let gap = 14.0;
            let tw = (ui.available_width() - gap * 3.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (t, v, s) in tiles {
                    let (r, _) = ui.allocate_exact_size(vec2(tw, 84.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(10), pal.bg2);
                    ui.painter().rect_stroke(r, CornerRadius::same(10), egui::Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                    ui.painter().text(r.left_top() + vec2(16.0, 14.0), Align2::LEFT_TOP, t.to_uppercase(), FontId::proportional(10.5), pal.faint);
                    ui.painter().text(r.left_top() + vec2(16.0, 30.0), Align2::LEFT_TOP, v, theme::heading(24.0), pal.text);
                    ui.painter().text(r.left_bottom() + vec2(16.0, -10.0), Align2::LEFT_BOTTOM, s, FontId::proportional(11.5), pal.dim);
                }
            });
            ui.add_space(16.0);

            // daily bar chart
            w::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                w::section_title(ui, "Recorded playtime per day");
                if sessions.is_empty() {
                    ui.add_space(6.0);
                    ui.label(w::dim("No sessions recorded in this period yet. Play a game from Launched and it shows up here."));
                    ui.add_space(6.0);
                } else {
                    bar_chart(ui, &sessions, days);
                }
            });
            ui.add_space(14.0);

            // top games & platform split
            let mut per_game: HashMap<i64, i64> = HashMap::new();
            for s in &sessions {
                *per_game.entry(s.2).or_default() += s.1;
            }
            let mut top: Vec<(i64, i64)> = per_game.into_iter().collect();
            top.sort_by_key(|x| std::cmp::Reverse(x.1));
            let mut all_time: Vec<&Game> = games.iter().filter(|g| g.total_playtime() > 0).collect();
            all_time.sort_by_key(|g| std::cmp::Reverse(g.total_playtime()));
            ui.columns(2, |cols| {
                w::card_frame().show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    w::section_title(ui, "Most played in this period");
                    if top.is_empty() {
                        ui.label(w::dim("Nothing recorded."));
                    }
                    let max = top.first().map(|t| t.1).unwrap_or(1).max(1);
                    for (gid, secs) in top.iter().take(8) {
                        if let Some(g) = app.game(*gid) {
                            hbar(ui, g.display_title(), *secs, max, pal.accent);
                        }
                    }
                });
                w::card_frame().show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    w::section_title(ui, "Most played overall");
                    let max = all_time.first().map(|g| g.total_playtime()).unwrap_or(1).max(1);
                    if all_time.is_empty() {
                        ui.label(w::dim("No playtime known yet."));
                    }
                    for g in all_time.iter().take(8) {
                        hbar(ui, g.display_title(), g.total_playtime(), max, theme::mix(pal.accent, pal.text, 0.45));
                    }
                    ui.label(egui::RichText::new("Totals combine recorded and imported time.").size(11.5).color(pal.faint));
                });
            });
            ui.add_space(14.0);
            let mut by_platform: HashMap<Platform, (i64, usize)> = HashMap::new();
            for g in games.iter() {
                let e = by_platform.entry(g.primary_platform()).or_default();
                e.0 += g.total_playtime();
                e.1 += 1;
            }
            let mut v: Vec<_> = by_platform.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse((x.1 .0, x.1 .1)));
            w::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                w::section_title(ui, "By platform");
                let max = v.iter().map(|x| x.1 .0).max().unwrap_or(1).max(1);
                for (pl, (secs, n)) in v {
                    hbar(ui, &format!("{}  ({n} games)", pl.label()), secs, max, w::platform_color(pl));
                }
            });
        });
    });
}

fn hbar(ui: &mut Ui, label: &str, value: i64, max: i64, color: egui::Color32) {
    let pal = p();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let lw = (r.width() * 0.42).min(260.0);
    w::paint_text_fit(
        ui.painter(),
        Rect::from_min_size(r.min, vec2(lw - 8.0, r.height())),
        label,
        FontId::proportional(13.0),
        pal.text,
        Align2::LEFT_CENTER,
    );
    let track = Rect::from_min_max(
        pos2(r.left() + lw, r.center().y - 5.0),
        pos2(r.right() - 74.0, r.center().y + 5.0),
    );
    ui.painter()
        .rect_filled(track, CornerRadius::same(5), pal.bg1);
    let f = (value as f32 / max as f32).clamp(0.0, 1.0);
    if value > 0 {
        ui.painter().rect_filled(
            Rect::from_min_size(
                track.min,
                vec2((track.width() * f).max(6.0), track.height()),
            ),
            CornerRadius::same(5),
            color,
        );
    }
    ui.painter().text(
        pos2(r.right(), r.center().y),
        Align2::RIGHT_CENTER,
        if value > 0 {
            human_duration(value)
        } else {
            "—".into()
        },
        FontId::proportional(12.5),
        pal.dim,
    );
}

fn bar_chart(ui: &mut Ui, sessions: &[(i64, i64, i64)], days: i64) {
    use chrono::{Duration, Local, TimeZone};
    let pal = p();
    let today = Local::now().date_naive();
    let buckets = if days > 90 { 52 } else { days as usize };
    let per = if days > 90 { 7 } else { 1 };
    let mut vals = vec![0i64; buckets];
    for (ts, secs, _) in sessions {
        if let Some(d) = Local.timestamp_opt(*ts, 0).single() {
            let age = (today - d.date_naive()).num_days().max(0) as usize;
            let b = age / per;
            if b < buckets {
                vals[buckets - 1 - b] += secs;
            }
        }
    }
    let max = *vals.iter().max().unwrap_or(&1).max(&1);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::hover());
    let plot = Rect::from_min_max(r.min + vec2(46.0, 8.0), r.max - vec2(4.0, 24.0));
    for i in 0..=3 {
        let y = plot.bottom() - plot.height() * i as f32 / 3.0;
        ui.painter().hline(
            plot.x_range(),
            y,
            egui::Stroke::new(1.0, with_alpha(pal.line, 140)),
        );
        ui.painter().text(
            pos2(plot.left() - 8.0, y),
            Align2::RIGHT_CENTER,
            human_duration(max * i / 3),
            FontId::proportional(10.5),
            pal.faint,
        );
    }
    let bw = plot.width() / buckets as f32;
    let hover = resp.hover_pos();
    let mut tip = None;
    for (i, v) in vals.iter().enumerate() {
        let x = plot.left() + bw * i as f32;
        let col = Rect::from_min_max(pos2(x, plot.top()), pos2(x + bw, plot.bottom()));
        let hov = hover.is_some_and(|h| col.contains(h));
        if *v > 0 {
            let h = plot.height() * *v as f32 / max as f32;
            let bar = Rect::from_min_max(
                pos2(x + bw * 0.15, plot.bottom() - h),
                pos2(x + bw * 0.85, plot.bottom()),
            );
            ui.painter().rect_filled(
                bar,
                CornerRadius::same(3),
                if hov {
                    pal.accent
                } else {
                    with_alpha(pal.accent, 190)
                },
            );
        }
        if hov {
            let d = today - Duration::days(((buckets - 1 - i) * per) as i64);
            tip = Some(format!(
                "{}: {}",
                d.format("%b %e"),
                if *v > 0 {
                    human_duration(*v)
                } else {
                    "no play".into()
                }
            ));
        }
        if buckets <= 31 && (i % 5 == 0 || i == buckets - 1) || buckets > 31 && i % 8 == 0 {
            let d = today - Duration::days(((buckets - 1 - i) * per) as i64);
            ui.painter().text(
                pos2(x + bw / 2.0, plot.bottom() + 6.0),
                Align2::CENTER_TOP,
                d.format("%b %e").to_string(),
                FontId::proportional(10.5),
                pal.faint,
            );
        }
    }
    if let Some(t) = tip {
        resp.on_hover_text(t);
    }
}
