use super::*;

pub(in crate::ui) fn replay_entry(
    app: &mut App,
    ui: &mut Ui,
    summary: &crate::ui::replay::ReplaySummary,
) {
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
                let play_track = (card.page == crate::ui::replay::ReplayStoryPage::Songs)
                    .then(|| summary.songs.first().map(|song| &song.track))
                    .flatten();
                let (response, played) = replay_hero_card(app, ui, &card, play_track);
                if !played && response.clicked() {
                    app.replay_period = crate::ui::replay::ReplayPeriod::AllTime;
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
    card: &crate::ui::replay::HeroCard,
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

pub(in crate::ui) fn replay_texture(app: &mut App, ui: &Ui, url: &str) -> egui::TextureHandle {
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

pub(super) fn replay_page(app: &mut App, ui: &mut Ui) {
    use crate::ui::replay::ReplayPeriod;

    let summary = app.replay_stats.summary(app.replay_period);
    if crate::ui::replay_share::is_open(ui.ctx()) {
        let page = app.replay_story;
        crate::ui::replay_share::show(app, ui.ctx(), &summary, page);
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
                crate::ui::replay_share::open(ui.ctx());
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
                    let play_track = (card.page == crate::ui::replay::ReplayStoryPage::Songs)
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
    summary: &crate::ui::replay::ReplaySummary,
    page: crate::ui::replay::ReplayStoryPage,
) {
    use crate::ui::replay::ReplayStoryPage;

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
                crate::ui::replay_share::open(ui.ctx());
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
    summary: &crate::ui::replay::ReplaySummary,
    page: crate::ui::replay::ReplayStoryPage,
    card: Option<&crate::ui::replay::HeroCard>,
    lead_song: Option<&crate::ui::replay::RankedSong>,
) {
    use crate::ui::replay::ReplayStoryPage;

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

fn replay_featured_song(app: &mut App, ui: &mut Ui, summary: &crate::ui::replay::ReplaySummary) {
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

fn replay_featured_details(app: &mut App, ui: &mut Ui, song: &crate::ui::replay::RankedSong) {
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
    summary: &crate::ui::replay::ReplaySummary,
    scroll_target: Option<crate::ui::replay::ReplayStoryPage>,
) -> bool {
    use crate::ui::replay::ReplayStoryPage;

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
    songs: &[crate::ui::replay::RankedSong],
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
    artists: &[crate::ui::replay::RankedArtist],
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
    albums: &[crate::ui::replay::RankedAlbum],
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

#[cfg(test)]
mod duration_tests {
    use super::replay_duration;

    #[test]
    fn replay_duration_switches_to_hours_at_sixty_minutes() {
        assert_eq!(replay_duration(0), "0 min");
        assert_eq!(replay_duration(3_599_999), "59 min");
        assert_eq!(replay_duration(3_600_000), "1 hr 0 min");
        assert_eq!(replay_duration(3_660_000), "1 hr 1 min");
    }
}
