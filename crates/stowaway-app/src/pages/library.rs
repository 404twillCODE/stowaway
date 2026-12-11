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
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 28,
            right: 28,
            top: 8,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Library")
                        .font(theme::heading(30.0))
                        .color(pal.text),
                );
                ui.label(w::dim(format!(
                    "{} of {} games",
                    app.view.len(),
                    app.games
                        .iter()
                        .filter(|g| g
                            .installs
                            .iter()
                            .any(|i| i.status == InstallStatus::Confirmed))
                        .count()
                )));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::accent_button(ui, "Add game", Some(Icon::Plus), true).clicked() {
                        app.dialog = Dialog::AddGame {
                            title: String::new(),
                            exe: String::new(),
                            args: String::new(),
                        };
                    }
                    ui.add_space(8.0);
                    let mut vm = app.settings.read().view_mode;
                    for (m, ic, tip) in [
                        (ViewMode::Compact, Icon::Compact, "Compact list"),
                        (ViewMode::List, Icon::List, "List"),
                        (ViewMode::Grid, Icon::Grid, "Grid"),
                    ] {
                        if w::icon_button(ui, ic, tip, vm == m).clicked() {
                            vm = m;
                            app.settings.write().view_mode = m;
                            app.actions.push(Action::SaveSettings);
                        }
                    }
                });
            });
            ui.add_space(8.0);
            filter_bar(app, ui);
            ui.add_space(8.0);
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
    let pad = 28.0;
    match mode {
        ViewMode::Grid => {
            let card_w = 170.0 * app.settings.read().card_size.clamp(0.7, 1.5);
            let gap = 16.0;
            let avail = ui.available_width() - pad * 2.0;
            let cols = (((avail + gap) / (card_w + gap)).floor() as usize).max(1);
            let cw = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
            let row_h = cw * 1.5 + 50.0 + gap;
            let real_rows = view.len().div_ceil(cols);
            // one extra empty row so the last games can scroll clear of the floating dock
            let rows = real_rows + 1;
            egui::ScrollArea::vertical()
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
            egui::ScrollArea::vertical()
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

fn filter_bar(app: &mut App, ui: &mut Ui) {
    let mut dirty = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        // sort
        egui::ComboBox::from_id_salt("sort")
            .selected_text(format!("Sort: {}", app.sort.label()))
            .width(170.0)
            .show_ui(ui, |ui| {
                for k in SortKey::ALL {
                    if ui.selectable_value(&mut app.sort, k, k.label()).changed() {
                        app.sort_desc = false;
                        dirty = true;
                    }
                }
            });
        let natural_desc = !matches!(app.sort, SortKey::Alpha);
        let shown_desc = natural_desc != app.sort_desc;
        if w::ghost_button(
            ui,
            if shown_desc {
                "Descending"
            } else {
                "Ascending"
            },
            Some(Icon::Chevron),
        )
        .clicked()
        {
            app.sort_desc = !app.sort_desc;
            dirty = true;
        }
        // platform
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
        egui::ComboBox::from_id_salt("plat")
            .selected_text(
                app.filters
                    .platform
                    .map(|p| p.label().to_string())
                    .unwrap_or_else(|| "All platforms".into()),
            )
            .width(160.0)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(app.filters.platform.is_none(), "All platforms")
                    .clicked()
                {
                    app.filters.platform = None;
                    dirty = true;
                }
                for pl in plats {
                    if ui
                        .selectable_label(app.filters.platform == Some(pl), pl.label())
                        .clicked()
                    {
                        app.filters.platform = Some(pl);
                        dirty = true;
                    }
                }
            });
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
