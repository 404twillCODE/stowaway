//! Platforms: every supported launcher, whether it is installed, and how many games it holds.

use super::common::*;
use crate::app::{Action, App};
use crate::icons::Icon;
use crate::theme::p;
use crate::widgets as w;
use eframe::egui::{self, vec2, Rect, Sense, Ui};
use stowaway_core::model::*;

pub fn ui(app: &mut App, ui: &mut Ui) {
    let pal = p();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 8, bottom: 112 }).show(ui, |ui| {
            page_header(ui, "Platforms", "Launchers and stores Stowaway knows how to read. Games always launch through their own launcher.");
            let games = app.games.clone();
            let launchers = app.launchers.clone();
            let n = ((ui.available_width() / 330.0) as usize).clamp(1, 4);
            let gap = 14.0;
            let cw = (ui.available_width() - gap * (n as f32 - 1.0)) / n as f32;
            let list: Vec<Platform> = Platform::ALL.into_iter().collect();
            for chunk in list.chunks(n) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &pl in chunk {
                        let count = games.iter().filter(|g| !g.hidden && g.installs.iter().any(|i| i.platform == pl && i.status == InstallStatus::Confirmed)).count();
                        let play: i64 = games.iter().filter(|g| g.installs.iter().any(|i| i.platform == pl && i.status == InstallStatus::Confirmed)).map(|g| g.total_playtime()).sum();
                        let status = launchers.iter().find(|l| l.platform == pl);
                        let enabled = app.settings.read().platform_enabled(pl);
                        let (rect, resp) = ui.allocate_exact_size(vec2(cw, 128.0), Sense::click());
                        let t = crate::theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.14);
                        let painter = ui.painter();
                        painter.rect_filled(rect, egui::CornerRadius::same(12), crate::theme::mix(pal.bg2, pal.bg3, t));
                        painter.rect_stroke(rect, egui::CornerRadius::same(12), egui::Stroke::new(1.0, crate::theme::mix(pal.line, w::platform_color(pl), t)), egui::StrokeKind::Inside);
                        let b = Rect::from_min_size(rect.min + vec2(16.0, 16.0), vec2(if pl == Platform::Gog { 38.0 } else { 30.0 }, 22.0));
                        w::platform_badge(painter, b, pl);
                        painter.text(rect.min + vec2(16.0, 50.0), egui::Align2::LEFT_TOP, pl.label(), crate::theme::heading(17.0), pal.text);
                        painter.text(rect.min + vec2(16.0, 74.0), egui::Align2::LEFT_TOP, format!("{count} game{}", if count == 1 { "" } else { "s" }), egui::FontId::proportional(13.0), pal.dim);
                        if play > 0 {
                            painter.text(rect.min + vec2(16.0, 92.0), egui::Align2::LEFT_TOP, format!("{} played", stowaway_core::util::human_duration(play)), egui::FontId::proportional(12.0), pal.faint);
                        }
                        let (txt, col) = if !enabled {
                            ("Disabled", pal.faint)
                        } else if pl.has_launcher() {
                            match status {
                                Some(s) if s.installed => ("Launcher installed", pal.ok),
                                _ => ("Launcher not found", pal.warn),
                            }
                        } else {
                            ("No launcher needed", pal.dim)
                        };
                        let font = egui::FontId::proportional(11.5);
                        painter.circle_filled(rect.right_top() + vec2(-16.0 - painter.layout_no_wrap(txt.into(), font.clone(), col).size().x - 10.0, 27.0), 3.5, col);
                        painter.text(rect.right_top() + vec2(-16.0, 27.0), egui::Align2::RIGHT_CENTER, txt, font, col);
                        if pl.has_launcher() && status.is_some_and(|s| s.installed) {
                            let br = Rect::from_min_size(rect.right_bottom() - vec2(112.0, 40.0), vec2(96.0, 28.0));
                            let r = ui.interact(br, resp.id.with("open"), Sense::click());
                            ui.painter().rect_filled(br, egui::CornerRadius::same(14), crate::theme::with_alpha(pal.text, if r.hovered() { 36 } else { 18 }));
                            ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, "Open app", egui::FontId::proportional(12.5), pal.text);
                            if r.clicked() {
                                app.actions.push(Action::OpenLauncher(pl));
                            }
                        } else if resp.clicked() && count > 0 {
                            app.actions.push(Action::ShowInLibrary(pl));
                        }
                        if resp.clicked() && count > 0 && ui.input(|i| i.pointer.interact_pos()).is_some_and(|pp| !Rect::from_min_size(rect.right_bottom() - vec2(112.0, 40.0), vec2(96.0, 28.0)).contains(pp)) {
                            app.actions.push(Action::ShowInLibrary(pl));
                        }
                        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });
                ui.add_space(gap);
            }
            ui.add_space(6.0);
            ui.label(w::dim("Disable platforms you do not use in Settings > Scanning."));
            let _ = Icon::Check;
        });
    });
}
