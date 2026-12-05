mod home;
mod settings;

pub(super) use home::page_title;

use std::collections::HashSet;
use std::sync::atomic::Ordering;

use egui::{Align2, Color32, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};

use super::glyphs;
use super::widgets::{
    self, RowOpts, card, chip, h_scroll, named, paint_cover, pill, shelf_header, track_row,
};
use super::{Action, App, LibTab, Page, Selection};
use crate::backend::compact;
use crate::model::{Card, ShelfKind, Target, Track};
use crate::theme::{self, icon};

const CARD: f32 = 180.0;

fn feed_columns(width: f32, square: bool) -> usize {
    let viewport = width + 260.0;
    match square {
        true if viewport < 1260.0 => 4,
        true if viewport < 1580.0 => 5,
        true => 6,
        false if viewport < 1260.0 => 2,
        false if viewport < 1580.0 => 3,
        false => 4,
    }
}

fn feed_tile(ui: &Ui, square: bool) -> f32 {
    let width = ui.available_width();
    let min = if square { 144.0 } else { 270.0 };
    if width < 1024.0 {
        return min;
    }
    let cols = feed_columns(width, square);
    ((width - 20.0 * (cols - 1) as f32) / cols as f32).max(min)
}

pub fn page(app: &mut App, ui: &mut Ui, now: f64) {
    let t = theme::ease_out(((now - app.page_changed) / 0.32) as f32);
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    ui.set_opacity(0.15 + 0.85 * t);
    let page = app.page.clone();
    match &page {
        Page::Settings => {
            settings::settings(app, ui, Some(super::SettingsPane::Appearance));
            return;
        }
        Page::Setting(pane) => {
            settings::settings(app, ui, Some(*pane));
            return;
        }
        _ => {}
    }
    let mut area = egui::ScrollArea::vertical()
        .id_salt(("page", &page))
        .auto_shrink(false);
    ui.spacing_mut().scroll.bar_outer_margin += super::titlebar::edge_inset();
    if let Some(y) = super::dev_var("AVEU_SCROLL").and_then(|v| v.parse::<f32>().ok()) {
        area = area.vertical_scroll_offset(y);
    }
    let out = area.show(ui, |ui| {
        ui.set_max_width((ui.available_width() - 20.0).max(0.0));
        ui.add_space(18.0 * (1.0 - t));
        match &page {
            Page::Home => home::home(app, ui, now),
            Page::New => home::new(app, ui, now),
            Page::Search(q) => home::search(app, ui, q, now),
            Page::Mood {
                browse_id,
                params,
                title,
            } if app.offline_only && browse_id == crate::ytm::PODCASTS => {
                home::offline_podcasts(app, ui, now)
            }
            Page::Mood {
                browse_id,
                params,
                title,
            } => home::mood(app, ui, browse_id, params.as_ref(), title, now),
            Page::Radio => super::radio::page(app, ui, now),
            Page::Album(id) | Page::Playlist(id) => collection(app, ui, id, now),
            Page::Artist(id) => artist(app, ui, id, now),
            Page::Library(tab) => library(app, ui, *tab, now),
            Page::Downloads => downloads(app, ui, now),
            Page::Settings | Page::Setting(_) => unreachable!("settings pages are rendered above"),
            Page::Transfer => super::transfer::page(app, ui, now),
            Page::Jam => super::jam::page(app, ui),
            Page::Replay => replay_page(app, ui),
        }
        ui.add_space(96.0);
    });
    selection_bar(app, ui.ctx(), &page, out.inner_rect);
    if page == Page::Home {
        let remaining =
            out.content_size.y - (out.state.clamped_offset().y + out.inner_rect.height());
        if let Some(h) = &mut app.home {
            if h.loading_more.is_some_and(|t| now - t > 20.0) {
                h.loading_more = None;
            }
            if remaining < 700.0
                && h.loading_more.is_none()
                && let Some(token) = h.continuation.clone()
            {
                h.loading_more = Some(now);
                app.backend.request(crate::backend::Req::HomeMore(token));
            }
        }
    }
}

pub(super) struct Rows {
    current: Option<String>,
    playing: bool,
    accent: Color32,
    now: f64,
}

impl Rows {
    pub(super) fn new(app: &App, now: f64) -> Self {
        Self {
            current: app.current_id().map(str::to_owned),
            playing: app.playing(),
            accent: app.accent_color(),
            now,
        }
    }

    pub(super) fn opts(
        &self,
        liked: &HashSet<String>,
        t: &Track,
        number: Option<usize>,
        show_album: bool,
    ) -> RowOpts {
        RowOpts {
            number,
            show_album,
            current: self.current.as_deref() == Some(t.id.as_str()),
            playing: self.playing,
            accent: self.accent,
            time: self.now,
            liked: liked.contains(&t.id),
            added_by: None,
            pick: false,
            selected: None,
            remove: None,
            local_playlist_id: None,
        }
    }
}

fn placeholder(app: &mut App, ui: &mut Ui, now: f64, rows: usize, card: f32) {
    if app.load_failed {
        ui.add_space(40.0);
        ui.label(RichText::new("Couldn't load this page").color(theme::text_dim()));
        ui.add_space(12.0);
        if pill(ui, "Try again", None, false).clicked() {
            app.refresh();
        }
    } else {
        widgets::skeleton(ui, now, rows, card);
    }
}

enum CircleGlyph {
    Char(char),
    More,
}

fn circle_action(ui: &mut Ui, glyph: CircleGlyph, name: &str, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
    let resp = named(resp, name)
        .on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.15);
    let press = if resp.is_pointer_button_down_on() {
        18.3
    } else {
        19.0
    };
    ui.painter()
        .circle_filled(rect.center(), press, theme::glass(0.10 + 0.09 * h));
    let color = theme::lerp_color(theme::text_dim(), theme::text(), h.max(active as u8 as f32));
    match glyph {
        CircleGlyph::Char(g) => widgets::icon_at(ui, rect.center(), g, 16.0, color),
        CircleGlyph::More => {
            for i in -1..=1 {
                ui.painter()
                    .circle_filled(rect.center() + vec2(i as f32 * 5.2, 0.0), 1.8, color);
            }
        }
    }
    resp
}

fn play_pill(ui: &mut Ui, acts: &mut Vec<Action>, target: &Target, tracks: &[Track]) {
    let active = widgets::active_state(ui, target);
    let (label, glyph) = if active == Some(true) {
        ("Pause", icon::PAUSE)
    } else {
        ("Play", icon::PLAY)
    };
    if pill(ui, label, Some(glyph), true).clicked() {
        if active.is_some() {
            acts.push(Action::TogglePlay);
        } else if !tracks.is_empty() {
            acts.push(Action::Play(tracks.to_vec(), 0));
        }
    }
}

fn card_row(ui: &mut Ui, id: &str, title: &str, cards: &[Card], acts: &mut Vec<Action>) {
    card_row_liked(ui, id, title, cards, &HashSet::new(), acts);
}

fn card_row_liked(
    ui: &mut Ui,
    id: &str,
    title: &str,
    cards: &[Card],
    liked: &HashSet<String>,
    acts: &mut Vec<Action>,
) -> bool {
    if cards.is_empty() {
        return false;
    }
    let (l, r) = shelf_header(ui, title, None, None, true);
    let nudge = r as i32 - l as i32;
    let tile = feed_tile(ui, true);
    h_scroll(ui, id, nudge, cards.len(), tile, 20.0, |ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        for c in cards {
            let is_liked = matches!(&c.target, Target::Song(track) if liked.contains(&track.id));
            card(ui, c, tile, is_liked, acts);
        }
    })
    .1
}

fn editorial_row(
    ui: &mut Ui,
    id: &str,
    title: &str,
    strap: Option<&str>,
    thumb: Option<&str>,
    cards: &[Card],
    liked: &HashSet<String>,
    acts: &mut Vec<Action>,
) -> bool {
    if cards.is_empty() {
        return false;
    }
    let (l, r) = shelf_header(ui, title, strap, thumb, true);
    let nudge = r as i32 - l as i32;
    let tile = feed_tile(ui, false).min(360.0).max(270.0);
    h_scroll(ui, id, nudge, cards.len(), tile, 14.0, |ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for c in cards {
            let is_liked = matches!(&c.target, Target::Song(track) if liked.contains(&track.id));
            if c.round {
                card(ui, c, tile, is_liked, acts);
            } else {
                widgets::wide_card(ui, c, tile, is_liked, acts);
            }
        }
    })
    .1
}

#[allow(clippy::too_many_arguments)]
fn song_grid(
    ui: &mut Ui,
    rows_ctx: &Rows,
    liked: &HashSet<String>,
    acts: &mut Vec<Action>,
    id: &str,
    title: &str,
    strap: Option<&str>,
    tracks: &[Track],
    rows: usize,
) -> bool {
    let (l, r) = shelf_header(ui, title, strap, None, true);
    let nudge = r as i32 - l as i32;
    let col_w = feed_tile(ui, false);
    let mut picked = None;
    let (_, reached_end) = h_scroll(
        ui,
        id,
        nudge,
        tracks.len().div_ceil(rows.max(1)),
        col_w,
        20.0,
        |ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            for (c, col) in tracks.chunks(rows.max(1)).enumerate() {
                ui.allocate_ui(vec2(col_w, rows as f32 * 60.0), |ui| {
                    ui.set_width(col_w);
                    ui.vertical(|ui| {
                        for (i, t) in col.iter().enumerate() {
                            let o = rows_ctx.opts(liked, t, None, false);
                            if track_row(ui, t, &o, acts).clicked() {
                                picked = Some(c * rows + i);
                            }
                        }
                    });
                });
            }
        },
    );
    if let Some(i) = picked {
        acts.push(Action::Radio(tracks[i].clone()));
    }
    reached_end
}

struct ListCtx<'a> {
    sel: &'a mut Selection,
    page: &'a Page,
    own: bool,
    local_playlist_id: Option<&'a str>,
    index_map: Option<&'a [usize]>,
}

#[allow(clippy::too_many_arguments)]
fn list(
    ui: &mut Ui,
    rows: &Rows,
    liked: &HashSet<String>,
    tracks: &[Track],
    show_album: bool,
    number: impl Fn(usize, &Track) -> Option<usize>,
    cx: ListCtx,
    acts: &mut Vec<Action>,
) {
    let ListCtx {
        sel,
        page,
        own,
        local_playlist_id,
        index_map,
    } = cx;
    let selecting = sel.on(page);
    let mods = ui.input(|i| i.modifiers);
    let count = index_map.map_or(tracks.len(), <[usize]>::len);
    widgets::visible_rows(ui, count, |ui, i| {
        let index = index_map.and_then(|map| map.get(i)).copied().unwrap_or(i);
        let Some(t) = tracks.get(index) else { return };
        let o = RowOpts {
            selected: selecting.then(|| sel.rows.contains(&index)),
            remove: own.then_some(index),
            local_playlist_id: local_playlist_id.map(str::to_owned),
            ..rows.opts(liked, t, number(i, t), show_album)
        };
        if track_row(ui, t, &o, acts).clicked() {
            if selecting || mods.command || mods.shift {
                sel.pick(page, index, mods.shift);
            } else {
                acts.push(Action::Play(tracks.to_vec(), index));
            }
        }
    });
}

fn select_pill(ui: &mut Ui, sel: &mut Selection, page: &Page) {
    let on = sel.on(page);
    if pill(
        ui,
        if on { "Done" } else { "Select" },
        Some(icon::LIST_CHECKS),
        false,
    )
    .clicked()
    {
        if on { sel.clear() } else { sel.start(page) }
    }
}

fn selectable<'a>(app: &'a App, page: &Page) -> Option<(std::borrow::Cow<'a, [Track]>, bool)> {
    match page {
        Page::Album(id) | Page::Playlist(id) => app.opened(id).map(|o| &o.c).map(|c| {
            (
                std::borrow::Cow::Borrowed(c.tracks.as_slice()),
                (app.logged_in || app.local_playlist(id).is_some()) && c.owned && !c.is_album,
            )
        }),
        Page::Library(LibTab::Overview | LibTab::Songs) => Some((library_liked_tracks(app).into(), false)),
        Page::Library(LibTab::LocalMusic) => app.local_music.as_deref().map(|tracks| (tracks.into(), false)),
        Page::Library(LibTab::History) => app.history.as_deref().map(|tracks| (tracks.into(), false)),
        Page::Library(LibTab::Uploads) => app.uploads.as_deref().map(|tracks| (tracks.into(), false)),
        _ => None,
    }
}

fn selection_bar(app: &mut App, ctx: &egui::Context, page: &Page, area: Rect) {
    if !app.selection.on(page) {
        return;
    }
    let Some((tracks, own)) = selectable(app, page) else {
        return;
    };
    let n = tracks.len();
    let picked: Vec<Track> = app
        .selection
        .rows
        .iter()
        .filter_map(|&i| tracks.get(i).cloned())
        .collect();
    let all = !picked.is_empty() && picked.len() == n;
    let all_liked = !picked.is_empty() && picked.iter().all(|t| app.liked.contains(&t.id));
    let wide = area.width() > 820.0;
    let button = |ui: &mut Ui, label: &str, glyph: char, primary: bool| {
        if wide {
            pill(ui, label, Some(glyph), primary)
        } else {
            widgets::icon_button(ui, glyph, 18.0, label, false)
        }
    };
    let mut acts = Vec::new();
    let mut toggle_all = false;
    let mut done = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::unique("selection-bar"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(area.center().x, area.bottom() - 18.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::menu_fill())
                .corner_radius(14)
                .inner_margin(egui::Margin {
                    left: 20,
                    right: 10,
                    top: 8,
                    bottom: 8,
                })
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: theme::shade(0.45),
                })
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let count = if picked.is_empty() {
                            "Select songs".to_owned()
                        } else {
                            format!("{} selected", picked.len())
                        };
                        ui.label(
                            RichText::new(count)
                                .font(theme::semibold(14.0))
                                .color(theme::text()),
                        );
                        ui.add_space(10.0);
                        if !picked.is_empty() {
                            if button(ui, "Add to playlist", icon::LIST_PLUS, true).clicked() {
                                acts.push(Action::AddToPlaylist(picked.clone()));
                            }
                            if own
                                && button(ui, "Remove from playlist", icon::LIST_MINUS, false)
                                    .clicked()
                            {
                                acts.push(Action::RemoveFromPlaylist(
                                    app.selection.rows.iter().copied().collect(),
                                ));
                            }
                            if button(
                                ui,
                                if all_liked { "Remove like" } else { "Like" },
                                icon::HEART,
                                false,
                            )
                            .clicked()
                            {
                                acts.push(Action::LikeMany(picked.clone(), !all_liked));
                            }
                            if button(ui, "Add to queue", icon::LIST_MUSIC, false).clicked() {
                                acts.extend(picked.iter().cloned().map(Action::Enqueue));
                            }
                        }
                        toggle_all = button(
                            ui,
                            if all { "Select none" } else { "Select all" },
                            icon::LIST_CHECKS,
                            false,
                        )
                        .clicked();
                        done |= widgets::icon_button(ui, icon::X, 18.0, "Done selecting", false)
                            .clicked();
                    });
                });
        });
    if toggle_all {
        let page = page.clone();
        app.selection.start(&page);
        if !all {
            app.selection.rows = (0..n).collect();
        }
    }
    if done || !acts.is_empty() {
        app.selection.clear();
    }
    app.actions.extend(acts);
}

fn collection(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    if app.opened(id).is_none() {
        placeholder(app, ui, now, 1, 232.0);
        return;
    }
    let rows = Rows::new(app, now);
    let (release, artist) = match app.opened(id) {
        Some(o) => (
            o.c.title.clone(),
            o.c.artists
                .first()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| o.c.byline()),
        ),
        None => (String::new(), String::new()),
    };
    let px = (232.0 * ui.ctx().pixels_per_point()).round().max(256.0) as u32;
    let sprite = app.album_canvas(ui.ctx(), &release, &artist, px);
    let local_playlist = app.local_playlist(id).is_some();
    let downloaded = crate::downloads::original_collection_id(id).is_some();
    let Some(o) = app.lists.get(id) else { return };
    let (c, more) = (&o.c, app.receiving(id));
    let (account, profile) = app.library_scope();
    let acts = &mut app.actions;
    let tracks = &c.tracks;
    let is_album = c.is_album;
    let filter_on = app.coll_search.as_ref().is_some_and(|(fid, _)| fid == id);
    let selecting = app.selection.on(&app.page);
    let mut toggle_search = false;
    let mut start_select = false;
    let mut stop_select = false;
    ui.add_space(18.0);
    ui.horizontal_top(|ui| {
        let (img, _) = ui.allocate_exact_size(Vec2::splat(232.0), Sense::hover());
        widgets::soft_shadow(ui, img, 10.0, 40.0, 0.5);
        paint_cover(ui, img, &c.thumbs, theme::card_radius() + 2.0, 1.0);
        if let Some(s) = &sprite {
            widgets::paint_motion(ui, img, theme::card_radius() + 2.0, s);
        }
        ui.add_space(26.0);
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width().min(760.0));
            ui.add_space(24.0);
            ui.label(
                RichText::new(if is_album { "ALBUM" } else { "PLAYLIST" })
                    .font(theme::semibold(12.0))
                    .color(theme::text_dim()),
            );
            ui.label(
                RichText::new(&c.title)
                    .font(theme::bold(40.0))
                    .color(theme::text()),
            );
            ui.add_space(2.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
            widgets::linked_text(
                ui,
                r.min,
                &c.byline(),
                &c.artists,
                theme::regular(15.0),
                theme::text_dim(),
                r.width(),
                acts,
            );
            let total: u32 = tracks.iter().filter_map(|t| t.duration).sum();
            if total > 0 {
                ui.label(
                    RichText::new(format!("{} songs • {} min", tracks.len(), total / 60))
                        .font(theme::regular(13.5))
                        .color(theme::text_faint()),
                );
            }
            if let Some(d) = c.description.as_deref().filter(|d| !d.trim().is_empty()) {
                ui.add_space(6.0);
                let g = widgets::galley_wrapped(
                    ui,
                    d.trim(),
                    theme::regular(13.5),
                    theme::text_dim(),
                    ui.available_width(),
                    2,
                );
                ui.label(g);
            }
            ui.add_space(16.0);
            let target = if is_album {
                Target::Album(id.to_owned())
            } else {
                Target::Playlist(id.to_owned())
            };
            let auto = matches!(id, "LM" | "SE");
            let remote_saved = app.library.as_ref().is_some_and(|l| {
                let cards = if is_album { &l.albums } else { &l.playlists };
                cards.iter().any(|card| card.target == target)
            });
            let saved = app
                .local_library
                .collection_saved(id, account.as_deref(), profile.as_deref())
                .unwrap_or(remote_saved);
            let save_id = if downloaded {
                None
            } else if is_album {
                c.save_id.clone()
            } else {
                (!c.owned).then(|| id.to_owned())
            };
            let owned = !is_album && c.owned;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
                play_pill(ui, acts, &target, tracks);
                if circle_action(ui, CircleGlyph::Char(icon::SHUFFLE), "Shuffle", false).clicked()
                    && !tracks.is_empty()
                {
                    let mut t = tracks.clone();
                    super::shuffle(&mut t);
                    acts.push(Action::Play(t, 0));
                }
                if !downloaded && !tracks.is_empty()
                    && circle_action(ui, CircleGlyph::Char(icon::DOWNLOAD), "Download", false)
                        .clicked()
                {
                    let targets = if local_playlist {
                        tracks.iter().cloned().map(Target::Song).collect()
                    } else {
                        vec![target.clone()]
                    };
                    acts.push(Action::DownloadAll(c.title.clone(), targets));
                }
                if circle_action(
                    ui,
                    CircleGlyph::Char(icon::SEARCH),
                    "Search in this list",
                    filter_on,
                )
                .clicked()
                {
                    toggle_search = true;
                }
                let more = circle_action(ui, CircleGlyph::More, "More", false);
                egui::Popup::menu(&more).show(|ui| {
                    ui.set_width(226.0);
                    ui.add_space(3.0);
                    if let Some(first) = tracks.first()
                        && widgets::menu_action(ui, Some(icon::RADIO), "Start radio")
                    {
                        acts.push(Action::Radio(first.clone()));
                    }
                    if let Some(save_id) = save_id.clone()
                        && widgets::menu_action(
                            ui,
                            Some(icon::LIBRARY),
                            if saved {
                                "Remove from library"
                            } else {
                                "Save to library"
                            },
                        )
                    {
                        acts.push(Action::SaveCollection(save_id, !saved));
                    }
                    if (app.logged_in || local_playlist) && !auto && !tracks.is_empty() {
                        if widgets::menu_action(
                            ui,
                            Some(icon::LIST_CHECKS),
                            if selecting {
                                "Done selecting"
                            } else {
                                "Select"
                            },
                        ) {
                            if selecting {
                                stop_select = true
                            } else {
                                start_select = true
                            }
                        }
                    }
                    if app.logged_in && !auto && (save_id.is_some() || owned) {
                        ui.separator();
                    }
                    if owned {
                        if widgets::menu_action(ui, Some(icon::MUSIC), "Edit playlist") {
                            acts.push(Action::EditPlaylist);
                        }
                        if !local_playlist
                            && widgets::menu_action(ui, Some(icon::USERS), "Collaborate")
                        {
                            acts.push(Action::Collaborate);
                        }
                        if widgets::menu_action(ui, Some(icon::TRASH_2), "Delete playlist") {
                            acts.push(Action::DeletePlaylist);
                        }
                    }
                    if app.logged_in && !auto && !owned && save_id.is_none() {
                        ui.separator();
                    }
                    if widgets::menu_action(ui, Some(icon::LINK), "Share") {
                        acts.push(Action::Share(target.clone()));
                    }
                    ui.add_space(3.0);
                });
            });
            if toggle_search {
                let closing = app.coll_search.as_ref().is_some_and(|(fid, _)| fid == id);
                app.coll_search = (!closing).then(|| (id.to_owned(), String::new()));
            }
            if start_select {
                app.selection.start(&app.page);
            }
            if stop_select {
                app.selection.clear();
            }
        });
    });
    let mut dismiss_search = false;
    if let Some((fid, query)) = &mut app.coll_search
        && fid == id
    {
        ui.add_space(14.0);
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 40.0), Sense::hover());
        ui.painter().rect_filled(rect, 20.0, theme::glass(0.09));
        widgets::icon_at(
            ui,
            pos2(rect.left() + 20.0, rect.center().y),
            icon::SEARCH,
            16.0,
            theme::text_dim(),
        );
        let clearable = !query.is_empty();
        let inner = Rect::from_min_max(
            pos2(rect.left() + 40.0, rect.top() + 4.0),
            pos2(
                rect.right() - if clearable { 40.0 } else { 16.0 },
                rect.bottom() - 4.0,
            ),
        );
        let edit = ui.put(
            inner,
            egui::TextEdit::singleline(query)
                .hint_text(egui::RichText::new("Search in this list").color(theme::text_faint()))
                .font(theme::regular(14.0))
                .align(egui::Align2::LEFT_CENTER)
                .frame(egui::Frame::NONE)
                .desired_width(inner.width()),
        );
        if toggle_search {
            edit.request_focus();
        } else if !edit.has_focus() && query.is_empty() {
            dismiss_search = true;
        }
        if clearable {
            let x = Rect::from_center_size(
                pos2(rect.right() - 20.0, rect.center().y),
                Vec2::splat(26.0),
            );
            let resp = named(
                ui.interact(x, ui.scope_id().with("coll-clear"), Sense::click()),
                "Clear search",
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
            widgets::icon_at(ui, x.center(), icon::X, 14.0, theme::text_dim());
            if resp.clicked() {
                query.clear();
            }
        }
        ui.add_space(18.0);
    } else {
        ui.add_space(26.0);
    }
    if dismiss_search {
        app.coll_search = None;
    }
    let needle = app
        .coll_search
        .as_ref()
        .filter(|(fid, _)| fid == id)
        .map(|(_, q)| q.trim().to_lowercase())
        .unwrap_or_default();
    let indices = filtered_track_indices(tracks, &needle);
    let number = |i: usize, t: &Track| is_album.then(|| t.track_nr.map_or(i + 1, |n| n as usize));
    let own = (app.logged_in || local_playlist) && c.owned && !is_album;
    list(
        ui,
        &rows,
        &app.liked,
        tracks,
        !is_album,
        number,
        ListCtx {
            sel: &mut app.selection,
            page: &app.page,
            own,
            local_playlist_id: local_playlist.then_some(id),
            index_map: Some(&indices),
        },
        acts,
    );
    if more {
        widgets::skeleton_rows(ui, now, 3);
    }
}

fn wordmark(ui: &Ui, base: egui::Pos2, logo: &crate::apple::LogoSrc, max_w: f32) -> bool {
    let aspect = logo.w.max(1) as f32 / logo.h.max(1) as f32;
    let mut size = vec2(72.0 * aspect, 72.0);
    if size.x > max_w {
        size = vec2(max_w, max_w / aspect);
    }
    let url = logo.at_height((size.y * 2.0) as u32);
    let ready = matches!(
        egui::Image::new(url.as_str()).load_for_size(ui.ctx(), size),
        Ok(egui::load::TexturePoll::Ready { .. })
    );
    if ready {
        let rect = Rect::from_min_size(pos2(base.x, base.y - 40.0 - size.y), size);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        widgets::paint_remote(ui, &url, rect, 0.0, uv, Color32::WHITE);
    }
    ready
}

fn artist(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    if app.artist.as_ref().is_none_or(|a| a.id != id) {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    let rows = Rows::new(app, now);
    let accent = app.accent_color();
    let apple = app.apple_artists.get(id).and_then(|o| o.clone());
    let name = apple.as_ref().map(|x| x.name.clone()).unwrap_or_else(|| {
        app.artist
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default()
    });
    if apple.is_none() {
        let key = format!("artist:{id}");
        let cooling = app
            .apple_missed
            .get(&key)
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(120));
        if !cooling && app.apple_waiting.insert(key) {
            app.backend.request(crate::backend::Req::AppleArtist {
                id: id.to_owned(),
                name: name.clone(),
            });
        }
    }
    let signature = app.signature_texture(ui.ctx(), &name);
    let Some(a) = &app.artist else { return };
    let (account, profile) = app.library_scope();
    let local_followed =
        app.local_library
            .artist_followed(id, account.as_deref(), profile.as_deref());
    let can_follow = app.logged_in || app.library_writes_deferred();
    let acts = &mut app.actions;
    let top = &a.top;
    let w = ui.available_width();
    let hero_h = (w * 0.34).clamp(240.0, 380.0);
    let (hero, _) = ui.allocate_exact_size(vec2(w, hero_h), Sense::hover());
    if let Some(t) = a.banner.iter().max_by_key(|t| t.width) {
        let img_ratio = if t.height > 0 {
            t.width as f32 / t.height as f32
        } else {
            16.0 / 9.0
        };
        let vis_h = (img_ratio / (w / hero_h)).min(1.0);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, vis_h));
        ui.painter().rect_filled(hero, 14.0, theme::glass(0.07));
        widgets::paint_remote(ui, &t.url, hero, 14.0, uv, Color32::WHITE);
    } else {
        ui.painter()
            .rect_filled(hero, 14.0, theme::with_alpha(accent, 0.25));
    }
    super::shell::vgradient(
        ui.painter(),
        Rect::from_min_max(pos2(hero.left(), hero.center().y - 40.0), hero.max),
        Color32::TRANSPARENT,
        theme::shade(0.85),
    );
    let base = hero.left_bottom() + vec2(28.0, -30.0);
    let drawn = apple
        .as_ref()
        .and_then(|x| x.logo.as_ref())
        .is_some_and(|logo| wordmark(ui, base, logo, w * 0.62));
    if !drawn {
        match &signature {
            Some(tex) => {
                let tex_size = tex.size_vec2();
                let aspect = tex_size.x / tex_size.y.max(1.0);
                let mut size = vec2(96.0 * aspect, 96.0);
                let max_w = (w * 0.42).min(340.0);
                if size.x > max_w {
                    size = vec2(max_w, max_w / aspect);
                }
                let rect = Rect::from_min_size(pos2(base.x, base.y - 40.0 - size.y), size);
                ui.painter().text(
                    pos2(base.x, rect.top() - 8.0),
                    Align2::LEFT_BOTTOM,
                    format!("Signed by {name}"),
                    theme::regular(12.0),
                    Color32::from_white_alpha(199),
                );
                let tex = egui::load::SizedTexture::from_handle(tex);
                egui::Image::from_texture(tex)
                    .uv(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))
                    .paint_at(ui, rect);
            }
            None => {
                ui.painter().text(
                    base - vec2(0.0, 44.0),
                    Align2::LEFT_BOTTOM,
                    &name,
                    theme::bold(58.0),
                    Color32::WHITE,
                );
            }
        }
    }
    if let Some(s) = a.subscribers {
        ui.painter().text(
            base - vec2(0.0, 18.0),
            Align2::LEFT_BOTTOM,
            format!("{} subscribers", compact(s)),
            theme::regular(14.0),
            theme::text_dim(),
        );
    }
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        play_pill(ui, acts, &Target::Artist(id.to_owned()), top);
        if pill(ui, "Shuffle", Some(icon::SHUFFLE), false).clicked() && !top.is_empty() {
            let mut t = top.clone();
            super::shuffle(&mut t);
            acts.push(Action::Play(t, 0));
        }
        if let Some(first) = top.first()
            && pill(ui, "Radio", Some(icon::RADIO), false).clicked()
        {
            acts.push(Action::Radio(first.clone()));
        }
        let channel_id = a
            .subscription
            .as_ref()
            .map(|subscription| subscription.channel_id.clone())
            .or_else(|| id.starts_with("UC").then(|| id.to_owned()));
        if can_follow && let Some(channel_id) = channel_id {
            let followed = local_followed
                .or_else(|| {
                    a.subscription
                        .as_ref()
                        .map(|subscription| subscription.subscribed)
                })
                .unwrap_or(false);
            if pill(
                ui,
                if followed { "Following" } else { "Follow" },
                Some(icon::USERS),
                followed,
            )
            .clicked()
            {
                acts.push(Action::FollowArtist {
                    browse_id: id.to_owned(),
                    channel_id,
                    card: Card {
                        title: a.name.clone(),
                        subtitle: a
                            .subscribers
                            .map(|count| format!("{} subscribers", compact(count)))
                            .unwrap_or_default(),
                        thumbs: a.banner.clone(),
                        target: Target::Artist(id.to_owned()),
                        round: true,
                        links: vec![crate::model::Link {
                            name: a.name.clone(),
                            id: Some(id.to_owned()),
                        }],
                    },
                    followed: !followed,
                });
            }
        }
        let mut releases: Vec<Target> = a
            .albums
            .iter()
            .map(|c| c.target.clone())
            .filter(|t| matches!(t, Target::Album(_)))
            .collect();
        if releases.is_empty() {
            releases.extend(a.top_playlist.clone().map(Target::Playlist));
        }
        if !releases.is_empty() && pill(ui, "Download", Some(icon::DOWNLOAD), false).clicked() {
            acts.push(Action::DownloadAll(a.name.clone(), releases));
        }
    });
    if !top.is_empty() {
        ui.add_space(26.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Top songs")
                    .font(theme::bold(24.0))
                    .color(theme::text()),
            );
            if let Some(pl) = &a.top_playlist {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, "Show all", None, false).clicked() {
                        acts.push(Action::Open(Target::Playlist(pl.clone())));
                    }
                });
            }
        });
        ui.add_space(12.0);
        for (i, t) in top.iter().enumerate().take(5) {
            let o = rows.opts(&app.liked, t, None, true);
            if track_row(ui, t, &o, acts).clicked() {
                acts.push(Action::Play(top.clone(), i));
            }
        }
    }
    card_row(ui, "a-albums", "Albums & singles", &a.albums, acts);
    card_row(ui, "a-pl", "Featured on", &a.playlists, acts);
    card_row(ui, "a-sim", "Fans might also like", &a.similar, acts);
    if let Some(d) = a.description.as_deref().filter(|d| !d.trim().is_empty()) {
        shelf_header(ui, "About", None, None, false);
        let full = ui.available_width().min(820.0);
        let beside = drawn.then_some(signature.as_ref()).flatten();
        if let Some(tex) = beside {
            ui.horizontal_top(|ui| {
                let sig_w = (full * 0.28).clamp(120.0, 210.0);
                let text_w = (full - sig_w - 32.0).max(220.0);
                let g = widgets::galley_wrapped(
                    ui,
                    d.trim(),
                    theme::regular(14.5),
                    theme::text_dim(),
                    text_w,
                    8,
                );
                ui.label(g);
                ui.add_space(32.0);
                let tex_size = tex.size_vec2();
                let aspect = tex_size.x / tex_size.y.max(1.0);
                let mut size = vec2(sig_w, sig_w / aspect);
                if size.y > 140.0 {
                    size = vec2(140.0 * aspect, 140.0);
                }
                let (rect, _) = ui.allocate_exact_size(vec2(size.x, size.y + 22.0), Sense::hover());
                ui.painter().text(
                    rect.left_top(),
                    Align2::LEFT_TOP,
                    format!("Signed by {name}"),
                    theme::regular(12.0),
                    Color32::from_white_alpha(199),
                );
                let img = Rect::from_min_size(pos2(rect.left(), rect.top() + 22.0), size);
                let tex = egui::load::SizedTexture::from_handle(tex);
                egui::Image::from_texture(tex)
                    .uv(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))
                    .paint_at(ui, img);
            });
        } else {
            let g = widgets::galley_wrapped(
                ui,
                d.trim(),
                theme::regular(14.5),
                theme::text_dim(),
                full,
                8,
            );
            ui.label(g);
        }
    }
}

const LIBRARY_PREVIEW_CARDS: usize = 5;
const LIBRARY_CARD_WIDTH: f32 = 150.0;
const LIBRARY_CARD_GAP: f32 = 16.0;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum LibrarySort {
    #[default]
    Default,
    TitleAsc,
    TitleDesc,
}

impl LibrarySort {
    pub(super) fn from_storage(value: Option<&str>) -> Self {
        match value {
            Some("title-asc") => Self::TitleAsc,
            Some("title-desc") => Self::TitleDesc,
            _ => Self::Default,
        }
    }

    pub(super) fn storage_key(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::TitleAsc => "title-asc",
            Self::TitleDesc => "title-desc",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::TitleAsc => "Title A–Z",
            Self::TitleDesc => "Title Z–A",
        }
    }

    fn apply(self, cards: &mut [Card]) {
        match self {
            Self::Default => {}
            Self::TitleAsc => cards.sort_by_cached_key(|card| card.title.to_lowercase()),
            Self::TitleDesc => {
                cards.sort_by_cached_key(|card| std::cmp::Reverse(card.title.to_lowercase()))
            }
        }
    }
}

fn library_title(tab: LibTab) -> &'static str {
    match tab {
        LibTab::Overview => "Library",
        LibTab::OnDevice => "On this device",
        LibTab::LocalMusic => "Local Music",
        LibTab::Playlists => "Playlists",
        LibTab::Songs => "Liked songs",
        LibTab::Albums => "Albums",
        LibTab::Artists => "Artists",
        LibTab::History => "Listening history",
        LibTab::Uploads => "Uploads",
    }
}

fn library_search_field(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let clear = !app.library_search.is_empty();
        let width = (ui.available_width() - if clear { 76.0 } else { 0.0 }).clamp(80.0, 400.0);
        ui.add_sized(
            vec2(width, 35.0),
            egui::TextEdit::singleline(&mut app.library_search)
                .hint_text("Search your library")
                .margin(vec2(12.0, 8.0)),
        );
        if clear && pill(ui, "Clear", Some(icon::X), false).clicked() {
            app.library_search.clear();
        }
    });
}

fn library_folder(app: &mut App, ui: &mut Ui, title: &str, icon: glyphs::Glyph, page: Page) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    let response = named(response, title).on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 8.0, theme::glass(0.08));
    }
    let y = rect.center().y;
    glyphs::draw(ui, pos2(rect.left() + 18.0, y), 22.0, icon, theme::text());
    ui.painter().text(
        pos2(rect.left() + 44.0, y),
        Align2::LEFT_CENTER,
        title,
        theme::semibold(15.0),
        theme::text(),
    );
    widgets::icon_at(
        ui,
        pos2(rect.right() - 15.0, y),
        icon::CHEVRON_RIGHT,
        16.0,
        theme::text_dim(),
    );
    ui.painter().hline(
        rect.left() + 44.0..=rect.right() - 10.0,
        rect.bottom(),
        egui::Stroke::new(1.0, theme::glass(0.09)),
    );
    if response.clicked() {
        app.go(page);
    }
}

fn library_cards(app: &App, tab: LibTab) -> Vec<Card> {
    let (account, profile) = app.library_scope();
    let account = account.as_deref();
    let profile = profile.as_deref();
    let lib = app.library.as_ref();
    match tab {
        LibTab::OnDevice => {
            let mut cards = app.downloaded_library_cards.clone();
            cards.extend(app.local_playlist_cards(true));
            cards
        }
        LibTab::Playlists => {
            let mut cards = app.local_playlist_cards(false);
            let saved = app.local_library.saved_collections(
                lib.map(|lib| lib.playlists.as_slice()).unwrap_or_default(),
                false,
                account,
                profile,
            );
            let synced: HashSet<_> = app
                .local_library
                .playlists
                .iter()
                .filter_map(|playlist| playlist.remote_id.as_deref())
                .collect();
            let mut seen: HashSet<_> = cards
                .iter()
                .filter_map(|card| match &card.target {
                    Target::Playlist(id) => Some(id.clone()),
                    _ => None,
                })
                .collect();
            cards.extend(saved.into_iter().filter(|card| match &card.target {
                Target::Playlist(id) => {
                    id != super::LIKED_MUSIC
                        && !synced.contains(id.as_str())
                        && seen.insert(id.clone())
                }
                _ => true,
            }));
            cards
        }
        LibTab::Albums => app.local_library.saved_collections(
            lib.map(|lib| lib.albums.as_slice()).unwrap_or_default(),
            true,
            account,
            profile,
        ),
        LibTab::Artists => app.local_library.followed_artists(
            lib.map(|lib| lib.artists.as_slice()).unwrap_or_default(),
            account,
            profile,
        ),
        _ => Vec::new(),
    }
}

fn library_tile(ui: &mut Ui, width: f32, title: &str, subtitle: &str, icon: char) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, width + 58.0), Sense::click());
    let response = named(response, title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let art = Rect::from_min_size(rect.min, Vec2::splat(width));
    let fill = if response.hovered() || response.has_focus() {
        0.14
    } else {
        0.08
    };
    ui.painter()
        .rect_filled(art, theme::card_radius(), theme::glass(fill));
    widgets::icon_at(ui, art.center(), icon, 35.0, theme::text_dim());
    widgets::text_at(
        ui,
        pos2(rect.left(), art.bottom() + 10.0),
        title,
        theme::semibold(14.5),
        theme::text(),
        width,
    );
    widgets::text_at(
        ui,
        pos2(rect.left(), art.bottom() + 32.0),
        subtitle,
        theme::regular(13.0),
        theme::text_dim(),
        width,
    );
    response.clicked()
}

fn playlist_tiles(app: &mut App, ui: &mut Ui, width: f32) {
    let local = app.library_writes_deferred() || !app.logged_in;
    if library_tile(
        ui,
        width,
        "New playlist",
        if local {
            "On this device"
        } else {
            "YouTube Music"
        },
        icon::LIST_PLUS,
    ) {
        app.actions.push(Action::NewPlaylist(Vec::new()));
    }
    if app.logged_in
        && !app.offline_only
        && library_tile(
            ui,
            width,
            "Import Spotify",
            "Transfer a playlist",
            icon::DOWNLOAD,
        )
    {
        app.go(Page::Transfer);
    }
}

fn library_shelf(app: &mut App, ui: &mut Ui, tab: LibTab, cards: &[Card], show_tiles: bool) {
    let playlists = tab == LibTab::Playlists && show_tiles;
    let controls = if playlists {
        2 + usize::from(app.logged_in && !app.offline_only)
    } else {
        0
    };
    let preview = &cards[..cards.len().min(LIBRARY_PREVIEW_CARDS - controls)];
    let count = preview.len() + controls;
    if count == 0 {
        return;
    }

    let title = library_title(tab);
    let has_arrows = count as f32 * (LIBRARY_CARD_WIDTH + LIBRARY_CARD_GAP) - LIBRARY_CARD_GAP
        > ui.available_width();
    let mut nudge = 0;
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .font(theme::bold(21.0))
                .color(theme::text()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if has_arrows {
                if widgets::icon_button(
                    ui,
                    icon::CHEVRON_RIGHT,
                    17.0,
                    &format!("Scroll {title} right"),
                    false,
                )
                .clicked()
                {
                    nudge += 1;
                }
                if widgets::icon_button(
                    ui,
                    icon::CHEVRON_LEFT,
                    17.0,
                    &format!("Scroll {title} left"),
                    false,
                )
                .clicked()
                {
                    nudge -= 1;
                }
            }
            if cards.len() > preview.len()
                && pill(ui, &format!("Show all {title}"), None, false).clicked()
            {
                app.go(Page::Library(tab));
            }
        });
    });
    ui.add_space(8.0);
    h_scroll(
        ui,
        title,
        nudge,
        count,
        LIBRARY_CARD_WIDTH,
        LIBRARY_CARD_GAP,
        |ui| {
            ui.spacing_mut().item_spacing.x = LIBRARY_CARD_GAP;
            if playlists
                && library_tile(
                    ui,
                    LIBRARY_CARD_WIDTH,
                    "Liked songs",
                    "Songs you’ve liked",
                    icon::MUSIC,
                )
            {
                app.go(Page::Library(LibTab::Songs));
            }
            for card_data in preview {
                card(ui, card_data, LIBRARY_CARD_WIDTH, false, &mut app.actions);
            }
            if playlists {
                playlist_tiles(app, ui, LIBRARY_CARD_WIDTH);
            }
        },
    );
}

fn library_overview(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, "Library");
    let replay = app
        .replay_stats
        .summary(super::replay::ReplayPeriod::AllTime);
    if !replay.is_empty() {
        replay_entry(app, ui, &replay);
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(10.0);
    library_folder(app, ui, "Downloads", glyphs::DOWNLOAD, Page::Downloads);
    library_folder(
        app,
        ui,
        "Local Music",
        glyphs::LIBRARY,
        Page::Library(LibTab::LocalMusic),
    );
    if app.logged_in && !app.offline_only {
        library_folder(
            app,
            ui,
            "Listening history",
            glyphs::HISTORY,
            Page::Library(LibTab::History),
        );
        library_folder(
            app,
            ui,
            "Uploads",
            glyphs::MUSIC_NOTE,
            Page::Library(LibTab::Uploads),
        );
    }
    if replay.is_empty() {
        library_folder(app, ui, "Replay", glyphs::SPARKLES, Page::Replay);
    }
    ui.add_space(16.0);
    library_search_field(app, ui);
    let needle = app.library_search.trim().to_lowercase();

    let mut found = false;
    for tab in [
        LibTab::OnDevice,
        LibTab::Playlists,
        LibTab::Albums,
        LibTab::Artists,
    ] {
        let cards = filtered_cards(&library_cards(app, tab), &needle);
        found |= !cards.is_empty();
        library_shelf(app, ui, tab, &cards, needle.is_empty());
    }
    if !needle.is_empty() {
        let liked = library_liked_tracks(app);
        let indices = filtered_track_indices(&liked, &needle);
        if !indices.is_empty() {
            let rows = Rows::new(app, now);
            ui.add_space(18.0);
            ui.label(
                RichText::new("Liked songs")
                    .font(theme::bold(21.0))
                    .color(theme::text()),
            );
            list(
                ui,
                &rows,
                &app.liked,
                &liked,
                true,
                |_, _| None,
                ListCtx {
                    sel: &mut app.selection,
                    page: &app.page,
                    own: false,
                    local_playlist_id: None,
                    index_map: Some(&indices),
                },
                &mut app.actions,
            );
        } else if !found {
            ui.add_space(14.0);
            ui.label(RichText::new("No matches in your library.").color(theme::text_dim()));
        }
    }
    if app.loading && app.library.is_none() && app.logged_in && !app.offline_only {
        placeholder(app, ui, now, 1, LIBRARY_CARD_WIDTH);
    }
}

fn library_liked_tracks(app: &App) -> Vec<Track> {
    let remote = app
        .lists
        .get(super::LIKED_MUSIC)
        .map(|opened| opened.c.tracks.as_slice())
        .unwrap_or_default();
    let (account, profile) = app.library_scope();
    app.local_library
        .liked_tracks(remote, account.as_deref(), profile.as_deref())
}

fn library_grid(app: &mut App, ui: &mut Ui, tab: LibTab, needle: &str, now: f64) {
    let mut cards = filtered_cards(&library_cards(app, tab), needle);
    let playlists = tab == LibTab::Playlists && needle.is_empty();
    if cards.is_empty() && !playlists {
        if app.loading && app.library.is_none() && tab != LibTab::OnDevice {
            placeholder(app, ui, now, 1, LIBRARY_CARD_WIDTH);
        } else {
            let text = if needle.is_empty() {
                "Nothing saved here yet."
            } else {
                "No matching collections."
            };
            ui.label(RichText::new(text).color(theme::text_dim()));
        }
        return;
    }

    egui::ComboBox::from_label("Sort")
        .selected_text(app.library_sort.label())
        .show_ui(ui, |ui| {
            for option in [
                LibrarySort::Default,
                LibrarySort::TitleAsc,
                LibrarySort::TitleDesc,
            ] {
                ui.selectable_value(&mut app.library_sort, option, option.label());
            }
        });
    app.library_sort.apply(&mut cards);
    ui.add_space(14.0);
    let available = ui.available_width();
    let columns = ((available + LIBRARY_CARD_GAP) / (LIBRARY_CARD_WIDTH + LIBRARY_CARD_GAP))
        .floor()
        .max(1.0);
    let width = (((available + LIBRARY_CARD_GAP) / columns) - LIBRARY_CARD_GAP).min(240.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(LIBRARY_CARD_GAP, 20.0);
        if playlists {
            if library_tile(ui, width, "Liked songs", "Songs you’ve liked", icon::MUSIC) {
                app.go(Page::Library(LibTab::Songs));
            }
            playlist_tiles(app, ui, width);
        }
        for card_data in &cards {
            card(ui, card_data, width, false, &mut app.actions);
        }
    });
}

fn library(app: &mut App, ui: &mut Ui, tab: LibTab, now: f64) {
    if tab == LibTab::Overview {
        library_overview(app, ui, now);
        return;
    }

    if pill(ui, "Library", Some(icon::CHEVRON_LEFT), false).clicked() {
        if matches!(app.back.last(), Some(Page::Library(LibTab::Overview))) {
            app.nav_back();
        } else {
            app.go(Page::Library(LibTab::Overview));
        }
        return;
    }
    page_title(ui, library_title(tab));
    library_search_field(app, ui);
    let needle = app.library_search.trim().to_lowercase();
    ui.add_space(14.0);
    let rows = Rows::new(app, now);
    let plain = |_: usize, _: &Track| None;
    match tab {
        LibTab::History => {
            if !app.logged_in {
                ui.label(
                    RichText::new("Sign in to see listening history.").color(theme::text_dim()),
                );
                return;
            }
            if app.history.is_none() {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            let Some(h) = &app.history else { return };
            let indices = filtered_track_indices(h, &needle);
            if !needle.is_empty() && indices.is_empty() {
                ui.label(
                    RichText::new("No matches in your listening history.").color(theme::text_dim()),
                );
                return;
            }
            list(
                ui,
                &rows,
                &app.liked,
                h,
                true,
                plain,
                ListCtx {
                    sel: &mut app.selection,
                    page: &app.page,
                    own: false,
                    local_playlist_id: None,
                    index_map: Some(&indices),
                },
                &mut app.actions,
            );
        }
        LibTab::Uploads => {
            if !app.logged_in {
                ui.label(RichText::new("Sign in to access uploads.").color(theme::text_dim()));
                return;
            }
            ui.horizontal(|ui| {
                if pill(ui, "Upload music", Some(icon::UPLOAD), true).clicked() {
                    app.pick_uploads(ui.ctx());
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Or drop audio files anywhere on the window. MP3, M4A, FLAC, OGG and WMA.",
                )
                .font(theme::regular(13.0))
                .color(theme::text_dim()),
            );
            ui.add_space(12.0);
            if app.uploads.is_none() {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            let Some(up) = &app.uploads else { return };
            let indices = filtered_track_indices(up, &needle);
            let visible: Vec<_> = indices.iter().filter_map(|&i| up.get(i).cloned()).collect();
            if !needle.is_empty() && visible.is_empty() {
                ui.label(RichText::new("No matches in your uploads.").color(theme::text_dim()));
                return;
            }
            if up.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new("No uploads yet").color(theme::text_dim()));
            }
            if !visible.is_empty()
                && pill(ui, "Shuffle results", Some(icon::SHUFFLE), false).clicked()
            {
                let mut tracks = visible.clone();
                super::shuffle(&mut tracks);
                app.actions.push(Action::Play(tracks, 0));
            }
            list(
                ui,
                &rows,
                &app.liked,
                up,
                true,
                plain,
                ListCtx {
                    sel: &mut app.selection,
                    page: &app.page,
                    own: false,
                    local_playlist_id: None,
                    index_map: Some(&indices),
                },
                &mut app.actions,
            );
        }
        LibTab::Songs => {
            let liked = library_liked_tracks(app);
            let indices = filtered_track_indices(&liked, &needle);
            let visible: Vec<_> = indices
                .iter()
                .filter_map(|&i| liked.get(i).cloned())
                .collect();
            if liked.is_empty() && app.opened(super::LIKED_MUSIC).is_none() && app.logged_in {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            if !needle.is_empty() && visible.is_empty() {
                ui.label(RichText::new("No matches in liked songs.").color(theme::text_dim()));
                return;
            }
            let more = app.receiving(super::LIKED_MUSIC);
            if !visible.is_empty() {
                ui.horizontal(|ui| {
                    if pill(ui, "Play", Some(icon::PLAY), true).clicked() {
                        app.actions.push(Action::Play(visible.clone(), 0));
                    }
                    if pill(ui, "Shuffle", Some(icon::SHUFFLE), false).clicked() {
                        let mut t = visible.clone();
                        super::shuffle(&mut t);
                        app.actions.push(Action::Play(t, 0));
                    }
                    select_pill(ui, &mut app.selection, &app.page);
                });
                ui.add_space(10.0);
            } else if app.library_writes_deferred() {
                ui.add_space(20.0);
                ui.label(RichText::new("Liked songs will appear here.").color(theme::text_dim()));
            }
            list(
                ui,
                &rows,
                &app.liked,
                &liked,
                true,
                plain,
                ListCtx {
                    sel: &mut app.selection,
                    page: &app.page,
                    own: false,
                    local_playlist_id: None,
                    index_map: Some(&indices),
                },
                &mut app.actions,
            );
            if more {
                widgets::skeleton_rows(ui, now, 3);
            }
        }
        LibTab::LocalMusic => {
            let folder = crate::downloads::folder();
            if app.local_music_folder.as_ref() != Some(&folder) {
                app.refresh();
            }
            ui.horizontal_wrapped(|ui| {
                if pill(ui, "Choose folder", Some(icon::FOLDER_OPEN), false).clicked() {
                    crate::downloads::pick_folder(ui.ctx());
                }
                if pill(ui, "Refresh", None, false).clicked() {
                    app.refresh();
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(folder.display().to_string())
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
            );
            let Some(tracks) = &app.local_music else {
                placeholder(app, ui, now, 1, 48.0);
                return;
            };
            let indices = filtered_track_indices(tracks, &needle);
            if indices.is_empty() {
                let message = if needle.is_empty() {
                    "No media files in the selected folder."
                } else {
                    "No matching files in Local Music."
                };
                ui.label(RichText::new(message).color(theme::text_dim()));
                return;
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if pill(ui, "Play", Some(icon::PLAY), true).clicked() {
                    app.actions.push(Action::Play(
                        indices.iter().map(|&i| tracks[i].clone()).collect(),
                        0,
                    ));
                }
                if pill(ui, "Shuffle", Some(icon::SHUFFLE), false).clicked() {
                    let mut queue = indices
                        .iter()
                        .map(|&i| tracks[i].clone())
                        .collect::<Vec<_>>();
                    super::shuffle(&mut queue);
                    app.actions.push(Action::Play(queue, 0));
                }
                select_pill(ui, &mut app.selection, &app.page);
            });
            ui.add_space(10.0);
            list(
                ui,
                &rows,
                &app.liked,
                tracks,
                true,
                plain,
                ListCtx {
                    sel: &mut app.selection,
                    page: &app.page,
                    own: false,
                    local_playlist_id: None,
                    index_map: Some(&indices),
                },
                &mut app.actions,
            );
        }
        _ => library_grid(app, ui, tab, &needle, now),
    }
}

fn replay_entry(app: &mut App, ui: &mut Ui, summary: &super::replay::ReplaySummary) {
    let cards = summary.cards();
    if cards.is_empty() {
        return;
    }
    let (left, right) = shelf_header(
        ui,
        "Your Replay",
        Some("YOUR LISTENING, OVER TIME"),
        None,
        true,
    );
    h_scroll(
        ui,
        "library-replay-cards",
        right as i32 - left as i32,
        cards.len(),
        300.0,
        14.0,
        |ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for card in cards {
                let play_track = (card.page == super::replay::ReplayStoryPage::Songs)
                    .then(|| summary.songs.first().map(|song| &song.track))
                    .flatten();
                let (response, played) = replay_hero_card(app, ui, &card, play_track);
                if !played && response.clicked() {
                    app.replay_period = super::replay::ReplayPeriod::AllTime;
                    app.replay_story = Some(card.page);
                    app.go(Page::Replay);
                }
            }
        },
    );
}

fn replay_hero_card(
    app: &mut App,
    ui: &mut Ui,
    card: &super::replay::HeroCard,
    play_track: Option<&Track>,
) -> (egui::Response, bool) {
    let size = vec2(300.0, 184.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let radius = 14.0;
    let url = card.artwork_url.as_deref().unwrap_or("");
    let texture = replay_texture(app, ui, url);
    egui::Image::from_texture(&texture)
        .corner_radius(radius)
        .paint_at(ui, rect);
    let painter = ui.painter().with_clip_rect(rect.shrink(10.0));
    let accent = Color32::from_white_alpha(184);
    painter.text(
        rect.left_top() + vec2(16.0, 13.0),
        Align2::LEFT_TOP,
        "YOUR LISTENING, OVER TIME",
        theme::semibold(9.0),
        accent,
    );
    glyphs::draw_in(
        ui,
        Rect::from_center_size(rect.right_top() + vec2(-30.0, 25.0), vec2(34.0, 22.0)),
        glyphs::MARK,
        Color32::WHITE,
    );
    let text_width = (rect.width() - if play_track.is_some() { 76.0 } else { 32.0 }).max(10.0);
    let value = widgets::galley_wrapped(
        ui,
        &card.value,
        theme::bold(22.0),
        Color32::WHITE,
        text_width,
        2,
    );
    let value_top = rect.top() + 53.0;
    let label_top = value_top + value.size().y + 4.0;
    painter.galley(pos2(rect.left() + 16.0, value_top), value, Color32::WHITE);
    let label = widgets::galley_wrapped(
        ui,
        &card.label.to_uppercase(),
        theme::semibold(9.5),
        Color32::from_white_alpha(170),
        text_width,
        1,
    );
    painter.galley(
        pos2(rect.left() + 16.0, label_top),
        label,
        Color32::from_white_alpha(170),
    );
    let holder = widgets::galley_wrapped(
        ui,
        &app.account_name
            .as_deref()
            .unwrap_or("aveu listener")
            .to_uppercase(),
        theme::semibold(11.0),
        Color32::WHITE,
        text_width,
        1,
    );
    painter.galley(
        pos2(rect.left() + 16.0, rect.bottom() - 42.0),
        holder,
        Color32::WHITE,
    );
    let detail = widgets::galley_wrapped(
        ui,
        &card.detail,
        theme::regular(12.0),
        Color32::from_white_alpha(208),
        text_width,
        1,
    );
    painter.galley(
        pos2(rect.left() + 16.0, rect.bottom() - 24.0),
        detail,
        Color32::from_white_alpha(208),
    );
    let played = if let Some(track) = play_track {
        let button =
            Rect::from_center_size(rect.right_bottom() - vec2(30.0, 28.0), Vec2::splat(36.0));
        let response = ui.interact(
            button,
            response.id.with("play-most-listened"),
            Sense::click(),
        );
        ui.painter()
            .circle_filled(button.center(), 18.0, Color32::WHITE);
        widgets::icon_at(
            ui,
            button.center(),
            icon::PLAY,
            15.0,
            Color32::from_gray(20),
        );
        if response.clicked() {
            replay_play_action(app, track);
        }
        response.clicked()
    } else {
        false
    };
    if response.hovered() {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, Color32::from_white_alpha(70)),
            egui::StrokeKind::Inside,
        );
    }
    (
        named(response, &format!("Open Replay: {}", card.label))
            .on_hover_cursor(egui::CursorIcon::PointingHand),
        played,
    )
}

fn replay_play_action(app: &mut App, track: &Track) {
    app.actions.push(if app.offline_only {
        Action::Play(vec![track.clone()], 0)
    } else {
        Action::Radio(track.clone())
    });
}

pub(super) fn replay_texture(app: &mut App, ui: &Ui, url: &str) -> egui::TextureHandle {
    if !url.is_empty() && !app.replay_art.contains_key(url) {
        app.replay_art.insert(url.to_owned(), None);
        app.backend.request(crate::backend::Req::Art {
            key: format!("replay-mesh:{url}"),
            url: url.to_owned(),
        });
    }
    let art = app.replay_art.get(url).and_then(Option::as_ref);
    let key = egui::Id::unique(("replay-mesh", url, art.is_some()));
    ui.ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let texture = ui.ctx().load_texture(
                "replay-gradient",
                replay_mesh(art),
                egui::TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        })
}

fn replay_mesh(art: Option<&crate::art::Art>) -> egui::ColorImage {
    let mut grid = image::RgbaImage::new(6, 6);
    for y in 0..6 {
        for x in 0..6 {
            let color = art
                .map(|art| {
                    let sx = (5 - y) * (crate::art::SIZE - 1) / 5;
                    let sy = ((x + y) % 6) * (crate::art::SIZE - 1) / 5;
                    let index = ((sy * crate::art::SIZE + sx) * 4) as usize;
                    [
                        art.rgba[index],
                        art.rgba[index + 1],
                        art.rgba[index + 2],
                        255,
                    ]
                })
                .unwrap_or([65 + x as u8 * 9, 51 + y as u8 * 5, 102 + x as u8 * 7, 255]);
            grid.put_pixel(x, y, image::Rgba(color));
        }
    }
    let mut mesh = image::imageops::blur(
        &image::imageops::resize(&grid, 96, 60, image::imageops::FilterType::Triangle),
        12.0,
    );
    for (.., pixel) in mesh.enumerate_pixels_mut() {
        for channel in &mut pixel.0[..3] {
            *channel = (*channel as f32 * 0.65) as u8;
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([96, 60], mesh.as_raw())
}

fn replay_page(app: &mut App, ui: &mut Ui) {
    use super::replay::ReplayPeriod;

    let summary = app.replay_stats.summary(app.replay_period);
    if super::replay_share::is_open(ui.ctx()) {
        let page = app.replay_story;
        super::replay_share::show(app, ui.ctx(), &summary, page);
        return;
    }
    if let Some(page) = app.replay_story {
        replay_story_screen(app, ui, &summary, page);
        return;
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if pill(ui, "Back", None, false).clicked() {
            if app.back.is_empty() {
                app.go(Page::Library(LibTab::Overview));
            } else {
                app.nav_back();
            }
        }
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Replay")
                    .font(theme::bold(32.0))
                    .color(theme::text()),
            );
            ui.label(
                RichText::new(&summary.label)
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill(ui, "Share", Some(icon::COPY), false).clicked() {
                app.replay_story = None;
                super::replay_share::open(ui.ctx());
            }
        });
    });
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for period in ReplayPeriod::ALL {
            if chip(
                ui,
                &period.label(crate::ui::replay::local_now()),
                app.replay_period == period,
            )
            .clicked()
            {
                app.replay_period = period;
                app.replay_story = None;
            }
        }
    });
    ui.add_space(16.0);
    if summary.is_empty() {
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Your Replay is taking shape")
                    .font(theme::semibold(21.0))
                    .color(theme::text()),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Listen to music in aveu and your listening history will appear here.",
                )
                .font(theme::regular(13.0))
                .color(theme::text_dim()),
            );
        });
    } else {
        replay_featured_song(app, ui, &summary);
        ui.add_space(24.0);
        let cards = summary.cards();
        let (left, right) = shelf_header(
            ui,
            "Your Replay",
            Some("YOUR LISTENING, OVER TIME"),
            None,
            true,
        );
        h_scroll(
            ui,
            "replay-page-cards",
            right as i32 - left as i32,
            cards.len(),
            300.0,
            14.0,
            |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for card in &cards {
                    let play_track = (card.page == super::replay::ReplayStoryPage::Songs)
                        .then(|| summary.songs.first().map(|song| &song.track))
                        .flatten();
                    let (response, played) = replay_hero_card(app, ui, card, play_track);
                    if !played && response.clicked() {
                        app.replay_story = Some(card.page);
                    }
                }
            },
        );
        ui.add_space(8.0);
        let _ = replay_story_content(app, ui, &summary, None);
    }
}

fn replay_story_screen(
    app: &mut App,
    ui: &mut Ui,
    summary: &super::replay::ReplaySummary,
    page: super::replay::ReplayStoryPage,
) {
    use super::replay::ReplayStoryPage;

    let title = match page {
        ReplayStoryPage::Minutes => "Your listening",
        ReplayStoryPage::Songs => "Your top song",
        ReplayStoryPage::Artists => "Your top artist",
        ReplayStoryPage::Albums => "Your top album",
        ReplayStoryPage::Habits => "Your listening habits",
    };
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if pill(ui, "Back to Replay", None, false).clicked() {
            app.replay_story = None;
        }
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .font(theme::bold(28.0))
                    .color(theme::text()),
            );
            ui.label(
                RichText::new(&summary.label)
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill(ui, "Share", Some(icon::COPY), false).clicked() {
                super::replay_share::open(ui.ctx());
            }
        });
    });
    ui.add_space(12.0);

    let cards = summary.cards();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for card in &cards {
            if chip(ui, card.label, card.page == page).clicked() {
                app.replay_story = Some(card.page);
            }
        }
    });
    ui.add_space(14.0);

    let lead_song = summary.songs.first();
    let card = cards.iter().find(|card| card.page == page);
    let artwork_url = match page {
        ReplayStoryPage::Artists => summary
            .artists
            .first()
            .and_then(|artist| artist.artwork_url.as_deref()),
        ReplayStoryPage::Albums => summary
            .albums
            .first()
            .and_then(|album| album.artwork_url.as_deref()),
        _ => lead_song
            .and_then(|song| song.track.thumbs.first())
            .map(|thumb| thumb.url.as_str()),
    }
    .unwrap_or_default();
    let backdrop = replay_texture(app, ui, artwork_url);
    let width = ui.available_width().min(1240.0).max(320.0);
    egui::Frame::new()
        .fill(theme::glass(0.04))
        .stroke(egui::Stroke::new(1.0, theme::glass(0.12)))
        .corner_radius(20)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(width - 36.0);
            let bounds = ui.max_rect();
            egui::Image::from_texture(&backdrop)
                .corner_radius(20.0)
                .tint(Color32::from_white_alpha(145))
                .paint_at(ui, bounds);
            ui.painter()
                .rect_filled(bounds, 20.0, Color32::from_black_alpha(108));

            let cover_size = if ui.available_width() >= 720.0 {
                252.0
            } else {
                176.0
            };
            ui.horizontal(|ui| {
                let (cover, _) = ui.allocate_exact_size(Vec2::splat(cover_size), Sense::hover());
                if matches!(page, ReplayStoryPage::Artists | ReplayStoryPage::Albums) {
                    egui::Image::from_texture(&backdrop)
                        .corner_radius(16.0)
                        .paint_at(ui, cover);
                } else if let Some(song) = lead_song {
                    widgets::paint_cover(ui, cover, &song.track.thumbs, 16.0, 1.0);
                } else {
                    ui.painter()
                        .rect_filled(cover, 16.0, Color32::from_white_alpha(28));
                }
                ui.add_space(22.0);
                ui.vertical(|ui| {
                    replay_story_details(app, ui, summary, page, card, lead_song);
                });
            });
        });

    ui.add_space(22.0);
    match page {
        ReplayStoryPage::Songs => {
            let _ = replay_song_chart(app, ui, &summary.songs, false);
        }
        ReplayStoryPage::Artists => {
            let _ = replay_artist_chart(app, ui, &summary.artists, false);
        }
        ReplayStoryPage::Albums => {
            let _ = replay_album_chart(app, ui, &summary.albums, false);
        }
        ReplayStoryPage::Minutes => {
            let _ = replay_hours(ui, &summary.hours, false);
            ui.add_space(12.0);
            let _ = replay_song_chart(app, ui, &summary.songs, false);
        }
        ReplayStoryPage::Habits => {
            let _ = replay_hours(ui, &summary.hours, false);
            if let Some(day) = &summary.busiest_day {
                ui.label(
                    RichText::new(format!(
                        "Your busiest day was {day} · {} minutes",
                        summary.busiest_day_ms / 60_000
                    ))
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
                );
            }
        }
    }
}

fn replay_story_details(
    app: &mut App,
    ui: &mut Ui,
    summary: &super::replay::ReplaySummary,
    page: super::replay::ReplayStoryPage,
    card: Option<&super::replay::HeroCard>,
    lead_song: Option<&super::replay::RankedSong>,
) {
    use super::replay::ReplayStoryPage;

    let (eyebrow, headline, detail) = match page {
        ReplayStoryPage::Minutes => (
            "YOUR LISTENING",
            format!("{} minutes", summary.total_ms / 60_000),
            format!("{} across {}", summary.total_plays, summary.label),
        ),
        ReplayStoryPage::Songs => lead_song.map_or_else(
            || ("TOP SONG", "No top song yet".to_owned(), String::new()),
            |song| {
                (
                    "MOST-LISTENED SONG",
                    song.track.title.clone(),
                    song.track.artist_line(),
                )
            },
        ),
        ReplayStoryPage::Artists => summary.artists.first().map_or_else(
            || ("TOP ARTIST", "No top artist yet".to_owned(), String::new()),
            |artist| {
                (
                    "MOST-LISTENED ARTIST",
                    artist.name.clone(),
                    format!(
                        "{} · {} plays",
                        replay_duration(artist.listened_ms),
                        artist.plays
                    ),
                )
            },
        ),
        ReplayStoryPage::Albums => summary.albums.first().map_or_else(
            || ("TOP ALBUM", "No top album yet".to_owned(), String::new()),
            |album| {
                (
                    "MOST-LISTENED ALBUM",
                    album.name.clone(),
                    format!("{} · {}", album.artist, replay_duration(album.listened_ms)),
                )
            },
        ),
        ReplayStoryPage::Habits => (
            "LISTENING HABITS",
            summary
                .busiest_day
                .as_deref()
                .unwrap_or("Your listening rhythm")
                .to_owned(),
            format!("{} total listening time", replay_duration(summary.total_ms)),
        ),
    };
    ui.label(
        RichText::new(eyebrow)
            .font(theme::semibold(11.0))
            .color(Color32::from_white_alpha(190)),
    );
    ui.add_space(9.0);
    ui.label(
        RichText::new(headline)
            .font(theme::bold(30.0))
            .color(Color32::WHITE),
    );
    if !detail.is_empty() {
        ui.label(
            RichText::new(detail)
                .font(theme::regular(15.0))
                .color(Color32::from_white_alpha(220)),
        );
    }
    if page == ReplayStoryPage::Minutes
        && let Some(card) = card
    {
        ui.add_space(10.0);
        ui.label(
            RichText::new(&card.detail)
                .font(theme::regular(13.0))
                .color(Color32::from_white_alpha(190)),
        );
    }
    ui.add_space(18.0);
    ui.horizontal_wrapped(|ui| match page {
        ReplayStoryPage::Songs => {
            if let Some(song) = lead_song {
                replay_stat_card(ui, &replay_duration(song.listened_ms), "listened");
                replay_stat_card(ui, &song.plays.to_string(), "plays");
            }
            replay_stat_card(ui, &summary.distinct_songs.to_string(), "songs in Replay");
        }
        ReplayStoryPage::Artists => {
            if let Some(artist) = summary.artists.first() {
                replay_stat_card(ui, &replay_duration(artist.listened_ms), "listened");
                replay_stat_card(ui, &artist.plays.to_string(), "plays");
            }
            replay_stat_card(
                ui,
                &summary.distinct_artists.to_string(),
                "artists in Replay",
            );
        }
        ReplayStoryPage::Albums => {
            if let Some(album) = summary.albums.first() {
                replay_stat_card(ui, &replay_duration(album.listened_ms), "listened");
                replay_stat_card(ui, &album.plays.to_string(), "plays");
            }
            replay_stat_card(ui, &summary.distinct_albums.to_string(), "albums in Replay");
        }
        ReplayStoryPage::Minutes | ReplayStoryPage::Habits => {
            replay_stat_card(ui, &replay_duration(summary.total_ms), "listened");
            replay_stat_card(ui, &summary.total_plays.to_string(), "plays");
            replay_stat_card(ui, &summary.distinct_songs.to_string(), "songs");
        }
    });
    if page == ReplayStoryPage::Songs
        && let Some(song) = lead_song
    {
        ui.add_space(18.0);
        if pill(ui, "Play most-listened song", Some(icon::PLAY), true).clicked() {
            replay_play_action(app, &song.track);
        }
    }
}

fn replay_stat_card(ui: &mut Ui, value: &str, label: &str) {
    egui::Frame::new()
        .fill(Color32::from_white_alpha(22))
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(13, 9))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(value)
                        .font(theme::semibold(16.0))
                        .color(Color32::WHITE),
                );
                ui.label(
                    RichText::new(label)
                        .font(theme::regular(11.0))
                        .color(Color32::from_white_alpha(180)),
                );
            });
        });
}

fn replay_featured_song(app: &mut App, ui: &mut Ui, summary: &super::replay::ReplaySummary) {
    let Some(song) = summary.songs.first() else {
        return;
    };
    let width = ui.available_width().min(1160.0).max(320.0);
    let artwork_url = song
        .track
        .thumbs
        .first()
        .map(|thumb| thumb.url.as_str())
        .unwrap_or_default();
    let backdrop = replay_texture(app, ui, artwork_url);
    egui::Frame::new()
        .fill(theme::glass(0.04))
        .stroke(egui::Stroke::new(1.0, theme::glass(0.12)))
        .corner_radius(18)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(width - 36.0);
            let bounds = ui.max_rect();
            egui::Image::from_texture(&backdrop)
                .corner_radius(18.0)
                .tint(Color32::from_white_alpha(128))
                .paint_at(ui, bounds);
            ui.painter()
                .rect_filled(bounds, 18.0, Color32::from_black_alpha(92));
            if width >= 760.0 {
                ui.horizontal(|ui| {
                    let side = 204.0;
                    let (cover, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                    widgets::paint_cover(ui, cover, &song.track.thumbs, 14.0, 1.0);
                    ui.add_space(20.0);
                    ui.vertical(|ui| replay_featured_details(app, ui, song));
                });
            } else {
                ui.vertical(|ui| {
                    let side = (width - 36.0).clamp(160.0, 280.0).min(ui.available_width());
                    let (cover, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                    widgets::paint_cover(ui, cover, &song.track.thumbs, 14.0, 1.0);
                    ui.add_space(16.0);
                    replay_featured_details(app, ui, song);
                });
            }
        });
}

fn replay_featured_details(app: &mut App, ui: &mut Ui, song: &super::replay::RankedSong) {
    ui.label(
        RichText::new("MOST LISTENED SONG")
            .font(theme::semibold(11.0))
            .color(theme::text_dim()),
    );
    ui.add_space(7.0);
    ui.label(
        RichText::new(&song.track.title)
            .font(theme::bold(25.0))
            .color(theme::text()),
    );
    ui.label(
        RichText::new(song.track.artist_line())
            .font(theme::regular(14.0))
            .color(theme::text_dim()),
    );
    ui.add_space(9.0);
    ui.label(
        RichText::new(format!(
            "{} listened · {} plays",
            replay_duration(song.listened_ms),
            song.plays
        ))
        .font(theme::regular(12.5))
        .color(theme::text_dim()),
    );
    ui.add_space(14.0);
    if pill(ui, "Play most listened song", Some(icon::PLAY), true).clicked() {
        replay_play_action(app, &song.track);
    }
}

fn replay_story_content(
    app: &mut App,
    ui: &mut Ui,
    summary: &super::replay::ReplaySummary,
    scroll_target: Option<super::replay::ReplayStoryPage>,
) -> bool {
    use super::replay::ReplayStoryPage;

    let target_summary = scroll_target == Some(ReplayStoryPage::Minutes);
    replay_section_header(ui, "Your listening", target_summary);
    ui.horizontal_wrapped(|ui| {
        for (value, label) in [
            (format!("{}", summary.total_ms / 60_000), "minutes listened"),
            (summary.total_plays.to_string(), "plays"),
            (summary.distinct_songs.to_string(), "songs"),
            (summary.distinct_artists.to_string(), "artists"),
            (summary.distinct_albums.to_string(), "albums"),
        ] {
            egui::Frame::new()
                .fill(theme::glass(0.07))
                .corner_radius(12)
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(value)
                                .font(theme::bold(24.0))
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(label)
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        );
                    });
                });
        }
    });
    ui.add_space(14.0);
    let mut landed = target_summary;
    landed |= replay_hours(
        ui,
        &summary.hours,
        scroll_target == Some(ReplayStoryPage::Habits),
    );
    if let Some(day) = &summary.busiest_day {
        ui.label(
            RichText::new(format!(
                "Your busiest day was {day} · {} minutes",
                summary.busiest_day_ms / 60_000
            ))
            .font(theme::regular(12.5))
            .color(theme::text_dim()),
        );
        ui.add_space(12.0);
    }
    landed |= replay_song_chart(
        app,
        ui,
        &summary.songs,
        scroll_target == Some(ReplayStoryPage::Songs),
    );
    landed |= replay_artist_chart(
        app,
        ui,
        &summary.artists,
        scroll_target == Some(ReplayStoryPage::Artists),
    );
    landed |= replay_album_chart(
        app,
        ui,
        &summary.albums,
        scroll_target == Some(ReplayStoryPage::Albums),
    );
    landed
}

fn replay_section_header(ui: &mut Ui, title: &str, scroll_to: bool) -> egui::Response {
    ui.add_space(34.0);
    let response = ui.label(
        RichText::new(title)
            .font(theme::bold(21.0))
            .color(theme::text()),
    );
    ui.add_space(14.0);
    if scroll_to {
        response.scroll_to_me(Some(egui::Align::Min));
    }
    response
}

fn replay_hours(ui: &mut Ui, hours: &[u64; 24], scroll_to: bool) -> bool {
    let header = replay_section_header(ui, "When you listen", scroll_to);
    let max = *hours.iter().max().unwrap_or(&0);
    let width = ui.available_width().min(720.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 82.0), Sense::hover());
    for (index, value) in hours.iter().enumerate() {
        let gap = 3.0;
        let bar_width = (rect.width() - gap * 23.0) / 24.0;
        let height = if max == 0 {
            3.0
        } else {
            6.0 + 58.0 * (*value as f32 / max as f32)
        };
        let bar = Rect::from_min_size(
            pos2(
                rect.left() + index as f32 * (bar_width + gap),
                rect.bottom() - height - 15.0,
            ),
            vec2(bar_width.max(1.0), height),
        );
        ui.painter().rect_filled(
            bar,
            3.0,
            theme::lerp_color(
                theme::glass(0.18),
                theme::text(),
                if max == 0 { 0.25 } else { 0.72 },
            ),
        );
    }
    ui.painter().text(
        rect.left_bottom(),
        Align2::LEFT_BOTTOM,
        "12 AM",
        theme::regular(10.5),
        theme::text_dim(),
    );
    ui.painter().text(
        rect.right_bottom(),
        Align2::RIGHT_BOTTOM,
        "11 PM",
        theme::regular(10.5),
        theme::text_dim(),
    );
    scroll_to && header.rect.is_positive()
}

fn replay_song_chart(
    app: &mut App,
    ui: &mut Ui,
    songs: &[super::replay::RankedSong],
    scroll_to: bool,
) -> bool {
    let header = replay_section_header(ui, "Top songs", scroll_to);
    for (index, song) in songs.iter().take(10).enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:02}", index + 1))
                    .font(theme::semibold(12.0))
                    .color(theme::text_dim()),
            );
            if ui
                .selectable_label(
                    false,
                    format!("{}\n{}", song.track.title, song.track.artist_line()),
                )
                .clicked()
            {
                replay_play_action(app, &song.track);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · {} plays",
                        replay_duration(song.listened_ms),
                        song.plays
                    ))
                    .font(theme::regular(11.5))
                    .color(theme::text_dim()),
                );
            });
        });
    }
    scroll_to && header.rect.is_positive()
}

fn replay_artist_chart(
    app: &mut App,
    ui: &mut Ui,
    artists: &[super::replay::RankedArtist],
    scroll_to: bool,
) -> bool {
    if artists.is_empty() {
        return false;
    }
    let header = replay_section_header(ui, "Top artists", scroll_to);
    for (index, artist) in artists.iter().take(10).enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:02}", index + 1))
                    .font(theme::semibold(12.0))
                    .color(theme::text_dim()),
            );
            if ui.selectable_label(false, &artist.name).clicked() {
                app.actions.push(Action::Go(
                    artist
                        .id
                        .clone()
                        .map_or_else(|| Page::Search(artist.name.clone()), Page::Artist),
                ));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · {} plays",
                        replay_duration(artist.listened_ms),
                        artist.plays
                    ))
                    .font(theme::regular(11.5))
                    .color(theme::text_dim()),
                );
            });
        });
    }
    scroll_to && header.rect.is_positive()
}

fn replay_album_chart(
    app: &mut App,
    ui: &mut Ui,
    albums: &[super::replay::RankedAlbum],
    scroll_to: bool,
) -> bool {
    if albums.is_empty() {
        return false;
    }
    let header = replay_section_header(ui, "Top albums", scroll_to);
    for (index, album) in albums.iter().take(10).enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:02}", index + 1))
                    .font(theme::semibold(12.0))
                    .color(theme::text_dim()),
            );
            if ui
                .selectable_label(false, format!("{}\n{}", album.name, album.artist))
                .clicked()
                && let Some(id) = album.id.clone()
            {
                app.actions.push(Action::Go(Page::Album(id)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · {} plays",
                        replay_duration(album.listened_ms),
                        album.plays
                    ))
                    .font(theme::regular(11.5))
                    .color(theme::text_dim()),
                );
            });
        });
    }
    scroll_to && header.rect.is_positive()
}

fn replay_duration(ms: u64) -> String {
    let minutes = ms / 60_000;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} hr {} min", minutes / 60, minutes % 60)
    }
}

fn matches_track_search(track: &Track, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || track.title.to_lowercase().contains(&query)
        || track.artist_line().to_lowercase().contains(&query)
        || track
            .album
            .as_ref()
            .is_some_and(|album| album.name.to_lowercase().contains(&query))
}

fn matches_card_search(card: &Card, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let target = match &card.target {
        Target::Artist(id) | Target::Album(id) | Target::Playlist(id) => id,
        Target::Song(track) => &track.id,
    };
    card.title.to_lowercase().contains(&query)
        || card.subtitle.to_lowercase().contains(&query)
        || target.to_lowercase().contains(&query)
}

fn filtered_track_indices(tracks: &[Track], query: &str) -> Vec<usize> {
    tracks
        .iter()
        .enumerate()
        .filter_map(|(index, track)| matches_track_search(track, query).then_some(index))
        .collect()
}

fn filtered_cards(cards: &[Card], query: &str) -> Vec<Card> {
    cards
        .iter()
        .filter(|card| matches_card_search(card, query))
        .cloned()
        .collect()
}

fn downloads(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, "Downloads");
    let songs = crate::downloads::list();
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!(
            "{} songs \u{2022} {}",
            songs.len(),
            crate::downloads::folder().display()
        ))
        .font(theme::regular(13.0))
        .color(theme::text_dim()),
    );
    ui.add_space(12.0);
    if songs.is_empty() {
        ui.label(
            RichText::new("No downloads yet")
                .font(theme::semibold(16.0))
                .color(theme::text()),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Right-click a song and choose Download to keep it on this computer, playable offline.")
                .font(theme::regular(13.0))
                .color(theme::text_dim()),
        );
        ui.add_space(10.0);
        if pill(ui, "Open folder", Some(icon::FOLDER_OPEN), false).clicked() {
            crate::downloads::open_folder();
        }
        return;
    }
    ui.horizontal(|ui| {
        if pill(ui, "Play", Some(icon::PLAY), true).clicked() {
            app.actions.push(Action::Play(songs.clone(), 0));
        }
        if pill(ui, "Shuffle", Some(icon::SHUFFLE), false).clicked() {
            let mut t = songs.clone();
            super::shuffle(&mut t);
            app.actions.push(Action::Play(t, 0));
        }
        if pill(ui, "Open folder", Some(icon::FOLDER_OPEN), false).clicked() {
            crate::downloads::open_folder();
        }
    });
    ui.add_space(12.0);
    let rows = Rows::new(app, now);
    list(
        ui,
        &rows,
        &app.liked,
        &songs,
        true,
        |_, _| None,
        ListCtx {
            sel: &mut app.selection,
            page: &app.page,
            own: false,
            local_playlist_id: None,
            index_map: None,
        },
        &mut app.actions,
    );
}

pub(super) use settings::{
    divider, section_label, select_output_device, setting_glyph_row, setting_row, settings_card,
    settings_pane, settings_pane_picker, settings_updates, toggle, SYSTEM_DEFAULT,
};

#[cfg(test)]
mod library_search_tests {
    use super::*;

    fn track() -> Track {
        Track {
            id: "track-1".into(),
            title: "Night Drive".into(),
            artists: vec![crate::model::Link {
                name: "The Midnight".into(),
                id: None,
            }],
            album: Some(crate::model::Link {
                name: "Endless Summer".into(),
                id: None,
            }),
            duration: None,
            thumbs: vec![],
            track_nr: None,
            plays: None,
            music_video: false,
            youtube_video: false,
        }
    }

    #[test]
    fn library_track_search_matches_title_artist_and_album_case_insensitively() {
        let song = track();
        assert!(matches_track_search(&song, "night drive"));
        assert!(matches_track_search(&song, "THE MIDNIGHT"));
        assert!(matches_track_search(&song, "endless summer"));
        assert!(!matches_track_search(&song, "paper planes"));
    }

    #[test]
    fn library_grid_can_sort_titles_in_either_direction() {
        let mut cards = ["Zoo", "alpha", "Blue"].map(|title| Card {
            title: title.into(),
            subtitle: String::new(),
            thumbs: Vec::new(),
            target: Target::Playlist(title.into()),
            round: false,
            links: Vec::new(),
        });
        LibrarySort::Default.apply(&mut cards);
        assert_eq!(cards.clone().map(|card| card.title), ["Zoo", "alpha", "Blue"]);
        LibrarySort::TitleAsc.apply(&mut cards);
        assert_eq!(cards.clone().map(|card| card.title), ["alpha", "Blue", "Zoo"]);
        LibrarySort::TitleDesc.apply(&mut cards);
        assert_eq!(cards.map(|card| card.title), ["Zoo", "Blue", "alpha"]);
    }

    #[test]
    fn library_card_search_matches_collection_name_and_subtitle() {
        let collection = Card {
            title: "After Hours".into(),
            subtitle: "The Weeknd · 2020".into(),
            thumbs: vec![],
            target: Target::Album("album-1".into()),
            round: false,
            links: vec![],
        };
        assert!(matches_card_search(&collection, "after hours"));
        assert!(matches_card_search(&collection, "WEEKND"));
        assert!(!matches_card_search(&collection, "evermore"));
    }
}
