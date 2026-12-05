use super::*;

pub(super) fn home(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, "Home");
    if !app.hide_top_picks && !app.offline_only {
        crate::ui::home_picks::row(app, ui, now);
    }
    if app
        .home
        .as_ref()
        .is_none_or(|h| app.home_loading && h.shelves.is_empty())
    {
        placeholder(app, ui, now, 3, CARD);
        return;
    }
    let rows = Rows::new(app, now);
    let Some(h) = &app.home else { return };
    if h.shelves.is_empty() {
        ui.add_space(40.0);
        ui.label(RichText::new("Nothing here yet").color(theme::text_dim()));
    }
    let mut more_picks = None;
    let mut shelf_requests = Vec::new();
    let no_videos = app.hide_home_videos;
    let is_video = |c: &crate::model::Card| matches!(&c.target, Target::Song(t) if t.music_video);
    let mut moods_inserted = false;
    for (i, s) in h.shelves.iter().enumerate() {
        if app.hide_quick_picks && s.title == "Quick picks" {
            continue;
        }
        let id = format!("home-{i}-{}", s.title);
        let near_end = match &s.kind {
            ShelfKind::Cards(cards) => {
                let (strap, thumb) = if s.title == "Listen again" {
                    (None, None)
                } else {
                    (s.strapline.as_deref(), s.strap_thumb.as_deref())
                };
                {
                    let (l, r) = shelf_header(ui, &s.title, strap, thumb, true);
                    let nudge = r as i32 - l as i32;
                    let tile = feed_tile(ui, true);
                    let acts = &mut app.actions;
                    let liked = &app.liked;
                    let shown = cards.iter().filter(|c| !(no_videos && is_video(c))).count();
                    h_scroll(ui, &id, nudge, shown, tile, 20.0, |ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        for c in cards.iter().filter(|c| !(no_videos && is_video(c))) {
                            let is_liked =
                                matches!(&c.target, Target::Song(t) if liked.contains(&t.id));
                            card(ui, c, tile, is_liked, acts);
                        }
                    })
                    .1
                }
            }
            ShelfKind::Songs { tracks, rows: n } => {
                let kept: Vec<Track>;
                let tracks = if no_videos {
                    kept = tracks.iter().filter(|t| !t.music_video).cloned().collect();
                    &kept
                } else {
                    tracks
                };
                let reached_end = song_grid(
                    ui,
                    &rows,
                    &app.liked,
                    &mut app.actions,
                    &id,
                    &s.title,
                    s.strapline.as_deref(),
                    tracks,
                    *n,
                );
                if s.title == "Quick picks" && reached_end && !h.picks_loading && !h.picks_expanded
                {
                    more_picks = tracks.last().map(|t| t.id.clone());
                }
                reached_end
            }
        };
        app.shelf_loads
            .offer(ui, s.more.as_ref(), near_end, &mut shelf_requests);
        if !moods_inserted && !app.hide_home_moods && !app.offline_only {
            crate::ui::home_picks::moods(ui, &mut app.actions, now, !app.reduce_motion);
            moods_inserted = true;
        }
    }
    if !moods_inserted && !app.hide_home_moods && !app.offline_only {
        crate::ui::home_picks::moods(ui, &mut app.actions, now, !app.reduce_motion);
    }
    let loading_more = h.loading_more.is_some();
    if let Some(seed) = more_picks
        && let Some(h) = &mut app.home
    {
        h.picks_loading = true;
        app.backend
            .request(crate::backend::Req::MoreQuickPicks(seed));
    }
    if loading_more {
        widgets::skeleton(ui, now, 1, CARD);
    }
    app.load_shelves(shelf_requests);
}

pub(super) fn new(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, "Explore");
    if app.explore.is_none() {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    let rows = Rows::new(app, now);
    let mut shelf_requests = Vec::new();
    let Some(e) = &app.explore else { return };
    if !e.fresh_tracks.is_empty() {
        song_grid(
            ui,
            &rows,
            &app.liked,
            &mut app.actions,
            "explore-fresh-songs",
            "Fresh tracks",
            Some("FROM NEW ALBUMS & SINGLES"),
            &e.fresh_tracks,
            3,
        );
    }
    if !e.shelves.is_empty() && !e.top.is_empty() {
        song_grid(
            ui,
            &rows,
            &app.liked,
            &mut app.actions,
            "explore-trending-songs",
            "Trending songs",
            None,
            &e.top,
            4,
        );
    }
    if e.shelves.is_empty() {
        editorial_row(
            ui,
            "ex-new",
            if app.logged_in {
                "New releases for you"
            } else {
                "Popular new releases"
            },
            None,
            None,
            &e.new_albums,
            &app.liked,
            &mut app.actions,
        );
        if !e.top.is_empty() {
            song_grid(
                ui,
                &rows,
                &app.liked,
                &mut app.actions,
                "ex-top",
                "Top songs",
                None,
                &e.top,
                4,
            );
        }
        card_row_liked(
            ui,
            "ex-charts",
            "Charts",
            &e.charts,
            &app.liked,
            &mut app.actions,
        );
    } else {
        let mut featured_cards_inserted = false;
        for (i, shelf) in e.shelves.iter().enumerate() {
            let id = format!("ex-shelf-{i}-{}", shelf.title);
            let near_end = match &shelf.kind {
                ShelfKind::Cards(cards) if !featured_cards_inserted && !cards.is_empty() => {
                    let near_end = editorial_row(
                        ui,
                        &id,
                        &shelf.title,
                        shelf.strapline.as_deref(),
                        shelf.strap_thumb.as_deref(),
                        cards,
                        &app.liked,
                        &mut app.actions,
                    );
                    featured_cards_inserted = true;
                    near_end
                }
                ShelfKind::Cards(cards) => {
                    card_row_liked(ui, &id, &shelf.title, cards, &app.liked, &mut app.actions)
                }
                ShelfKind::Songs {
                    tracks,
                    rows: count,
                } => song_grid(
                    ui,
                    &rows,
                    &app.liked,
                    &mut app.actions,
                    &id,
                    &shelf.title,
                    shelf.strapline.as_deref(),
                    tracks,
                    *count,
                ),
            };
            app.shelf_loads
                .offer(ui, shelf.more.as_ref(), near_end, &mut shelf_requests);
        }
    }
    if !app.offline_only {
        crate::ui::home_picks::moods(ui, &mut app.actions, now, !app.reduce_motion);
    }
    if !app.offline_only
        && let Some(sections) = &app.moods
    {
        for (i, section) in sections.iter().enumerate() {
            mood_shelf(
                ui,
                &format!("ex-moods-{i}"),
                &section.title,
                &section.items,
                &mut app.actions,
            );
        }
    }
    app.load_shelves(shelf_requests);
}

fn mood_shelf(
    ui: &mut Ui,
    id: &str,
    title: &str,
    items: &[crate::model::Mood],
    acts: &mut Vec<Action>,
) {
    if items.is_empty() {
        return;
    }
    const TILE: f32 = 220.0;
    const GAP: f32 = 14.0;
    let (l, r) = shelf_header(ui, title, None, None, true);
    let nudge = r as i32 - l as i32;
    h_scroll(ui, id, nudge, items.len(), TILE, GAP, |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for mood in items {
            mood_tile(ui, mood, vec2(TILE, TILE / 1.72), acts);
        }
    });
}

fn mood_tiles(ui: &mut Ui, items: &[crate::model::Mood], acts: &mut Vec<Action>) {
    const GAP: f32 = 14.0;
    let w = ui.available_width();
    let cols = ((w + GAP) / 214.0).floor().max(2.0) as usize;
    let tw = (w - GAP * (cols - 1) as f32) / cols as f32;
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for m in row {
                mood_tile(ui, m, vec2(tw, 84.0), acts);
            }
        });
        ui.add_space(GAP);
    }
}

fn mood_tile(ui: &mut Ui, mood: &crate::model::Mood, size: Vec2, acts: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = widgets::named(resp, &mood.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let base = mood.color.map_or(theme::glass(0.14), |c| {
        Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    });
    ui.painter().rect_filled(
        rect,
        12.0,
        theme::lerp_color(base, Color32::WHITE, 0.10 * h),
    );
    if let Some(url) = &mood.thumb {
        let img = Rect::from_min_max(
            pos2(rect.right() - rect.width() * 0.72, rect.top()),
            rect.max,
        );
        let uv = Rect::from_min_max(
            pos2(0.0, 0.0),
            pos2(1.0, (img.height() / img.width()).min(1.0)),
        );
        let round = egui::CornerRadius {
            nw: 0,
            sw: 0,
            ne: 12,
            se: 12,
        };
        egui::Image::new(format!("gray:{url}"))
            .uv(uv)
            .corner_radius(round)
            .tint(base)
            .paint_at(ui, img);
        ui.painter()
            .rect_filled(img, round, theme::with_alpha(base, 0.25));
        let (mid, foot, dark) = (
            rect.top() + rect.height() * 0.45,
            rect.bottom() - 12.0,
            theme::shade(0.28),
        );
        let mut mesh = egui::Mesh::default();
        for (y, c) in [(mid, Color32::TRANSPARENT), (foot, dark)] {
            mesh.colored_vertex(pos2(rect.left(), y), c);
            mesh.colored_vertex(pos2(rect.right(), y), c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        ui.painter().add(mesh);
        let strip = Rect::from_min_max(pos2(rect.left(), foot), rect.max);
        ui.painter().rect_filled(
            strip,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: 12,
                se: 12,
            },
            dark,
        );
    }
    let light = mood.thumb.is_none()
        && 0.2126 * f32::from(base.r())
            + 0.7152 * f32::from(base.g())
            + 0.0722 * f32::from(base.b())
            > 160.0;
    let ink = if light {
        Color32::from_rgb(18, 18, 18)
    } else {
        Color32::WHITE
    };
    let g = widgets::galley_wrapped(ui, &mood.title, theme::bold(16.0), ink, size.x - 28.0, 2);
    ui.painter().galley(
        pos2(rect.left() + 14.0, rect.bottom() - 12.0 - g.size().y),
        g,
        ink,
    );
    if resp.clicked() {
        acts.push(Action::Go(Page::Mood {
            browse_id: mood.browse_id.clone(),
            params: mood.params.clone(),
            title: mood.title.clone(),
        }));
    }
}

pub(super) fn mood(
    app: &mut App,
    ui: &mut Ui,
    browse_id: &str,
    params: Option<&String>,
    title: &str,
    now: f64,
) {
    let page = app
        .mood
        .as_ref()
        .filter(|m| m.browse_id == browse_id && m.params.as_ref() == params);
    page_title(ui, page.and_then(|m| m.title.as_deref()).unwrap_or(title));
    let Some(m) = page else {
        placeholder(app, ui, now, 2, CARD);
        return;
    };
    let rows = Rows::new(app, now);
    if m.shelves.is_empty() {
        ui.add_space(18.0);
        ui.label(RichText::new("Nothing here yet").color(theme::text_dim()));
    }
    let mut requests = Vec::new();
    for (i, s) in m.shelves.iter().enumerate() {
        let id = format!("mood-{i}-{}", s.title);
        let near_end = match &s.kind {
            ShelfKind::Cards(cards) => {
                card_row_liked(ui, &id, &s.title, cards, &app.liked, &mut app.actions)
            }
            ShelfKind::Songs { tracks, rows: n } => song_grid(
                ui,
                &rows,
                &app.liked,
                &mut app.actions,
                &id,
                &s.title,
                s.strapline.as_deref(),
                tracks,
                *n,
            ),
        };
        app.shelf_loads
            .offer(ui, s.more.as_ref(), near_end, &mut requests);
    }
    app.load_shelves(requests);
}

fn youtube_results(app: &mut App, ui: &mut Ui, q: &str, pick: bool, now: f64) {
    let q = q.trim();
    let have = app.youtube_results.as_ref().filter(|(k, _)| k == q);
    if have.is_none() && app.youtube_asked != q {
        app.youtube_asked = q.to_owned();
        app.backend
            .request(crate::backend::Req::YoutubeSearch(q.to_owned()));
    }
    ui.add_space(14.0);
    let Some((_, found)) = have else {
        placeholder(app, ui, now, 2, CARD);
        return;
    };
    let tracks = match found {
        Ok(t) if t.is_empty() => {
            ui.label(
                RichText::new("No results")
                    .font(theme::bold(20.0))
                    .color(theme::text()),
            );
            return;
        }
        Ok(t) => t.clone(),
        Err(_) => {
            ui.label(RichText::new("Couldn't search YouTube").color(theme::text_dim()));
            ui.add_space(10.0);
            if widgets::pill(ui, "Retry", None, false).clicked() {
                app.youtube_results = None;
                app.youtube_asked.clear();
            }
            return;
        }
    };
    let rows = Rows::new(app, now);
    let acts = &mut app.actions;
    for (i, t) in tracks.iter().enumerate() {
        let o = RowOpts {
            pick,
            ..rows.opts(&app.liked, t, None, true)
        };
        if track_row(ui, t, &o, acts).clicked() {
            if pick {
                acts.push(Action::TransferPick(t.clone()));
            } else if crate::motion::supported() {
                acts.push(Action::Play(tracks.clone(), i));
            } else {
                widgets::watch_on_youtube(ui, t);
            }
        }
    }
}

pub(in crate::ui) fn page_title(ui: &mut Ui, title: &str) {
    ui.add_space(18.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::bold(34.0),
        theme::text(),
    );
}

pub(super) fn search(app: &mut App, ui: &mut Ui, q: &str, now: f64) {
    let pick = crate::ui::transfer::pick_banner(app, ui);
    page_title(ui, "Search");
    ui.add_space(10.0);
    if app.search_synced != q {
        app.search_synced = q.to_owned();
        app.search_text = q.trim().to_owned();
    }
    crate::ui::shell::search_field(app, ui, ui.available_width().min(560.0));
    if app.offline_only {
        let query = app.search_text.trim().to_owned();
        if query.is_empty() {
            ui.add_space(22.0);
            recent_searches(ui, app);
            ui.add_space(18.0);
            ui.label(
                RichText::new("On this device")
                    .font(theme::bold(22.0))
                    .color(theme::text()),
            );
        }
        let tracks = App::offline_tracks(&query);
        offline_track_results(app, ui, &tracks, now, pick);
        return;
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if widgets::chip(ui, "All", !app.search_addons_only && !app.search_youtube).clicked()
            && (app.search_addons_only || app.search_youtube)
        {
            app.search_addons_only = false;
            app.search_youtube = false;
            if !q.is_empty() && app.search.as_ref().is_none_or(|result| result.query != q) {
                app.backend
                    .request(crate::backend::Req::Search(q.to_owned()));
            }
        }
        if widgets::chip(ui, "Add-ons", app.search_addons_only).clicked() {
            app.search_addons_only = true;
            app.search_youtube = false;
            app.suggestions = Default::default();
            app.suggest_due = None;
        }
        if app.youtube_search && widgets::chip(ui, "YouTube", app.search_youtube).clicked() {
            app.search_addons_only = false;
            app.search_youtube = true;
        }
    });
    if q.trim().is_empty() && app.search_addons_only {
        ui.add_space(18.0);
        ui.label(RichText::new("Search tracks from enabled add-ons.").color(theme::text_dim()));
        return;
    }
    if q.trim().is_empty() {
        ui.add_space(26.0);
        recent_searches(ui, app);
        if let Some(sections) = &app.moods {
            let mut seen = HashSet::new();
            let tiles: Vec<crate::model::Mood> = sections
                .iter()
                .flat_map(|s| &s.items)
                .filter(|m| seen.insert((m.browse_id.clone(), m.params.clone())))
                .cloned()
                .collect();
            ui.add_space(30.0);
            ui.label(
                RichText::new("Browse all")
                    .font(theme::bold(22.0))
                    .color(theme::text()),
            );
            ui.add_space(12.0);
            mood_tiles(ui, &tiles, &mut app.actions);
        }
        return;
    }
    if app.search_youtube {
        return youtube_results(app, ui, q, pick, now);
    }
    if !pick && app.addon_search_asked.as_deref() != Some(q) {
        app.addon_search_asked = Some(q.to_owned());
        app.addon_search_results = None;
        app.backend
            .request(crate::backend::Req::AddonSearch(q.to_owned()));
    }
    let addons = app
        .addon_search_results
        .as_ref()
        .filter(|(query, _)| query == q)
        .map(|(_, tracks)| tracks);
    if app.search_addons_only && !pick {
        match addons {
            Some(Ok(tracks)) if !tracks.is_empty() => {
                search_song_list(app, ui, tracks.clone(), now)
            }
            Some(Ok(_)) => {
                ui.label("No add-on results");
            }
            Some(Err(message)) => {
                ui.label(message);
            }
            None => placeholder(app, ui, now, 2, CARD),
        }
        return;
    }
    let has_addons = matches!(addons, Some(Ok(tracks)) if !tracks.is_empty()) && !pick;
    let Some(r) = app.search.as_ref().filter(|result| result.query == q) else {
        if let Some(Ok(tracks)) = addons.filter(|_| has_addons) {
            search_song_list(app, ui, tracks.clone(), now);
        } else {
            ui.add_space(14.0);
            placeholder(app, ui, now, 2, CARD);
        }
        return;
    };
    let tracks = mixed_search_tracks(
        &r.tracks,
        match addons {
            Some(Ok(tracks)) if !pick => tracks,
            _ => &[],
        },
    );
    let rows = Rows::new(app, now);
    let acts = &mut app.actions;
    let liked = &app.liked;
    if !pick
        && addons.is_none()
        && r.tracks.is_empty()
        && r.artists.is_empty()
        && r.albums.is_empty()
        && r.playlists.is_empty()
    {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    if tracks.is_empty() && r.artists.is_empty() && r.albums.is_empty() && r.playlists.is_empty() {
        ui.add_space(18.0);
        ui.label(
            RichText::new("No results")
                .font(theme::bold(20.0))
                .color(theme::text()),
        );
        return;
    }
    ui.add_space(14.0);
    ui.horizontal_top(|ui| {
        if let Some(top) = r
            .artists
            .first()
            .filter(|a| a.title.eq_ignore_ascii_case(q.trim()))
        {
            top_result(ui, top, false, acts);
        } else if let Some(t) = tracks.first() {
            let c = Card {
                title: t.title.clone(),
                subtitle: format!("Song • {}", t.artist_line()),
                thumbs: t.thumbs.clone(),
                target: Target::Song(t.clone()),
                round: false,
                links: t.artists.clone(),
            };
            top_result(ui, &c, pick, acts);
        }
        ui.add_space(24.0);
        ui.vertical(|ui| {
            ui.label(RichText::new("Songs").font(theme::bold(24.0)));
            ui.add_space(8.0);
            for (i, t) in tracks.iter().take(4).enumerate() {
                let o = RowOpts {
                    pick,
                    added_by: addon_marker(t),
                    ..rows.opts(liked, t, None, false)
                };
                if track_row(ui, t, &o, acts).clicked() {
                    acts.push(if pick {
                        Action::TransferPick(t.clone())
                    } else {
                        Action::Play(tracks.clone(), i)
                    });
                }
            }
        });
    });
    card_row(ui, "s-artists", "Artists", &r.artists, acts);
    card_row(ui, "s-albums", "Albums", &r.albums, acts);
    if tracks.len() > 4 {
        ui.add_space(26.0);
        ui.label(RichText::new("More songs").font(theme::bold(24.0)));
        ui.add_space(10.0);
        for (i, t) in tracks.iter().enumerate().skip(4) {
            let o = RowOpts {
                pick,
                added_by: addon_marker(t),
                ..rows.opts(liked, t, None, true)
            };
            if track_row(ui, t, &o, acts).clicked() {
                acts.push(if pick {
                    Action::TransferPick(t.clone())
                } else {
                    Action::Play(tracks.clone(), i)
                });
            }
        }
    }
    card_row(ui, "s-pl", "Playlists", &r.playlists, acts);
}

fn addon_marker(track: &Track) -> Option<String> {
    track.id.starts_with("addon:").then(|| "Add-on".to_owned())
}

fn mixed_search_tracks(catalog: &[Track], addons: &[Track]) -> Vec<Track> {
    let key = |track: &Track| {
        (
            track.title.trim().to_lowercase(),
            track.artist_line().trim().to_lowercase(),
        )
    };
    let mut seen: HashSet<_> = catalog.iter().map(key).collect();
    let mut addons = addons.iter().filter(|track| seen.insert(key(track)));
    let mut mixed = Vec::with_capacity(catalog.len() + addons.size_hint().1.unwrap_or(0));
    for track in catalog {
        mixed.push(track.clone());
        mixed.extend(addons.next().cloned());
    }
    mixed.extend(addons.cloned());
    mixed
}

fn search_song_list(app: &mut App, ui: &mut Ui, tracks: Vec<Track>, now: f64) {
    ui.add_space(12.0);
    let rows = Rows::new(app, now);
    widgets::visible_rows(ui, tracks.len(), |ui, index| {
        let track = &tracks[index];
        let opts = RowOpts {
            added_by: addon_marker(track),
            ..rows.opts(&app.liked, track, None, true)
        };
        if track_row(ui, track, &opts, &mut app.actions).clicked() {
            app.actions.push(Action::Play(tracks.clone(), index));
        }
    });
}

pub(super) fn offline_podcasts(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, "Podcasts");
    ui.label(
        RichText::new("Saved audio and video files available on this device")
            .font(theme::regular(13.0))
            .color(theme::text_dim()),
    );
    ui.add_space(12.0);
    let tracks = App::offline_tracks("");
    offline_track_results(app, ui, &tracks, now, false);
}

fn offline_track_results(app: &mut App, ui: &mut Ui, tracks: &[Track], now: f64, pick: bool) {
    if tracks.is_empty() {
        ui.add_space(18.0);
        ui.label(RichText::new("No matching media is available offline. Download music or add files to your selected media folder.").color(theme::text_dim()));
        return;
    }
    let rows = Rows::new(app, now);
    let liked = &app.liked;
    let acts = &mut app.actions;
    for (index, track) in tracks.iter().enumerate() {
        let opts = RowOpts {
            pick,
            ..rows.opts(liked, track, None, true)
        };
        if track_row(ui, track, &opts, acts).clicked() {
            acts.push(if pick {
                Action::TransferPick(track.clone())
            } else {
                Action::Play(tracks.to_vec(), index)
            });
        }
    }
}

fn recent_searches(ui: &mut Ui, app: &mut App) {
    if app.recent_searches.is_empty() {
        ui.label(
            RichText::new("Search for artists, songs, albums and playlists.")
                .font(theme::regular(15.0))
                .color(theme::text_dim()),
        );
        return;
    }
    let mut clear = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Recently Searched")
                .font(theme::bold(22.0))
                .color(theme::text()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clear = pill(ui, "Clear recent searches", None, false).clicked();
        });
    });
    if clear {
        app.recent_searches.clear();
        app.suggest_cache.clear();
        app.suggestions = Default::default();
        app.suggest_sel = None;
        return;
    }
    ui.add_space(12.0);
    let w = ui.available_width().min(620.0);
    let recents = app.recent_searches.clone();
    let mut remove = None;
    for (i, r) in recents.iter().enumerate() {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 64.0), Sense::click());
        let resp = named(resp, &r.title).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.contains_pointer(), 0.12);
        ui.painter()
            .rect_filled(rect, 10.0, theme::glass(0.05 + 0.06 * h));
        let art = Rect::from_min_size(rect.left_top() + vec2(8.0, 8.0), Vec2::splat(48.0));
        let radius = if r.round { 24.0 } else { 6.0 };
        match r.thumb.as_deref().filter(|u| !u.is_empty()) {
            Some(url) => {
                let thumbs = [crate::model::Thumb {
                    url: url.to_owned(),
                    width: 300,
                    height: 300,
                }];
                paint_cover(ui, art, &thumbs, radius, 1.0);
            }
            None => {
                ui.painter().rect_filled(art, radius, theme::glass(0.1));
            }
        }
        let x = art.right() + 14.0;
        widgets::text_at(
            ui,
            pos2(x, rect.center().y - 17.0),
            &r.title,
            theme::semibold(15.0),
            theme::text(),
            rect.right() - x - 12.0,
        );
        widgets::text_at(
            ui,
            pos2(x, rect.center().y + 4.0),
            &r.subtitle,
            theme::regular(13.0),
            theme::text_dim(),
            rect.right() - x - 12.0,
        );
        egui::Popup::context_menu(&resp).show(|ui| {
            ui.set_min_width(200.0);
            if ui.button("Remove from Recently Searched").clicked() {
                remove = Some(i);
                ui.close();
            }
        });
        if resp.clicked() {
            app.actions.push(match &r.target {
                Some(t) => Action::Open(t.clone()),
                None => Action::Go(Page::Search(r.query.clone())),
            });
        }
        ui.add_space(6.0);
    }
    if let Some(i) = remove {
        app.recent_searches.remove(i);
    }
}

fn top_result(ui: &mut Ui, c: &Card, pick: bool, acts: &mut Vec<Action>) {
    ui.vertical(|ui| {
        ui.label(RichText::new("Top result").font(theme::bold(24.0)));
        ui.add_space(8.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(420.0, 236.0), Sense::click());
        let resp = named(resp, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.contains_pointer(), 0.2);
        ui.painter()
            .rect_filled(rect, 14.0, theme::glass(0.07 + 0.05 * h));
        let img = Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(110.0));
        paint_cover(
            ui,
            img,
            &c.thumbs,
            if c.round { 55.0 } else { theme::card_radius() },
            1.0,
        );
        let x = rect.left() + 20.0;
        widgets::text_at(
            ui,
            pos2(x, img.bottom() + 16.0),
            &c.title,
            theme::bold(26.0),
            theme::text(),
            rect.width() - 40.0,
        );
        widgets::linked_text(
            ui,
            pos2(x, img.bottom() + 52.0),
            &c.subtitle,
            &c.links,
            theme::regular(14.0),
            theme::text_dim(),
            rect.width() - 40.0,
            acts,
        );
        let pc = rect.right_bottom() + vec2(-44.0, -44.0 + 6.0 * (1.0 - h));
        let pr = Rect::from_center_size(pc, Vec2::splat(52.0));
        let active = widgets::active_state(ui, &c.target);
        let playing = active == Some(true);
        let label = format!("{} {}", if playing { "Pause" } else { "Play" }, c.title);
        let p = named(
            ui.interact(pr, resp.id.with("play"), Sense::click()),
            &label,
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter()
            .circle_filled(pc, 26.0, theme::with_alpha(Color32::WHITE, 0.4 + 0.6 * h));
        let nudge = if playing { 0.0 } else { 1.5 };
        widgets::play_pause_glyph(
            ui,
            pc + vec2(nudge, 0.0),
            10.0,
            Color32::from_gray(15),
            playing,
        );
        if p.clicked() {
            acts.push(match &c.target {
                _ if active.is_some() => Action::TogglePlay,
                Target::Song(t) => Action::Radio(t.clone()),
                t => Action::PlayCollection(t.clone(), false),
            });
        } else if resp.clicked() {
            acts.push(match &c.target {
                Target::Song(t) if pick => Action::TransferPick(t.clone()),
                t => Action::Open(t.clone()),
            });
        }
    });
}

#[cfg(test)]
mod search_mixing_tests {
    use super::mixed_search_tracks;
    use crate::model::{Link, Track};

    fn track(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artists: vec![Link {
                name: "The Midnight".into(),
                id: None,
            }],
            album: None,
            duration: None,
            thumbs: vec![],
            track_nr: None,
            plays: None,
            music_video: false,
            youtube_video: false,
        }
    }

    #[test]
    fn mixed_search_keeps_catalog_order_and_skips_addon_duplicates() {
        let catalog = [track("yt:1", "Blue Sky"), track("yt:2", "Morning Tide")];
        let addons = [
            track("addon:duplicate", " blue sky "),
            track("addon:3", "Rain Check"),
            track("addon:duplicate-2", "Morning Tide"),
        ];

        let mixed = mixed_search_tracks(&catalog, &addons);

        assert_eq!(
            mixed
                .iter()
                .map(|track| track.id.as_str())
                .collect::<Vec<_>>(),
            ["yt:1", "addon:3", "yt:2"]
        );
    }
}
