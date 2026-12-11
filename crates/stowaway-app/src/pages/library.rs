//! Library: virtualised grid / list / compact views with search, filters and sorting.

use super::common::*;
use crate::app::{Action, App, Avail, Dialog, SortKey};
use crate::icons::Icon;
use crate::theme::{self, p};
use crate::widgets as w;
use eframe::egui::{self, vec2, Ui};
use stowaway_core::config::ViewMode;
use stowaway_core::model::*;

pub fn ui(app: &mut App, ui: &mut Ui) {
    let pal = p();
    let more_id = egui::Id::new("lib_more");
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 28,
            right: 28,
            top: crate::chrome::TOP_PAD as i8,
            bottom: 0,
        })
        .show(ui, |ui| {
            let inline_platforms = ui.available_width() >= 1000.0;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Library")
                        .font(theme::heading(28.0))
                        .color(pal.text),
                );
                if inline_platforms {
                    ui.add_space(12.0);
                    let width = (ui.available_width() - 150.0).max(0.0);
                    ui.allocate_ui_with_layout(
                        vec2(width, 34.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| platform_switch(app, ui),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::accent_button(ui, "Add game", Some(Icon::Plus), true).clicked() {
                        app.dialog = Dialog::AddGame {
                            title: String::new(),
                            exe: String::new(),
                            args: String::new(),
                        };
                    }
                });
            });
            ui.add_space(6.0);
            if !inline_platforms {
                platform_switch(app, ui);
                ui.add_space(6.0);
            }
            let mut more = ui
                .ctx()
                .data(|d| d.get_temp::<bool>(more_id))
                .unwrap_or(false);
            sort_row(app, ui, &mut more);
            ui.ctx().data_mut(|d| d.insert_temp(more_id, more));
            if more {
                ui.add_space(6.0);
                filter_bar(app, ui);
            }
            ui.add_space(6.0);
        });

    if app.view.is_empty() {
        egui::Frame::new().inner_margin(28).show(ui, |ui| {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                if app.games.is_empty() {
                    ui.label(egui::RichText::new("No games yet").font(theme::heading(22.0)));
                    ui.label(w::dim(
                        "Run a quick scan from Discovery to find what is installed.",
                    ));
                    ui.add_space(10.0);
                    if w::accent_button(ui, "Quick scan", Some(Icon::Discovery), true).clicked() {
                        app.actions.push(Action::QuickScan);
                    }
                } else {
                    ui.label(egui::RichText::new("Nothing matches").font(theme::heading(22.0)));
                    ui.label(w::dim("Try a different search or clear the filters."));
                    ui.add_space(10.0);
                    if w::ghost_button(ui, "Clear search and filters", Some(Icon::Close)).clicked()
                    {
                        app.q.clear();
                        app.filters = Default::default();
                        app.view_dirty = true;
                    }
                }
            });
        });
        return;
    }

    let mode = app.settings.read().view_mode;
    let games = app.games.clone();
    let view = app.view.clone();
    let pad = 40.0;
    match mode {
        ViewMode::Grid => {
            let gap = 20.0;
            let avail = ui.available_width() - pad * 2.0;
            let target = 150.0 * app.settings.read().card_size.clamp(0.7, 1.5);
            let cols = (((avail + gap) / (target + gap)).floor() as usize).max(2);
            let cw = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
            let row_h = cw * 1.5 + 50.0 + gap + 10.0;
            let real_rows = view.len().div_ceil(cols);
            // one extra empty row so the last games can scroll clear of the floating dock
            let rows = real_rows + 1;
            egui::ScrollArea::vertical().id_salt(("scroll", app.page_t0.to_bits())).drag_to_scroll(false)
                .auto_shrink([false, false])
                .show_rows(ui, row_h, rows, |ui, range| {
                    ui.spacing_mut().item_spacing = vec2(gap, gap);
                    for r in range {
                        if r >= real_rows {
                            ui.add_space(crate::chrome::DOCK_H);
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            ui.spacing_mut().item_spacing.x = gap;
                            for c in 0..cols {
                                if let Some(&gi) = view.get(r * cols + c) {
                                    game_card(app, ui, &games[gi], cw);
                                }
                            }
                        });
                        ui.add_space(0.0);
                    }
                });
        }
        ViewMode::List | ViewMode::Compact => {
            let compact = mode == ViewMode::Compact;
            let rh = if compact { 34.0 } else { 62.0 } + 4.0;
            egui::ScrollArea::vertical().id_salt(("scroll", app.page_t0.to_bits())).drag_to_scroll(false)
                .auto_shrink([false, false])
                .show_rows(ui, rh, view.len() + 2, |ui, range| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for i in range {
                        if i >= view.len() {
                            ui.add_space(rh - 4.0);
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width() - pad);
                                game_row(app, ui, &games[view[i]], compact, i % 2 == 1);
                            });
                        });
                    }
                });
        }
    }
}

fn platform_switch(app: &mut App, ui: &mut Ui) {
    let pal = p();
    let mut plats: Vec<Platform> = app
        .games
        .iter()
        .flat_map(|g| {
            g.installs
                .iter()
                .filter(|i| i.status == InstallStatus::Confirmed)
                .map(|i| i.platform)
        })
        .collect();
    plats.sort_by_key(|p| p.label());
    plats.dedup();
    if app.filters.platform.is_some_and(|f| !plats.contains(&f)) {
        // the filtered platform no longer has games: fall back to All
        app.filters.platform = None;
        app.view_dirty = true;
    }
    let mut items: Vec<(Option<Platform>, String)> = vec![(None, "All".into())];
    items.extend(plats.into_iter().map(|p| (Some(p), p.label().to_string())));
    let font = theme::heading(13.0);
    let widths: Vec<f32> = items
        .iter()
        .map(|(_, l)| {
            ui.painter()
                .layout_no_wrap(l.clone(), font.clone(), pal.text)
                .size()
                .x
                + 26.0
        })
        .collect();
    let max_w = ui.available_width();
    let raw: f32 = widths.iter().sum::<f32>() + 8.0;
    let fit = (max_w / raw).min(1.0);
    let widths: Vec<f32> = widths.iter().map(|w| w * fit).collect();
    let total = raw * fit;
    let (outer, _) = ui.allocate_exact_size(vec2(max_w, 34.0), egui::Sense::hover());
    let mut x = outer.center().x - total.min(max_w) / 2.0;
    let bar = egui::Rect::from_min_size(egui::pos2(x, outer.top()), vec2(total.min(max_w), 34.0));
    ui.painter()
        .rect_filled(bar, egui::CornerRadius::same(17), theme::wash(0.071));
    x += 4.0;
    let cur = items
        .iter()
        .position(|(p, _)| *p == app.filters.platform)
        .unwrap_or(0);
    let tx: f32 = x + widths[..cur].iter().sum::<f32>();
    let ix = theme::anim_to(ui.ctx(), egui::Id::new("lib_seg_x"), tx, 0.3);
    let iw = theme::anim_to(ui.ctx(), egui::Id::new("lib_seg_w"), widths[cur], 0.3);
    ui.painter().rect_filled(
        egui::Rect::from_min_size(egui::pos2(ix, outer.top() + 4.0), vec2(iw, 26.0)),
        egui::CornerRadius::same(13),
        pal.text,
    );
    let mut dirty = false;
    for (i, ((pl, label), wd)) in items.iter().zip(&widths).enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, outer.top() + 4.0), vec2(*wd, 26.0));
        let resp = ui.interact(r, egui::Id::new(("seg", i)), egui::Sense::click());
        let on = i == cur;
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font.clone(),
            if on {
                pal.bg0
            } else if resp.hovered() {
                pal.text
            } else {
                pal.dim
            },
        );
        if resp.clicked() && !on {
            app.filters.platform = *pl;
            dirty = true;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        x += wd;
    }
    if dirty {
        app.view_dirty = true;
    }
}

fn sort_row(app: &mut App, ui: &mut Ui, more: &mut bool) {
    let mut dirty = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        ui.label(w::dim("Sort by"));
        for (k, l) in [
            (SortKey::LastPlayed, "Recently played"),
            (SortKey::Playtime, "Most played"),
            (SortKey::Alpha, "A to Z"),
            (SortKey::Added, "Recently added"),
        ] {
            if w::chip(ui, l, app.sort == k).clicked() && app.sort != k {
                app.sort = k;
                app.sort_desc = false;
                dirty = true;
            }
        }
        ui.add_space(8.0);
        ui.label(w::dim("Card size"));
        let mut cs = app.settings.read().card_size;
        let r = ui.add_sized(
            [110.0, 20.0],
            egui::Slider::new(&mut cs, 0.7..=1.5).show_value(false),
        );
        if r.changed() {
            app.settings.write().card_size = cs;
        }
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            app.actions.push(Action::SaveSettings);
        }
        ui.add_space(8.0);
        if w::chip(ui, if *more { "Less" } else { "More" }, *more).clicked() {
            *more = !*more;
        }
        if app.filters.active() && w::ghost_button(ui, "Reset", Some(Icon::Close)).clicked() {
            app.filters = Default::default();
            dirty = true;
        }
    });
    if dirty {
        app.view_dirty = true;
    }
}

fn filter_bar(app: &mut App, ui: &mut Ui) {
    let mut dirty = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let mut vm = app.settings.read().view_mode;
        for (m, ic, tip) in [
            (ViewMode::Grid, Icon::Grid, "Grid"),
            (ViewMode::List, Icon::List, "List"),
            (ViewMode::Compact, Icon::Compact, "Compact list"),
        ] {
            if w::icon_button(ui, ic, tip, vm == m).clicked() {
                vm = m;
                app.settings.write().view_mode = m;
                app.actions.push(Action::SaveSettings);
            }
        }
        // genre
        let mut genres: Vec<String> = app.games.iter().flat_map(|g| g.genres.clone()).collect();
        genres.sort();
        genres.dedup();
        if !genres.is_empty() {
            egui::ComboBox::from_id_salt("genre")
                .selected_text(
                    app.filters
                        .genre
                        .clone()
                        .unwrap_or_else(|| "All genres".into()),
                )
                .width(150.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(app.filters.genre.is_none(), "All genres")
                        .clicked()
                    {
                        app.filters.genre = None;
                        dirty = true;
                    }
                    for ge in genres {
                        if ui
                            .selectable_label(app.filters.genre.as_deref() == Some(&ge), &ge)
                            .clicked()
                        {
                            app.filters.genre = Some(ge);
                            dirty = true;
                        }
                    }
                });
        }
        // availability
        egui::ComboBox::from_id_salt("avail")
            .selected_text(match app.filters.avail {
                Avail::All => "Any availability",
                Avail::Installed => "Installed",
                Avail::Unavailable => "Unavailable",
            })
            .width(150.0)
            .show_ui(ui, |ui| {
                for (a, l) in [
                    (Avail::All, "Any availability"),
                    (Avail::Installed, "Installed"),
                    (Avail::Unavailable, "Unavailable"),
                ] {
                    if ui.selectable_value(&mut app.filters.avail, a, l).changed() {
                        dirty = true;
                    }
                }
            });
        if w::chip(ui, "Favorites", app.filters.favorites).clicked() {
            app.filters.favorites = !app.filters.favorites;
            dirty = true;
        }
        if w::chip(ui, "Hidden", app.filters.show_hidden).clicked() {
            app.filters.show_hidden = !app.filters.show_hidden;
            dirty = true;
        }
        // collections
        let colls = app.collections.clone();
        for (cid, name) in &colls {
            let sel = app.filters.collection == Some(*cid);
            let r = w::chip(ui, name, sel);
            if r.clicked() {
                app.filters.collection = if sel { None } else { Some(*cid) };
                dirty = true;
            }
            r.context_menu(|ui| {
                if ui.button("Delete collection").clicked() {
                    app.actions.push(Action::DeleteCollection(*cid));
                    ui.close_menu();
                }
            });
        }
        if w::chip(ui, "+ Collection", false).clicked() {
            app.dialog = Dialog::NewCollection(String::new());
        }
        // tags
        let mut tags: Vec<String> = app.games.iter().flat_map(|g| g.tags.clone()).collect();
        tags.sort();
        tags.dedup();
        for t in tags.into_iter().take(12) {
            let sel = app.filters.tag.as_deref() == Some(&t);
            if w::chip(ui, &format!("#{t}"), sel).clicked() {
                app.filters.tag = if sel { None } else { Some(t) };
                dirty = true;
            }
        }
        if app.filters.active() && w::ghost_button(ui, "Reset", Some(Icon::Close)).clicked() {
            app.filters = Default::default();
            dirty = true;
        }
    });
    if dirty {
        app.view_dirty = true;
    }
}
