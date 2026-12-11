//! The bottom dock and the Ctrl+K command palette.

use crate::app::{Action, App, Page};
use crate::icons::Icon;
use crate::theme::{self, p};
use crate::widgets as w;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Key, Modifiers, Rect, Sense, Stroke,
    StrokeKind,
};
use stowaway_core::model::InstallStatus;

/// Height reserved for the dock below the page content.
pub const DOCK_H: f32 = 84.0;

impl App {
    pub fn open_palette(&mut self) {
        if self.ui.setup.is_some()
            || self.bigpicture
            || !matches!(self.dialog, crate::app::Dialog::None)
        {
            return;
        }
        self.ui.pal_open = true;
        self.ui.pal_q.clear();
        self.ui.pal_sel = 0;
        self.ui.pal_focus = true;
    }

    pub fn dock(&mut self, ctx: &egui::Context) {
        let pal = p();
        egui::TopBottomPanel::bottom("dock")
            .exact_height(DOCK_H)
            .resizable(false)
            .frame(egui::Frame::new().fill(pal.bg0))
            .show(ctx, |ui| {
                let items: [(Icon, &str, Option<Page>); 7] = [
                    (Icon::Home, "Home", Some(Page::Home)),
                    (Icon::Library, "Library", Some(Page::Library)),
                    (Icon::Platforms, "Platforms", Some(Page::Platforms)),
                    (Icon::Discovery, "Discovery", Some(Page::Discovery)),
                    (Icon::Search, "Search  (Ctrl+K)", None),
                    (Icon::Stats, "Statistics", Some(Page::Stats)),
                    (Icon::Settings, "Settings", Some(Page::Settings)),
                ];
                let (bw, bh, gap, padx) = (46.0, 46.0, 4.0, 7.0);
                let search_w = 62.0;
                let total_w = items
                    .iter()
                    .map(|(_, _, pg)| if pg.is_none() { search_w } else { bw })
                    .sum::<f32>()
                    + gap * (items.len() as f32 - 1.0)
                    + padx * 2.0;
                let area = ui.max_rect();
                let pill = Rect::from_center_size(
                    pos2(area.center().x, area.center().y - 2.0),
                    vec2(total_w, bh + padx * 2.0),
                );
                let painter = ui.painter();
                painter.add(
                    egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.dark { 110 } else { 36 }),
                    }
                    .as_shape(pill, CornerRadius::same(30)),
                );
                painter.rect_filled(pill, CornerRadius::same(30), theme::solid(pal.bg2, 226));
                painter.rect_stroke(
                    pill,
                    CornerRadius::same(30),
                    Stroke::new(1.0, pal.line),
                    StrokeKind::Inside,
                );
                let review_n = self.review.len();
                let mut x = pill.left() + padx;
                for (icon, label, pg) in items {
                    let width = if pg.is_none() { search_w } else { bw };
                    let r = Rect::from_min_size(pos2(x, pill.top() + padx), vec2(width, bh));
                    x += width + gap;
                    let id = egui::Id::new(("dock", label));
                    let resp = ui.interact(r, id, Sense::click());
                    let hov = theme::anim(ctx, id.with("h"), resp.hovered(), 0.12);
                    let active = match pg {
                        Some(pg) => {
                            std::mem::discriminant(&self.page) == std::mem::discriminant(&pg)
                                || (pg == Page::Library && matches!(self.page, Page::Details(_)))
                        }
                        None => self.ui.pal_open,
                    };
                    let act = theme::anim(ctx, id.with("a"), active, 0.18);
                    let rr = CornerRadius::same(23);
                    let painter = ui.painter();
                    let col = if pg.is_none() {
                        painter.rect_filled(r, rr, pal.accent);
                        painter.rect_filled(
                            r,
                            rr,
                            theme::with_alpha(Color32::WHITE, (34.0 * hov) as u8),
                        );
                        pal.accent_text
                    } else {
                        painter.rect_filled(
                            r,
                            rr,
                            theme::with_alpha(pal.text, (22.0 * hov * (1.0 - act)) as u8),
                        );
                        painter.rect_filled(
                            r,
                            rr,
                            theme::with_alpha(pal.text, (255.0 * act) as u8),
                        );
                        theme::mix(theme::mix(pal.dim, pal.text, hov), pal.bg2, act)
                    };
                    crate::icons::paint(
                        painter,
                        Rect::from_center_size(r.center(), vec2(20.0, 20.0)),
                        icon,
                        col,
                    );
                    if pg == Some(Page::Discovery) && review_n > 0 {
                        let c = pos2(r.right() - 9.0, r.top() + 9.0);
                        painter.circle_filled(c, 7.0, pal.accent);
                        painter.text(
                            c,
                            Align2::CENTER_CENTER,
                            review_n.min(99).to_string(),
                            FontId::proportional(9.5),
                            pal.accent_text,
                        );
                    }
                    if resp.clicked() {
                        match pg {
                            Some(pg) => self.actions.push(Action::Goto(pg)),
                            None => self.open_palette(),
                        }
                    }
                    resp.on_hover_text(label)
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            });
    }

    /// Games matching the palette query (recent games when the query is empty).
    fn palette_hits(&self) -> Vec<usize> {
        let q = self.ui.pal_q.to_lowercase();
        let tokens: Vec<&str> = q.split_whitespace().collect();
        let mut hits: Vec<(usize, u8)> = Vec::new();
        for (i, g) in self.games.iter().enumerate() {
            if g.hidden
                || !g
                    .installs
                    .iter()
                    .any(|n| n.status == InstallStatus::Confirmed)
            {
                continue;
            }
            if tokens.is_empty() {
                hits.push((i, 0));
                continue;
            }
            let t = g.display_title().to_lowercase();
            if tokens.iter().all(|k| t.contains(k)) {
                let rank = if t.starts_with(tokens[0]) {
                    0
                } else if t.split_whitespace().any(|wd| wd.starts_with(tokens[0])) {
                    1
                } else {
                    2
                };
                hits.push((i, rank));
            }
        }
        if tokens.is_empty() {
            hits.sort_by_key(|(i, _)| std::cmp::Reverse(self.games[*i].last_played));
        } else {
            hits.sort_by(|a, b| {
                a.1.cmp(&b.1).then_with(|| {
                    self.games[a.0]
                        .display_title()
                        .to_lowercase()
                        .cmp(&self.games[b.0].display_title().to_lowercase())
                })
            });
        }
        hits.into_iter().take(7).map(|(i, _)| i).collect()
    }

    pub fn palette(&mut self, ctx: &egui::Context) {
        if !self.ui.pal_open {
            return;
        }
        let pal = p();
        let screen = ctx.screen_rect();
        let hits = self.palette_hits();
        if self.ui.pal_sel >= hits.len() {
            self.ui.pal_sel = hits.len().saturating_sub(1);
        }
        // keys first, so egui's own focus handling never sees them
        let (esc, down, up, enter, ctrl_enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::COMMAND, Key::Enter),
            )
        });
        if esc {
            self.ui.pal_open = false;
            return;
        }
        if down && !hits.is_empty() {
            self.ui.pal_sel = (self.ui.pal_sel + 1) % hits.len();
        }
        if up && !hits.is_empty() {
            self.ui.pal_sel = (self.ui.pal_sel + hits.len() - 1) % hits.len();
        }

        // scrim: swallows clicks outside the panel and closes on click
        let scrim = egui::Area::new(egui::Id::new("pal_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    r,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if pal.dark { 150 } else { 80 }),
                );
                resp
            })
            .inner;

        let width = 580.0_f32.min(screen.width() - 40.0);
        let top = (screen.height() * 0.14).max(60.0);
        let mut play: Option<i64> = None;
        let mut open: Option<i64> = None;
        let mut inside = Rect::NOTHING;
        egui::Area::new(egui::Id::new("pal_panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(screen.center().x - width / 2.0, top))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::solid(pal.bg2, 244))
                    .stroke(Stroke::new(1.0, pal.line))
                    .corner_radius(CornerRadius::same(16))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 24],
                        blur: 60,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.dark { 150 } else { 60 }),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        // input
                        let mut q = self.ui.pal_q.clone();
                        let te = egui::TextEdit::singleline(&mut q)
                            .id(egui::Id::new("pal_input"))
                            .hint_text(egui::RichText::new("Search your library").color(pal.faint))
                            .font(FontId::proportional(18.0))
                            .frame(false)
                            .desired_width(width - 44.0)
                            .margin(vec2(22.0, 18.0));
                        let resp = ui.add(te);
                        if self.ui.pal_focus || !resp.has_focus() {
                            resp.request_focus();
                            self.ui.pal_focus = false;
                        }
                        if q != self.ui.pal_q {
                            self.ui.pal_q = q;
                            self.ui.pal_sel = 0;
                        }
                        ui.painter().hline(
                            ui.min_rect().x_range(),
                            resp.rect.bottom(),
                            Stroke::new(1.0, pal.line),
                        );
                        ui.add_space(6.0);
                        if hits.is_empty() {
                            ui.add_space(14.0);
                            ui.vertical_centered(|ui| {
                                ui.label(w::dim("No games match that."));
                            });
                            ui.add_space(14.0);
                        }
                        for (n, gi) in hits.iter().enumerate() {
                            let g = self.games[*gi].clone();
                            let (rect, rresp) =
                                ui.allocate_exact_size(vec2(width, 54.0), Sense::click());
                            let sel = n == self.ui.pal_sel;
                            if rresp.hovered() && ctx.input(|i| i.pointer.delta().length() > 0.0) {
                                self.ui.pal_sel = n;
                            }
                            let inner = rect.shrink2(vec2(8.0, 1.0));
                            if sel {
                                ui.painter()
                                    .rect_filled(inner, CornerRadius::same(10), pal.bg3);
                            }
                            let th = Rect::from_min_size(
                                pos2(inner.left() + 10.0, inner.top() + 6.0),
                                vec2(29.0, 42.0),
                            );
                            match self.cover(ctx, &g) {
                                Some(a) => w::image_cover(ui.painter(), th, &a, 1.0, 4, 0.3),
                                None => {
                                    w::placeholder_cover(ui.painter(), th, g.display_title(), 4)
                                }
                            }
                            ui.painter().text(
                                pos2(th.right() + 14.0, inner.center().y - 9.0),
                                Align2::LEFT_CENTER,
                                g.display_title(),
                                theme::heading(15.0),
                                pal.text,
                            );
                            let sub = format!(
                                "{} · {}",
                                g.primary_platform().label(),
                                super::pages::common::playtime_label(&g)
                            );
                            ui.painter().text(
                                pos2(th.right() + 14.0, inner.center().y + 10.0),
                                Align2::LEFT_CENTER,
                                sub,
                                FontId::proportional(12.0),
                                pal.dim,
                            );
                            // Play chip
                            let chip = Rect::from_center_size(
                                pos2(inner.right() - 40.0, inner.center().y),
                                vec2(60.0, 28.0),
                            );
                            let cresp = ui.interact(
                                chip,
                                egui::Id::new(("pal_play", g.id)),
                                Sense::click(),
                            );
                            if sel || cresp.hovered() {
                                ui.painter().rect_filled(
                                    chip,
                                    CornerRadius::same(14),
                                    if g.is_available() {
                                        pal.accent
                                    } else {
                                        pal.bg3
                                    },
                                );
                                ui.painter().text(
                                    chip.center(),
                                    Align2::CENTER_CENTER,
                                    "Play",
                                    theme::heading(13.0),
                                    if g.is_available() {
                                        pal.accent_text
                                    } else {
                                        pal.faint
                                    },
                                );
                            }
                            if cresp.clicked() && g.is_available() {
                                play = Some(g.id);
                            } else if rresp.clicked() {
                                open = Some(g.id);
                            }
                            if sel && enter {
                                open = Some(g.id);
                            }
                        }
                        ui.add_space(6.0);
                        let foot = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover()).0;
                        ui.painter()
                            .hline(foot.x_range(), foot.top(), Stroke::new(1.0, pal.line));
                        ui.painter().text(
                            pos2(foot.left() + 22.0, foot.center().y),
                            Align2::LEFT_CENTER,
                            "Enter to open     Ctrl+Enter to see all in Library     Esc to close",
                            FontId::proportional(11.5),
                            pal.faint,
                        );
                    });
                inside = ui.min_rect();
            });
        if ctrl_enter {
            self.q = self.ui.pal_q.clone();
            self.view_dirty = true;
            self.ui.pal_open = false;
            self.actions.push(Action::Goto(Page::Library));
            return;
        }
        if let Some(id) = play {
            self.ui.pal_open = false;
            self.actions.push(Action::Play(id));
        } else if let Some(id) = open {
            self.ui.pal_open = false;
            self.actions.push(Action::Goto(Page::Details(id)));
        } else if scrim.clicked()
            && ctx
                .pointer_interact_pos()
                .is_some_and(|pt| !inside.contains(pt))
        {
            self.ui.pal_open = false;
        }
    }
}
