mod home;
mod library;
mod replay;
mod settings;

pub(super) use home::page_title;
pub(super) use library::LibrarySort;
pub(super) use replay::{replay_entry, replay_texture};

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
            Page::Album(id) | Page::Playlist(id) => library::collection(app, ui, id, now),
            Page::Artist(id) => library::artist(app, ui, id, now),
            Page::Library(tab) => library::library(app, ui, *tab, now),
            Page::Downloads => downloads(app, ui, now),
            Page::Settings | Page::Setting(_) => unreachable!("settings pages are rendered above"),
            Page::Transfer => super::transfer::page(app, ui, now),
            Page::Jam => super::jam::page(app, ui),
            Page::Replay => replay::replay_page(app, ui),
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
        Page::Library(LibTab::Overview | LibTab::Songs) => {
            Some((library::library_liked_tracks(app).into(), false))
        }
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
