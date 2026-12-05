use super::*;

pub(super) fn collection(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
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
                    crate::ui::shuffle(&mut t);
                    acts.push(Action::Play(t, 0));
                }
                if !downloaded
                    && !tracks.is_empty()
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

pub(super) fn artist(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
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
    crate::ui::shell::vgradient(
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
            crate::ui::shuffle(&mut t);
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
pub(in crate::ui) enum LibrarySort {
    #[default]
    Default,
    TitleAsc,
    TitleDesc,
}

impl LibrarySort {
    pub(in crate::ui) fn from_storage(value: Option<&str>) -> Self {
        match value {
            Some("title-asc") => Self::TitleAsc,
            Some("title-desc") => Self::TitleDesc,
            _ => Self::Default,
        }
    }

    pub(in crate::ui) fn storage_key(self) -> &'static str {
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
                    id != crate::ui::LIKED_MUSIC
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
        .summary(crate::ui::replay::ReplayPeriod::AllTime);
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

pub(super) fn library_liked_tracks(app: &App) -> Vec<Track> {
    let remote = app
        .lists
        .get(crate::ui::LIKED_MUSIC)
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

pub(super) fn library(app: &mut App, ui: &mut Ui, tab: LibTab, now: f64) {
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
                crate::ui::shuffle(&mut tracks);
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
            if liked.is_empty() && app.opened(crate::ui::LIKED_MUSIC).is_none() && app.logged_in {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            if !needle.is_empty() && visible.is_empty() {
                ui.label(RichText::new("No matches in liked songs.").color(theme::text_dim()));
                return;
            }
            let more = app.receiving(crate::ui::LIKED_MUSIC);
            if !visible.is_empty() {
                ui.horizontal(|ui| {
                    if pill(ui, "Play", Some(icon::PLAY), true).clicked() {
                        app.actions.push(Action::Play(visible.clone(), 0));
                    }
                    if pill(ui, "Shuffle", Some(icon::SHUFFLE), false).clicked() {
                        let mut t = visible.clone();
                        crate::ui::shuffle(&mut t);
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
                    crate::ui::shuffle(&mut queue);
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

#[cfg(test)]
mod library_search_tests {
    use super::{matches_card_search, matches_track_search};
    use crate::model::{Card, Link, Target, Track};
    use crate::ui::pages::LibrarySort;

    fn track() -> Track {
        Track {
            id: "track-1".into(),
            title: "Night Drive".into(),
            artists: vec![Link {
                name: "The Midnight".into(),
                id: None,
            }],
            album: Some(Link {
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
        assert_eq!(
            cards.clone().map(|card| card.title),
            ["Zoo", "alpha", "Blue"]
        );
        LibrarySort::TitleAsc.apply(&mut cards);
        assert_eq!(
            cards.clone().map(|card| card.title),
            ["alpha", "Blue", "Zoo"]
        );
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
