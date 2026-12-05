use super::*;

const SETTINGS_RAIL_WIDTH: f32 = 220.0;
const SETTINGS_RAIL_GAP: f32 = 24.0;
const SETTINGS_SIDE_BY_SIDE_MIN: f32 = 820.0;
const SETTINGS_PLAYER_CLEARANCE: f32 = 96.0;
const SETTINGS_ROW_MIN_HEIGHT: f32 = 18.0;

pub(super) fn settings(app: &mut App, ui: &mut Ui, pane: Option<crate::ui::SettingsPane>) {
    let full = ui.available_rect_before_wrap();
    let w = full.width().min(1120.0);
    let left = full.left() + ((full.width() - w) / 2.0).max(0.0);
    let rect = Rect::from_min_size(pos2(left, full.top()), vec2(w, full.height()));
    let mut root = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let mut selected_pane = pane.unwrap_or(crate::ui::SettingsPane::Appearance);

    page_title(&mut root, "Settings");
    root.add_space(12.0);
    egui::Frame::new()
        .fill(theme::glass(0.07))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(12, 5))
        .show(&mut root, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 28.0), Sense::hover());
                glyphs::draw(ui, r.center(), 16.0, glyphs::SEARCH, theme::text_dim());
                ui.add_sized(
                    vec2((ui.available_width() - 4.0).max(100.0), 28.0),
                    egui::TextEdit::singleline(&mut app.settings_search)
                        .frame(egui::Frame::NONE)
                        .hint_text("Search settings…"),
                );
            });
        });
    root.add_space(12.0);

    let rail_height = rect.bottom() - SETTINGS_PLAYER_CLEARANCE - root.cursor().top();
    let side_by_side = w >= SETTINGS_SIDE_BY_SIDE_MIN
        && rail_height >= SETTINGS_ROW_MIN_HEIGHT * PANES.len() as f32;
    if !side_by_side {
        if let Some(next) = settings_pane_picker(&mut root, selected_pane, true) {
            settings_select(app, next);
            selected_pane = next;
        }
        root.add_space(10.0);
    }

    let body = root
        .available_rect_before_wrap()
        .with_max_y(rect.bottom() - SETTINGS_PLAYER_CLEARANCE);
    if body.height() > 0.0 {
        if side_by_side {
            let rail_rect = Rect::from_min_max(
                body.min,
                pos2(body.left() + SETTINGS_RAIL_WIDTH, body.bottom()),
            );
            let mut rail = root.new_child(
                egui::UiBuilder::new()
                    .max_rect(rail_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            rail.set_width(SETTINGS_RAIL_WIDTH);
            rail.spacing_mut().item_spacing.y = 0.0;
            let row_height = (body.height() / PANES.len() as f32).min(40.0);
            let mut next = None;
            for (candidate, _, _) in PANES {
                if settings_category_row_sized(
                    &mut rail,
                    candidate,
                    selected_pane == candidate,
                    row_height,
                )
                .clicked()
                {
                    next = Some(candidate);
                }
            }
            if let Some(next) = next {
                settings_select(app, next);
                selected_pane = next;
            }

            let content_rect = Rect::from_min_max(
                pos2(
                    body.left() + SETTINGS_RAIL_WIDTH + SETTINGS_RAIL_GAP,
                    body.top(),
                ),
                body.max,
            );
            let mut content = root.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            show_settings_content(app, &mut content, selected_pane);
        } else {
            show_settings_content(app, &mut root, selected_pane);
        }
    }
    ui.advance_cursor_after_rect(rect);
}

fn pane_title(pane: crate::ui::SettingsPane) -> &'static str {
    PANES
        .iter()
        .find(|(candidate, _, _)| *candidate == pane)
        .map_or("Appearance", |(_, title, _)| *title)
}

fn settings_select(app: &mut App, pane: crate::ui::SettingsPane) {
    if app.page != Page::Setting(pane) {
        app.page = Page::Setting(pane);
        app.page_loaded();
    }
}

fn settings_category_row_sized(
    ui: &mut Ui,
    pane: crate::ui::SettingsPane,
    selected: bool,
    height: f32,
) -> egui::Response {
    let (_, title, description) = PANES
        .iter()
        .find(|(candidate, _, _)| *candidate == pane)
        .expect("every settings pane has a navigation label");
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let response = widgets::named(response, *title)
        .on_hover_text(*description)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = theme::anim_bool(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered(),
        0.14,
    );
    if selected || hovered > 0.0 {
        ui.painter().rect_filled(
            rect,
            9.0,
            theme::glass(0.10 * selected as u8 as f32 + 0.06 * hovered),
        );
    }
    let ink = theme::lerp_color(
        theme::text_dim(),
        theme::text(),
        hovered.max(selected as u8 as f32),
    );
    glyphs::draw(
        ui,
        pos2(rect.left() + 17.0, rect.center().y),
        (height * 0.42).clamp(12.0, 15.0),
        pane_icon(pane),
        ink,
    );
    widgets::text_at(
        ui,
        pos2(rect.left() + 36.0, rect.center().y - height * 0.22),
        title,
        if selected {
            theme::semibold((height * 0.38).clamp(11.5, 13.5))
        } else {
            theme::regular((height * 0.38).clamp(11.5, 13.5))
        },
        ink,
        rect.width() - 46.0,
    );
    response
}

pub(in crate::ui) fn settings_pane_picker(
    ui: &mut Ui,
    selected_pane: crate::ui::SettingsPane,
    include_account: bool,
) -> Option<crate::ui::SettingsPane> {
    let width = ui.available_width();
    let button = dropdown_button(ui, pane_title(selected_pane), width, "Settings category");
    let mut next = None;
    egui::Popup::menu(&button).show(|menu| {
        menu.set_min_width(width);
        menu.spacing_mut().item_spacing = vec2(0.0, 2.0);
        let includes = |pane| {
            include_account
                || !matches!(
                    pane,
                    crate::ui::SettingsPane::Account | crate::ui::SettingsPane::Shortcuts
                )
        };
        let count = PANES.iter().filter(|(pane, _, _)| includes(*pane)).count() as f32;
        let max_height = (ui.ctx().content_rect().height() - 120.0).clamp(180.0, 420.0);
        let row_height = ((max_height - 2.0 * (count - 1.0)) / count).clamp(24.0, 40.0);
        egui::ScrollArea::vertical()
            .id_salt("settings-category-picker")
            .max_height(max_height)
            .show(menu, |menu| {
                for (candidate, _, _) in PANES {
                    if includes(candidate)
                        && settings_category_row_sized(
                            menu,
                            candidate,
                            selected_pane == candidate,
                            row_height,
                        )
                        .clicked()
                    {
                        next = Some(candidate);
                        menu.close();
                    }
                }
            });
    });
    next
}

fn show_settings_content(app: &mut App, ui: &mut Ui, pane: crate::ui::SettingsPane) {
    let query = app.settings_search.trim().to_lowercase();
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::unique("settings-search-query"), query.clone());
        d.insert_temp(egui::Id::unique("settings-search-matches"), 0usize);
        d.insert_temp(egui::Id::unique("settings-view"), true);
    });
    egui::ScrollArea::vertical()
        .id_salt(("settings-pane", pane))
        .auto_shrink(false)
        .show(ui, |ui| {
            settings_pane(app, ui, pane);
            let matches = ui.ctx().data(|d| {
                d.get_temp::<usize>(egui::Id::unique("settings-search-matches"))
                    .unwrap_or(0)
            });
            if !query.is_empty() && matches == 0 {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(
                        "No matching settings in this section. Choose another section or clear the search.",
                    )
                    .color(theme::text_dim()),
                );
            }
            ui.add_space(36.0);
            let (rect, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), 16.0),
                Sense::hover(),
            );
            let line = format!("aveu {} maintained by night", env!("CARGO_PKG_VERSION"));
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                line,
                theme::regular(11.5),
                theme::text_dim(),
            );
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                if pill(ui, "GitHub", None, false)
                    .on_hover_text("Open the source code")
                    .clicked()
                {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(env!("CARGO_PKG_REPOSITORY")));
                }
            });
            ui.add_space(40.0);
        });
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::unique("settings-view"), false));
}

const PANES: [(crate::ui::SettingsPane, &str, &str); 11] = {
    use crate::ui::SettingsPane::*;
    [
        (
            Appearance,
            "Appearance",
            "Theme, font, animation, artwork and interface choices",
        ),
        (
            Playback,
            "Playback",
            "Queue, autoplay, volume, output device, crossfade, Hi-Res and Atmos",
        ),
        (
            Lyrics,
            "Lyrics",
            "Lyrics providers, timing, translation and romanization",
        ),
        (Equalizer, "Equalizer", "Tone, seven bands and balance"),
        (
            Downloads,
            "Downloads",
            "Download location and library behavior",
        ),
        (
            Account,
            "Account & integrations",
            "YouTube Music, Spotify, Discord and Last.fm",
        ),
        (
            Window,
            "Window",
            "Window materials, controls, sidebar and renderer",
        ),
        (Network, "Network", "Proxy and connection test"),
        (Artists, "Artists", "Artist signatures"),
        (
            Shortcuts,
            "Keyboard shortcuts",
            "Every key the app answers to",
        ),
        (
            Miscellaneous,
            "Miscellaneous",
            "Update channel and offline mode preferences",
        ),
    ]
};

fn pane_icon(pane: crate::ui::SettingsPane) -> glyphs::Glyph {
    use crate::ui::SettingsPane::*;
    match pane {
        Account => glyphs::PERSON,
        Playback => glyphs::PLAY,
        Equalizer => glyphs::MUSIC_NOTE,
        Downloads => glyphs::DOWNLOAD,
        Lyrics => glyphs::LYRICS,
        Artists => glyphs::PERSON_CIRCLE,
        Appearance => glyphs::SETTINGS,
        Window => glyphs::MAXIMIZE_2,
        Network => glyphs::AIRPLAY,
        Shortcuts => glyphs::QUEUE,
        Miscellaneous => glyphs::SPARKLES,
    }
}

pub(in crate::ui) fn settings_pane(app: &mut App, ui: &mut Ui, pane: crate::ui::SettingsPane) {
    use crate::ui::SettingsPane::*;
    match pane {
        Account => settings_account(app, ui),
        Playback => settings_playback(app, ui),
        Equalizer => settings_equalizer(app, ui),
        Downloads => settings_downloads(app, ui),
        Lyrics => settings_lyrics(app, ui),
        Artists => settings_artists(app, ui),
        Appearance => {
            settings_appearance(app, ui);
            section_label(ui, "Search", None);
            settings_card(ui, |ui| {
                setting_row(
                    ui,
                    "Enable YouTube Search",
                    Some("A YouTube switch over the results, for videos beyond YouTube Music's."),
                    |ui| {
                        if toggle(ui, &mut app.youtube_search, "Enable YouTube Search").changed()
                            && !app.youtube_search
                        {
                            app.search_youtube = false;
                        }
                    },
                );
            });
            section_label(ui, "Tabs", None);
            settings_card(ui, |ui| {
                setting_row(
                    ui,
                    "Hide Radio tab",
                    Some("Hide YouTube Music Radio in the sidebar."),
                    |ui| {
                        toggle(ui, &mut app.hide_radio, "Hide Radio tab");
                    },
                );
                divider(ui);
                setting_row(
                    ui,
                    "Hide Podcasts tab",
                    Some("Removes podcasts from the sidebar."),
                    |ui| {
                        toggle(ui, &mut app.hide_podcasts, "Hide Podcasts tab");
                    },
                );
                divider(ui);
                setting_row(
                    ui,
                    "Hide Quick picks",
                    Some("Removes the Quick picks shelf from Home."),
                    |ui| {
                        toggle(ui, &mut app.hide_quick_picks, "Hide Quick picks");
                    },
                );
                divider(ui);
                setting_row(
                    ui,
                    "Drag shelves with mouse",
                    Some(
                        "Grab a shelf with the left mouse button and drag to swipe through its cards.",
                    ),
                    |ui| {
                        toggle(ui, &mut app.drag_shelves, "Drag shelves with mouse");
                    },
                );
                divider(ui);
                setting_row(
                    ui,
                    "Hide Top Picks for You",
                    Some("Removes the portrait recommendations from Home."),
                    |ui| {
                        toggle(ui, &mut app.hide_top_picks, "Hide Top Picks for You");
                    },
                );
                divider(ui);
                setting_row(
                    ui,
                    "Hide Find your mood",
                    Some("Removes the mood station tiles from Home."),
                    |ui| {
                        toggle(ui, &mut app.hide_home_moods, "Hide Find your mood");
                    },
                );
                divider(ui);
                setting_row(
                    ui,
                    "Hide videos from Home",
                    Some("Leaves music videos out of Home's shelves."),
                    |ui| {
                        toggle(ui, &mut app.hide_home_videos, "Hide videos from Home");
                    },
                );
            });
        }
        Window => settings_window(app, ui),
        Network => {
            section_label(ui, "Network", None);
            settings_card(ui, |ui| network(app, ui));
        }
        Miscellaneous => settings_updates(app, ui),
        Shortcuts => settings_shortcuts(ui),
    }
}

pub(in crate::ui) fn settings_updates(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Content", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Hide AI-generated music",
            Some("Hide tracks labeled as AI-generated and known AI music channels."),
            |ui| {
                if toggle(ui, &mut app.hide_ai_music, "Hide AI-generated music").changed() {
                    crate::ytm::set_hide_ai_music(app.hide_ai_music);
                    if !app.offline_only {
                        app.home = None;
                        app.explore = None;
                    }
                    app.search = None;
                    app.youtube_results = None;
                    app.youtube_asked.clear();
                    app.mood = None;
                    if !app.offline_only
                        && let Some(query) = app.radio_search.reset_catalog()
                    {
                        app.backend.request(crate::backend::Req::RadioSearch(query));
                    }
                }
            },
        );
    });
    section_label(ui, "Privacy", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Share listening status",
            Some(
                "Include this player in aveu’s public Listening now count while music is playing.",
            ),
            |ui| {
                toggle(
                    ui,
                    &mut app.listening_presence.enabled,
                    "Share listening status",
                );
            },
        );
    });
    section_label(ui, "Software updates", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Nightly updates",
            Some("Get the latest nightly builds. Turn this off to receive stable releases only."),
            |ui| {
                if toggle(ui, &mut app.nightly_updates, "Nightly updates").changed() {
                    app.update_checked = None;
                    app.update_announced = false;
                }
            },
        );
    });
    section_label(ui, "Playback & network", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Offline Only",
            Some(
                "Block network requests, play downloads and media in your selected folder, and keep library changes on this device until you turn it off.",
            ),
            |ui| {
                let was = app.offline_only;
                if toggle(ui, &mut app.offline_only, "Offline Only").changed() {
                    app.backend.set_offline_only(app.offline_only);
                    app.suggestions = Default::default();
                    app.suggest_due = None;
                    app.radio_search.invalidate();
                    if app.offline_only {
                        app.load_offline_pages();
                    } else {
                        app.home = None;
                        app.explore = None;
                        app.home_loading = false;
                    }
                    if was && !app.offline_only {
                        app.local_sync_retry_at = 0.0;
                        app.refresh();
                    }
                }
            },
        );
    });
}

fn settings_account(app: &mut App, ui: &mut Ui) {
    let busy = app.signing_in.load(Ordering::Relaxed);
    let (mut sign_in, mut sign_out) = (false, false);
    let now = ui.input(|i| i.time);
    if app.logged_in && app.channels_asked.is_none_or(|at| now - at > 60.0) {
        app.channels_asked = Some(now);
        app.backend.request(crate::backend::Req::Channels);
    }
    settings_card(ui, |ui| {
        if app.logged_in {
            let name = app
                .account_name
                .clone()
                .unwrap_or_else(|| "YouTube Music".to_owned());
            setting_glyph_row(
                ui,
                Some(glyphs::YOUTUBE_MUSIC),
                &name,
                Some("YouTube Music account. Saved encrypted in Windows Credential Manager."),
                |ui| {
                    sign_out = pill(ui, "Sign out", Some(icon::LOG_OUT), false).clicked();
                },
            );
            if app
                .channels
                .as_ref()
                .is_some_and(|c| c.list.len() > 1 || !c.list.iter().any(|l| l.page_id == c.current))
            {
                divider(ui);
                setting_glyph_row(
                    ui,
                    Some(glyphs::PERSON_CIRCLE),
                    "Listen as",
                    Some(
                        "A Google account can have Personal and Brand profiles. Each has its own library, likes and history.",
                    ),
                    |ui| {
                        channel_picker(app, ui);
                    },
                );
            }
        } else {
            setting_glyph_row(
                ui,
                Some(glyphs::YOUTUBE_MUSIC),
                "Not signed in",
                Some("Sign in with Google to get your YouTube Music home feed, library and likes."),
                |ui| {
                    if busy {
                        ui.spinner();
                    } else {
                        sign_in = pill(ui, "Sign in with Google", Some(icon::CIRCLE_USER), true)
                            .clicked();
                    }
                },
            );
        }
    });
    if busy {
        ui.add_space(6.0);
        ui.label(
            RichText::new("Finish signing in in the window that opened.")
                .font(theme::regular(12.5))
                .color(theme::text_dim()),
        );
    }
    if sign_in {
        app.start_sign_in(ui.ctx());
    }
    if sign_out {
        app.backend.request(crate::backend::Req::Logout);
    }
    crate::ui::transfer::spotify_section(app, ui);
    settings_integrations(app, ui);
}

fn channel_picker(app: &mut App, ui: &mut Ui) {
    let Some(crate::backend::Channels {
        list,
        current,
        epoch,
    }) = &app.channels
    else {
        return;
    };
    let label = |c: &crate::ytm::Channel| match (&c.handle, c.has_channel) {
        (Some(h), _) => format!("{} ({h})", c.name),
        (None, false) => format!("{} (No channel)", c.name),
        (None, true) => c.name.clone(),
    };
    let shown = match list.iter().find(|c| c.page_id == *current) {
        Some(c) => c.handle.clone().unwrap_or_else(|| label(c)),
        None => "Another channel".to_owned(),
    };
    if app.transfer.running() {
        ui.label(
            RichText::new("Not while a transfer runs")
                .font(theme::regular(13.0))
                .color(theme::text_dim()),
        );
        return;
    }
    let switching = app.switching_to.is_some();
    let btn = dropdown_button(
        ui,
        if switching { "Switching…" } else { &shown },
        220.0,
        "Channel",
    );
    let mut pick = None;
    egui::Popup::menu(&btn).show(|ui| {
        ui.set_width(300.0);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                for c in list {
                    if option_row(ui, &label(c), c.page_id == *current).clicked() {
                        pick = Some(c.clone());
                        ui.close();
                    }
                }
                ui.add_space(4.0);
            });
    });
    if let Some(c) = pick.filter(|c| c.page_id != *current && !switching) {
        app.switching_to = Some(label(&c));
        app.backend.request(crate::backend::Req::SwitchChannel {
            page_id: c.page_id,
            epoch: *epoch,
        });
    }
}

fn settings_playback(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Playback", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Autoplay",
            Some("Keep playing similar songs when the queue ends."),
            |ui| {
                toggle(ui, &mut app.autoplay, "Autoplay");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Volume normalization",
            Some("Turn loud songs down to the same level, like YouTube Music does."),
            |ui| {
                if toggle(ui, &mut app.normalize, "Volume normalization").changed() {
                    app.audio.set_normalize(app.normalize);
                }
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Spatial audio",
            Some("Widens stereo songs for a more immersive feel."),
            |ui| {
                if toggle(ui, &mut app.spatial, "Spatial audio").changed() {
                    app.audio.set_spatial(app.spatial);
                }
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Logarithmic volume",
            Some(
                "Space the volume slider out the way ears hear loudness, so quiet levels aren't squeezed into its first few pixels.",
            ),
            |ui| {
                if toggle(ui, &mut app.log_volume, "Logarithmic volume").changed() {
                    app.audio.set_log_volume(app.log_volume);
                }
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Play songs, not music videos",
            Some(
                "An official music video plays as its song, the album recording, when YouTube Music has one: no intros, skits or video-only edits. Lists still show what they hold.",
            ),
            |ui| {
                toggle(ui, &mut app.play_songs, "Play songs, not music videos");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Load songs and videos together",
            Some(
                "As a song starts, its music video loads too (and a video's song), so switching between them is instant. Uses the data of both.",
            ),
            |ui| {
                toggle(ui, &mut app.load_both, "Load songs and videos together");
            },
        );
        if crate::motion::supported() {
            divider(ui);
            setting_row(
                ui,
                "Show music videos",
                Some("Show video in the expanded player when a music video is playing."),
                |ui| {
                    if toggle(ui, &mut app.show_music_videos, "Show music videos").changed()
                        && !app.show_music_videos
                    {
                        app.video = None;
                    }
                },
            );
            divider(ui);
            setting_row(
                ui,
                "Music video quality",
                Some("How sharp a music video's picture is in Now playing. Higher uses more data."),
                |ui| {
                    let btn = dropdown_button(
                        ui,
                        &format!("{}p", app.video_height),
                        210.0,
                        "Music video quality",
                    );
                    let mut pick = None;
                    egui::Popup::menu(&btn).show(|ui| {
                        ui.set_width(210.0);
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        ui.add_space(4.0);
                        for q in [1080, 720, 480, 360] {
                            if option_row(ui, &format!("{q}p"), app.video_height == q).clicked() {
                                pick = Some(q);
                                ui.close();
                            }
                        }
                        ui.add_space(4.0);
                    });
                    if let Some(q) = pick {
                        app.set_video_height(q);
                    }
                },
            );
        }
        divider(ui);
        setting_row(
            ui,
            "Output device",
            Some(
                "Where the music plays. A disconnected device falls back to the system default until it returns.",
            ),
            |ui| {
                output_device_picker(app, ui);
            },
        );
        divider(ui);
        crate::ui::cast::outputs(app, ui);
        divider(ui);
        setting_row(
            ui,
            "Listen Together button",
            Some(
                "Show Listen Together beside audio output in the expanded player. It stays visible while you are in a party.",
            ),
            |ui| {
                toggle(ui, &mut app.show_listen_together, "Listen Together button");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Automix",
            Some(
                "Slide between songs on the beat. On first use, aveu downloads its Beat This! and Open-Unmix models into this desktop app's own data folder. They run locally and guide the downbeat and vocal overlap; the live tempo detector remains as a fallback.",
            ),
            |ui| {
                if toggle(ui, &mut app.automix, "Automix").changed() {
                    app.set_crossfade();
                }
            },
        );
        if !app.automix {
            divider(ui);
            setting_row(
                ui,
                "Crossfade songs",
                Some("Blend the end of each song into the start of the next."),
                |ui| {
                    if toggle(ui, &mut app.crossfade, "Crossfade songs").changed() {
                        app.set_crossfade();
                    }
                },
            );
            if app.crossfade {
                divider(ui);
                setting_row(ui, "Crossfade length", None, |ui| {
                    if seconds_slider(
                        ui,
                        &mut app.crossfade_secs,
                        1..=crate::ui::CROSSFADE_MAX,
                        "Crossfade length",
                    )
                    .changed()
                    {
                        app.set_crossfade();
                    }
                });
            }
        }
        divider(ui);
        setting_row(
            ui,
            "Skip non-music parts",
            Some(
                "Jump over talking, skits and sponsor breaks in music videos, as marked by the SponsorBlock community. Album songs don't have any.",
            ),
            |ui| {
                if toggle(ui, &mut app.sponsorblock, "Skip non-music parts").changed() {
                    app.request_segments();
                }
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Sources",
            Some("Play from YouTube Music or enable compatible audio add-ons."),
            |_| {},
        );
        divider(ui);
        setting_row(
            ui,
            "YouTube Music",
            Some(
                "Use YouTube Music for audio. Home, Radio, and Search can still use its catalogue.",
            ),
            |ui| {
                if toggle(ui, &mut app.youtube_music_enabled, "YouTube Music").changed() {
                    app.backend
                        .set_youtube_music_enabled(app.youtube_music_enabled);
                }
            },
        );
        ui.add_space(12.0);
        hires_sources_editor(app, ui);
        ui.add_space(10.0);
        divider(ui);
        setting_row(
            ui,
            "Prefer Dolby Atmos",
            Some(
                "Ask the hi-res sources for a Dolby Atmos copy when they offer one. Falls back to the best stereo copy when the stream's codec can't be decoded.",
            ),
            |ui| {
                if toggle(ui, &mut app.prefer_atmos, "Prefer Dolby Atmos").changed() {
                    app.backend.set_prefer_atmos(app.prefer_atmos);
                }
            },
        );
    });
}

fn settings_equalizer(app: &mut App, ui: &mut Ui) {
    let before = app.eq;
    section_label(ui, "Equalizer", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Equalizer",
            Some("Shapes the sound inside aveu, before it reaches the system."),
            |ui| {
                toggle(ui, &mut app.eq.on, "Equalizer");
            },
        );
    });
    let eq = &mut app.eq;
    ui.add_enabled_ui(eq.on, |ui| {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            for (manual, label) in [(false, "Dynamic"), (true, "Manual")] {
                if widgets::chip(ui, label, eq.manual == manual).clicked() {
                    eq.manual = manual;
                }
            }
        });
        if !eq.manual {
            section_label(ui, "Tone", None);
            tone_pad(ui, &mut eq.tilt, &mut eq.contour);
            let sign = |v: i32| if v > 0 { format!("+{v}") } else { v.to_string() };
            let readout = format!("Tilt {}      Contour {}", sign(eq.tilt), sign(eq.contour));
            let (rect, _) = ui.allocate_exact_size(vec2(pad_width(ui), 28.0), Sense::hover());
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, readout, theme::semibold(13.5), theme::text());
            for (focused, label) in [(false, "Broad"), (true, "Focused")] {
                if option_row(ui, label, eq.focused == focused).clicked() {
                    eq.focused = focused;
                }
            }
            eq_footer(
                ui,
                if eq.focused {
                    "Drag left for a warmer sound and right for a brighter one; down scoops the middle, up brings it forward. Focused works on narrower stretches, so it changes less around what it moves."
                } else {
                    "Drag left for a warmer sound and right for a brighter one; down scoops the middle, up brings it forward. Broad moves wide stretches of the spectrum at once."
                },
            );
        } else {
            section_label(ui, "Preset", None);
            let current = crate::eq::preset_of(&eq.bands);
            let btn = dropdown_button(ui, current.map_or("Custom", |i| crate::eq::PRESETS[i].0), 220.0, "Preset");
            egui::Popup::menu(&btn).show(|ui| {
                ui.set_width(240.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    ui.add_space(4.0);
                    for (i, (name, bands)) in crate::eq::PRESETS.iter().enumerate() {
                        if option_row(ui, name, current == Some(i)).clicked() {
                            eq.bands = *bands;
                            ui.close();
                        }
                    }
                    ui.add_space(4.0);
                });
            });
            section_label(ui, "Bands", None);
            band_faders(ui, &mut eq.bands);
            let (rect, resp) = ui.allocate_exact_size(vec2(130.0, 30.0), Sense::click());
            let resp = widgets::named(resp, "Reset all bands").on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, "Reset all bands", theme::semibold(13.5), theme::RED);
            if resp.clicked() {
                eq.bands = [0.0; 7];
            }
            eq_footer(ui, "Moving a band leaves the preset behind and the curve becomes your own.");
        }
        section_label(ui, "Balance", None);
        balance_slider(ui, &mut eq.balance);
        eq_footer(ui, "Shifts the sound towards one ear by quietening the other.");
    });
    if app.eq != before {
        app.audio.set_eq(app.eq.tuning());
    }
}

fn eq_footer(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(theme::regular(11.5))
                .color(theme::text_dim()),
        )
        .wrap(),
    );
}

fn pad_width(ui: &Ui) -> f32 {
    ui.available_width().min(420.0)
}

fn eq_accent(ui: &Ui) -> Color32 {
    ui.ctx()
        .data(|d| d.get_temp::<Color32>(egui::Id::unique("accent")))
        .unwrap_or(theme::RED)
}

fn eq_knob(ui: &Ui, c: egui::Pos2, r: f32) {
    ui.painter()
        .circle_filled(c + vec2(0.0, 1.5), r + 1.5, theme::shade(0.18));
    ui.painter().circle_filled(c, r, Color32::WHITE);
}

fn tone_pad(ui: &mut Ui, x: &mut i32, y: &mut i32) {
    const PUCK: f32 = 19.0;
    let steps = crate::eq::TONE_STEPS;
    let (rect, resp) = ui.allocate_exact_size(vec2(pad_width(ui), 230.0), Sense::click_and_drag());
    let resp = widgets::named(resp, "Tone").on_hover_cursor(egui::CursorIcon::Crosshair);
    let usable = rect.shrink(PUCK);
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on())
    {
        let fx = ((p.x - usable.left()) / usable.width()).clamp(0.0, 1.0);
        let fy = ((p.y - usable.top()) / usable.height()).clamp(0.0, 1.0);
        *x = (fx * (steps * 2) as f32).round() as i32 - steps;
        *y = steps - (fy * (steps * 2) as f32).round() as i32;
    }
    let cols = (steps * 2) as f32;
    let at = |cx: f32, cy: f32| {
        pos2(
            usable.left() + usable.width() * cx / cols,
            usable.top() + usable.height() * cy / cols,
        )
    };
    for c in 0..=steps * 2 {
        for r in 0..=steps * 2 {
            let axis = c == steps || r == steps;
            ui.painter().circle_filled(
                at(c as f32, r as f32),
                2.5,
                theme::with_alpha(theme::text_dim(), if axis { 0.55 } else { 0.3 }),
            );
        }
    }
    let ax = ui
        .ctx()
        .animate_value_with_time(resp.id.with("x"), *x as f32, 0.12);
    let ay = ui
        .ctx()
        .animate_value_with_time(resp.id.with("y"), *y as f32, 0.12);
    let puck = at(ax + steps as f32, steps as f32 - ay);
    for ring in [3.0f32, 2.0, 1.0] {
        ui.painter().circle_filled(
            puck + vec2(0.0, ring),
            PUCK + ring * 2.0,
            theme::shade(0.16 / ring),
        );
    }
    ui.painter().circle_filled(puck, PUCK, Color32::WHITE);
}

fn band_faders(ui: &mut Ui, bands: &mut [f32; 7]) {
    const KNOB: f32 = 10.0;
    let range = crate::eq::BAND_RANGE_DB;
    let (area, _) = ui.allocate_exact_size(vec2(pad_width(ui), 200.0), Sense::hover());
    let col_w = area.width() / 7.0;
    let accent = eq_accent(ui);
    for (i, hz) in crate::eq::BANDS_HZ.iter().enumerate() {
        let col = Rect::from_min_size(
            pos2(area.left() + col_w * i as f32, area.top()),
            vec2(col_w, area.height()),
        );
        let label = if *hz < 1000.0 {
            format!("{hz}")
        } else if hz % 1000.0 == 0.0 {
            format!("{}k", hz / 1000.0)
        } else {
            format!("{:.1}k", hz / 1000.0)
        };
        let fader = Rect::from_center_size(col.center(), vec2(34.0, 150.0));
        let resp = ui.interact(
            fader,
            ui.scope_id().with(("band", i)),
            Sense::click_and_drag(),
        );
        let resp = widgets::named(resp, &format!("{label} Hz"))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let usable = fader.shrink2(vec2(0.0, KNOB));
        if let Some(p) = resp.interact_pointer_pos()
            && (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on())
        {
            let f = ((p.y - usable.top()) / usable.height()).clamp(0.0, 1.0);
            let raw = (1.0 - f * 2.0) * range;
            bands[i] = if raw.abs() < 0.6 {
                0.0
            } else {
                ((raw * 2.0).round() / 2.0).clamp(-range, range)
            };
        }
        let v = bands[i];
        let flat = v.abs() < 0.05;
        let gain = if flat {
            "0".to_owned()
        } else if v.fract().abs() < 0.05 {
            format!("{:+}", v.round() as i32)
        } else {
            format!("{v:+.1}")
        };
        ui.painter().text(
            pos2(col.center().x, fader.top() - 12.0),
            Align2::CENTER_CENTER,
            gain,
            theme::semibold(11.5),
            if flat { theme::text_dim() } else { accent },
        );
        ui.painter().text(
            pos2(col.center().x, fader.bottom() + 12.0),
            Align2::CENTER_CENTER,
            label,
            theme::regular(11.5),
            theme::text_dim(),
        );
        let track = Rect::from_center_size(usable.center(), vec2(5.0, usable.height()));
        let knob_y = usable.top() + usable.height() * (1.0 - (v / range + 1.0) / 2.0);
        ui.painter().rect_filled(track, 2.5, theme::glass(0.18));
        if !flat {
            let (a, b) = (track.center().y.min(knob_y), track.center().y.max(knob_y));
            ui.painter()
                .rect_filled(Rect::from_x_y_ranges(track.x_range(), a..=b), 2.5, accent);
        }
        ui.painter().line_segment(
            [
                pos2(track.left() - 2.5, track.center().y),
                pos2(track.right() + 2.5, track.center().y),
            ],
            egui::Stroke::new(1.0, theme::glass(0.4)),
        );
        eq_knob(ui, pos2(track.center().x, knob_y), KNOB);
    }
}

fn balance_slider(ui: &mut Ui, balance: &mut f32) {
    const KNOB: f32 = 10.0;
    let w = pad_width(ui);
    let (head, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    ui.painter().text(
        head.left_center(),
        Align2::LEFT_CENTER,
        "L",
        theme::regular(14.0),
        theme::text(),
    );
    ui.painter().text(
        head.center(),
        Align2::CENTER_CENTER,
        format!("{balance:.2}"),
        theme::regular(14.0),
        theme::text_dim(),
    );
    ui.painter().text(
        head.right_center(),
        Align2::RIGHT_CENTER,
        "R",
        theme::regular(14.0),
        theme::text(),
    );
    let (rect, resp) = ui.allocate_exact_size(vec2(w, KNOB * 2.0 + 8.0), Sense::click_and_drag());
    let resp = widgets::named(resp, "Balance").on_hover_cursor(egui::CursorIcon::PointingHand);
    let usable = rect.shrink2(vec2(KNOB, 0.0));
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on())
    {
        let raw = ((p.x - usable.left()) / usable.width()).clamp(0.0, 1.0) * 2.0 - 1.0;
        *balance = if raw.abs() < 0.04 { 0.0 } else { raw };
    }
    let track = Rect::from_center_size(usable.center(), vec2(usable.width(), 5.0));
    let knob_x = usable.left() + usable.width() * (*balance + 1.0) / 2.0;
    ui.painter().rect_filled(track, 2.5, theme::glass(0.18));
    if balance.abs() > 0.004 {
        let (a, b) = (track.center().x.min(knob_x), track.center().x.max(knob_x));
        ui.painter().rect_filled(
            Rect::from_x_y_ranges(a..=b, track.y_range()),
            2.5,
            eq_accent(ui),
        );
    }
    eq_knob(ui, pos2(knob_x, track.center().y), KNOB);
}

fn hires_sources_editor(app: &mut App, ui: &mut Ui) {
    let mut edited = false;
    let mut remove = None;
    for i in 0..app.hires_sources.len() {
        ui.horizontal(|ui| {
            let field_w = (ui.available_width() - 34.0).max(120.0);
            ui.allocate_ui_with_layout(
                vec2(field_w, 42.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(field_w);
                    if crate::ui::text_field(
                        ui,
                        "",
                        &mut app.hires_sources[i],
                        false,
                        "https://your-addon.example",
                    )
                    .changed()
                    {
                        edited = true;
                    }
                },
            );
            if widgets::icon_button(ui, icon::X, 14.0, "Remove source", false).clicked() {
                remove = Some(i);
            }
        });
        ui.add_space(6.0);
    }
    if let Some(i) = remove {
        app.hires_sources.remove(i);
        edited = true;
    }
    if edited {
        app.backend.set_hires_source(&live_sources(app));
        app.addon_search_asked = None;
        app.addon_search_results = None;
    }
    if app.hires_adding {
        let resp = crate::ui::text_field(
            ui,
            "",
            &mut app.hires_draft,
            false,
            "https://your-addon.example",
        );
        if app.hires_focus {
            resp.request_focus();
            app.hires_focus = false;
        }
        if resp.lost_focus() {
            let link = app.hires_draft.trim().to_owned();
            if !link.is_empty() && !app.hires_sources.iter().any(|s| s.trim() == link) {
                app.hires_sources.push(link);
                app.backend.set_hires_source(&live_sources(app));
                app.addon_search_asked = None;
                app.addon_search_results = None;
            }
            app.hires_draft.clear();
            app.hires_adding = false;
        }
        ui.add_space(6.0);
    } else if pill(ui, "+  Add a source", None, false).clicked() {
        app.hires_adding = true;
        app.hires_focus = true;
        app.hires_draft.clear();
    }
}

fn live_sources(app: &App) -> String {
    app.hires_sources
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn settings_downloads(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Downloads", None);
    ui.label(
        RichText::new("Download songs from their menu and play the saved files offline.")
            .font(theme::regular(13.0))
            .color(theme::text_dim()),
    );
    ui.add_space(12.0);
    settings_card(ui, |ui| {
        use crate::backend::DownloadQuality;
        setting_row(
            ui,
            "Download quality",
            Some(
                "Tries the selected quality first, then steps down if a source cannot provide it.",
            ),
            |ui| {
                let button =
                    dropdown_button(ui, app.download_quality.label(), 110.0, "Download quality");
                egui::Popup::menu(&button).show(|ui| {
                    for quality in [
                        DownloadQuality::Standard,
                        DownloadQuality::High,
                        DownloadQuality::Lossless,
                    ] {
                        if option_row(ui, quality.label(), app.download_quality == quality)
                            .clicked()
                        {
                            app.download_quality = quality;
                            app.backend.set_download_quality(quality);
                            ui.close();
                        }
                    }
                });
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Automatically download listened songs",
            Some(
                "Save each song after a qualifying listen. Older songs remain available to download from Listening History.",
            ),
            |ui| {
                toggle(
                    ui,
                    &mut app.download_listened_songs,
                    "Automatically download listened songs",
                );
            },
        );
        divider(ui);
        let folder = crate::downloads::folder().display().to_string();
        setting_row(ui, "Download folder", Some(&folder), |ui| {
            if pill(ui, "Change", None, false).clicked() {
                crate::downloads::pick_folder(ui.ctx());
            }
            ui.add_space(6.0);
            if pill(ui, "Open", Some(icon::FOLDER_OPEN), false).clicked() {
                crate::downloads::open_folder();
            }
        });
    });
}

fn settings_lyrics(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Lyrics", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Romanization",
            Some(
                "Japanese, Korean, Chinese, Cyrillic and other scripts in Latin letters. Timed with the lyrics when the source has it.",
            ),
            |ui| {
                toggle(ui, &mut app.show_roman, "Romanization");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Translation",
            Some(
                "Translated by Unison, or Google when it can't. Lyrics that ship their own translation use it.",
            ),
            |ui| {
                toggle(ui, &mut app.show_trans, "Translation");
            },
        );
        divider(ui);
        setting_row(ui, "Translate into", None, |ui| {
            let current = crate::ui::lyric_prefs::LANGUAGES
                .iter()
                .find(|(c, _)| *c == app.lyric_prefs.target)
                .map_or(app.lyric_prefs.target.as_str(), |(_, n)| n);
            let btn = dropdown_button(ui, current, 200.0, "Translate into");
            let just_opened = btn.clicked();
            egui::Popup::menu(&btn).show(|ui| {
                ui.set_width(200.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        for (code, name) in crate::ui::lyric_prefs::LANGUAGES {
                            let on = app.lyric_prefs.target == *code;
                            let row = option_row(ui, name, on);
                            if on && just_opened {
                                row.scroll_to_me(Some(egui::Align::Center));
                            }
                            if row.clicked() {
                                app.lyric_prefs.target = (*code).to_owned();
                                ui.close();
                            }
                        }
                        ui.add_space(4.0);
                    });
            });
        });
        divider(ui);
        setting_row(
            ui,
            "Text size",
            Some("Make the lyrics larger or smaller. Works on top of the theme's own size."),
            |ui| {
                let (min, max, step) = crate::ui::lyric_prefs::TEXT_SCALE;
                let v = &mut app.lyric_prefs.text_scale;
                if ui
                    .add_enabled(
                        *v < max - 0.01,
                        egui::Button::new("+").min_size(vec2(28.0, 26.0)),
                    )
                    .on_hover_text("Larger")
                    .clicked()
                {
                    *v = ((*v + step) * 10.0).round() / 10.0;
                }
                ui.label(
                    egui::RichText::new(format!("{:.0}%", *v * 100.0)).font(theme::semibold(13.0)),
                );
                if ui
                    .add_enabled(
                        *v > min + 0.01,
                        egui::Button::new("−").min_size(vec2(28.0, 26.0)),
                    )
                    .on_hover_text("Smaller")
                    .clicked()
                {
                    *v = ((*v - step) * 10.0).round() / 10.0;
                }
            },
        );
        divider(ui);
        for (title, desc, which) in [
            (
                "Timing offset",
                "Shift all lyrics later (+) or earlier (−).",
                0,
            ),
            (
                "Word-synced trim",
                "Extra shift for syllable and word-synced lyrics.",
                1,
            ),
            ("Line-synced trim", "Extra shift for line-synced lyrics.", 2),
        ] {
            setting_row(ui, title, Some(desc), |ui| {
                let v = match which {
                    0 => &mut app.lyric_prefs.global_offset,
                    1 => &mut app.lyric_prefs.word_trim,
                    _ => &mut app.lyric_prefs.line_trim,
                };
                if ui
                    .add(egui::Button::new("+").min_size(vec2(28.0, 26.0)))
                    .on_hover_text("Later")
                    .clicked()
                {
                    *v = ((*v + 0.1) * 10.0).round() / 10.0;
                }
                ui.label(
                    egui::RichText::new(format!("{:+.1} s", *v).replace("+0.0", "0.0"))
                        .font(theme::semibold(13.0)),
                );
                if ui
                    .add(egui::Button::new("−").min_size(vec2(28.0, 26.0)))
                    .on_hover_text("Earlier")
                    .clicked()
                {
                    *v = ((*v - 0.1) * 10.0).round() / 10.0;
                }
            });
            divider(ui);
        }
        setting_row(
            ui,
            "Lyrics sources",
            Some(
                "Tried in this order. Switch one off to skip it; the toolbar under the lyrics picks a different one for a single song.",
            ),
            |_| {},
        );
        let n = app.lyric_prefs.order.len();
        let mut swap: Option<(usize, usize)> = None;
        for i in 0..n {
            let (p, on) = app.lyric_prefs.order[i];
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let mut enabled = on;
            if toggle(&mut row, &mut enabled, p.name()).changed() {
                app.lyric_prefs.order[i].1 = enabled;
            }
            row.add_space(10.0);
            let kind = match p.sync() {
                crate::lyrics::SyncKind::Syllable => "syllable",
                crate::lyrics::SyncKind::Word => "word",
                crate::lyrics::SyncKind::Line => "line",
                crate::lyrics::SyncKind::Unsynced => "plain",
            };
            row.label(
                egui::RichText::new(p.name())
                    .font(theme::semibold(13.5))
                    .color(if on { theme::text() } else { theme::text_dim() }),
            );
            row.label(
                egui::RichText::new(kind)
                    .font(theme::regular(12.0))
                    .color(theme::text_dim()),
            );
            row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(i + 1 < n, egui::Button::new("↓").min_size(vec2(28.0, 24.0)))
                    .on_hover_text("Lower")
                    .clicked()
                {
                    swap = Some((i, i + 1));
                }
                if ui
                    .add_enabled(i > 0, egui::Button::new("↑").min_size(vec2(28.0, 24.0)))
                    .on_hover_text("Higher")
                    .clicked()
                {
                    swap = Some((i, i - 1));
                }
            });
        }
        if let Some((a, b)) = swap {
            app.lyric_prefs.order.swap(a, b);
        }
        ui.add_space(6.0);
    });
}

fn settings_artists(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Artist pages", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Signature service",
            Some(
                "Aveu’s artist signature service is used by default. You can replace it with another compatible endpoint.",
            ),
            |_| {},
        );
        divider(ui);
        ui.add_space(12.0);
        if crate::ui::text_field(
            ui,
            "Link",
            &mut app.signature_api,
            false,
            crate::artist_signature::DEFAULT_ENDPOINT,
        )
        .changed()
        {
            app.signature_reset();
        }
        ui.add_space(12.0);
    });
}

fn settings_appearance(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Appearance", None);
    settings_card(ui, |ui| {
        let desc = if cfg!(windows) {
            "Light or dark pages. System follows Windows' app mode. Now playing stays dark, over the album art."
        } else {
            "Light or dark pages. System follows your system's setting. Now playing stays dark, over the album art."
        };
        let mut pick = None;
        setting_row(ui, "Mode", Some(desc), |ui| {
            let btn = dropdown_button(ui, app.appearance.label(), 160.0, "Mode");
            egui::Popup::menu(&btn).show(|ui| {
                ui.set_width(160.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.add_space(4.0);
                for a in theme::Appearance::ALL {
                    if option_row(ui, a.label(), a == app.appearance).clicked() {
                        pick = Some(a);
                        ui.close();
                    }
                }
                ui.add_space(4.0);
            });
        });
        if let Some(a) = pick {
            app.appearance = a;
        }
        divider(ui);
        let mut icon_pick = None;
        let selected_icon = crate::appicon::get(app.app_icon);
        setting_row(
            ui,
            "App icon",
            Some("Choose a monochrome aveu icon. Black on white is the default."),
            |ui| {
                let btn = dropdown_button(ui, selected_icon.label, 160.0, "App icon");
                egui::Popup::menu(&btn).show(|ui| {
                    ui.set_width(160.0);
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.add_space(4.0);
                    for variant in crate::appicon::ALL {
                        if option_row(ui, variant.label, variant.id == selected_icon.id).clicked() {
                            icon_pick = Some(variant.id);
                            ui.close();
                        }
                    }
                    ui.add_space(4.0);
                });
            },
        );
        if let Some(id) = icon_pick {
            let selected = crate::appicon::save(id, app.backend.data_dir());
            app.app_icon = selected.id;
            crate::appicon::set_window_icon(selected);
            if let Some(icon) = selected.icon_data() {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Icon(Some(icon.into())));
            }
            crate::appicon::sync_shortcuts(selected.id, app.backend.data_dir());
        }
        divider(ui);
        setting_row(
            ui,
            "Expanded player volume bar",
            Some("Show a volume slider beneath the playback buttons in the expanded player."),
            |ui| {
                toggle(
                    ui,
                    &mut app.show_player_volume,
                    "Expanded player volume bar",
                );
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Live canvas player",
            Some(
                "Play available canvas clips across the expanded player, with a glass control panel.",
            ),
            |ui| {
                toggle(ui, &mut app.live_canvas, "Live canvas player");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Auto-hide player controls",
            Some(
                "Hide expanded-player controls after five seconds while playing. Move the mouse or click the artwork to show them.",
            ),
            |ui| {
                toggle(ui, &mut app.canvas_auto_hide, "Auto-hide player controls");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Animated background",
            Some("The album art slowly drifts behind everything."),
            |ui| {
                toggle(ui, &mut app.anim_bg, "Animated background");
            },
        );
        if crate::motion::supported() {
            divider(ui);
            setting_row(
                ui,
                "Animated artwork",
                Some(
                    "Animate available covers and canvas clips in the expanded player, mini player and album pages.",
                ),
                |ui| {
                    toggle(ui, &mut app.anim_canvas, "Animated artwork");
                },
            );
        }
        divider(ui);
        setting_row(
            ui,
            "Reduce animation",
            Some("Panels, menus and pages change at once instead of sliding and fading."),
            |ui| {
                if toggle(ui, &mut app.reduce_motion, "Reduce animation").changed() {
                    theme::set_reduce_motion(app.reduce_motion);
                }
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Pulse with the music",
            Some("The background swells with the beat."),
            |ui| {
                toggle(ui, &mut app.reactive_bg, "Pulse with the music");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Font",
            Some(
                "For the whole app and the lyrics. Any font installed on this PC works, e.g. one made for your language.",
            ),
            |ui| {
                if let Some(name) = font_picker(ui) {
                    theme::set_font_choice(&name);
                    app.chrome_applied = None;
                }
            },
        );
        divider(ui);
        let hidden = app.hidden_playlists.len();
        let desc = match hidden {
            0 => "Nothing hidden. Right-click a playlist in the sidebar to hide it from there.".to_owned(),
            1 => "1 playlist is hidden from the sidebar. Right-click a playlist there to hide or show it.".to_owned(),
            n => format!("{} playlists are hidden from the sidebar. Right-click a playlist there to hide or show it.", thousands(n as u64)),
        };
        setting_row(ui, "Hidden playlists", Some(&desc), |ui| {
            if hidden > 0 && pill(ui, "Show all", None, false).clicked() {
                app.hidden_playlists.clear();
            }
        });
    });
}

fn settings_window(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Window", None);
    settings_card(ui, |ui| {
        setting_row(
            ui,
            "Close to tray",
            Some(
                "Clicking × hides the window and keeps the music playing. Click the tray icon to bring it back, or right-click it to quit. If the icon never shows up, launching aveu again brings the window back; --no-tray starts a session where × quits for real.",
            ),
            |ui| {
                toggle(ui, &mut app.close_to_tray, "Close to tray");
            },
        );
        divider(ui);
        setting_row(
            ui,
            "Collapse sidebar",
            Some(
                "Show only icons in the sidebar, for narrow windows. The menu button at its top does the same.",
            ),
            |ui| {
                toggle(ui, &mut app.sidebar_collapsed, "Collapse sidebar");
            },
        );
        divider(ui);
        let api = crate::renderer::api_name();
        let title = format!("Draw with {api}");
        let desc = format!(
            "Use {api} (wgpu) instead of OpenGL. It isn't faster for this app and takes about three times the memory; try it if OpenGL draws wrong on this PC. If {api} won't start, the app goes back to OpenGL."
        );
        setting_row(ui, &title, Some(&desc), |ui| {
            if toggle(ui, &mut app.wgpu_renderer, &title).changed() {
                use crate::renderer::Renderer;
                let r = if app.wgpu_renderer {
                    Renderer::Wgpu
                } else {
                    Renderer::OpenGl
                };
                if let Err(e) = crate::renderer::save(app.backend.data_dir(), r) {
                    log::warn!("renderer: couldn't save the setting: {e}");
                }
            }
        });
        if crate::material::SUPPORTED {
            divider(ui);
            use crate::material::Material;
            let desc = if cfg!(windows) {
                "None keeps the window opaque. Mica and Acrylic use Windows 11's desktop material. Dynamic tints the background from the current cover and can pulse with playback."
            } else if cfg!(target_os = "macos") {
                "None keeps the window opaque. Window and Sidebar use macOS vibrancy. Dynamic tints the background from the current cover and can pulse with playback."
            } else {
                "None keeps the window opaque. Tinted and Translucent let your desktop show through; your compositor decides the blur. Dynamic tints the background from the current cover and can pulse with playback."
            };
            setting_row(ui, "Window material", Some(desc), |ui| {
                let active = crate::material::active();
                let button = dropdown_button(ui, active.name(), 160.0, "Window material");
                egui::Popup::menu(&button).show(|ui| {
                    ui.set_width(160.0);
                    for material in Material::ALL {
                        if option_row(ui, material.name(), active == material).clicked() {
                            if active != material {
                                crate::material::set(material);
                                if let Err(error) =
                                    crate::material::save(app.backend.data_dir(), material)
                                {
                                    log::warn!("material: couldn't save the setting: {error}");
                                }
                            }
                            ui.close();
                        }
                    }
                });
            });
        }
        if crate::ui::titlebar::custom() {
            divider(ui);
            setting_row(
                ui,
                "macOS window controls",
                Some(
                    "Show the close, minimize and maximize lights at the top left. Turn this off to use the Windows-style controls at the top right.",
                ),
                |ui| {
                    let mut enabled = crate::ui::titlebar::mac();
                    if toggle(ui, &mut enabled, "macOS window controls").changed() {
                        crate::ui::titlebar::set_mac(enabled);
                    }
                },
            );
        }
        if app.wgpu_renderer != (crate::renderer::active() == crate::renderer::Renderer::Wgpu) {
            divider(ui);
            let mut restart = false;
            setting_row(
                ui,
                "Restart to apply",
                Some("The window changes from the next start."),
                |ui| {
                    restart = pill(ui, "Restart now", None, true).clicked();
                },
            );
            if restart {
                app.restart(ui.ctx());
            }
        }
    });
}

fn settings_integrations(app: &mut App, ui: &mut Ui) {
    section_label(ui, "Rich presence", None);
    settings_card(ui, |ui| {
        discord_connection(app, ui);
    });
    section_label(ui, "Scrobbling", None);
    settings_card(ui, |ui| {
        let busy = app.lastfm_busy.load(Ordering::Relaxed);
        let desc = match &app.lastfm_user {
            Some(name) => format!("Scrobbling what you play to {name}'s profile."),
            None if busy => {
                "Allow aveu on the Last.fm page that opened in your browser.".to_owned()
            }
            None => "Scrobble what you play to your Last.fm profile.".to_owned(),
        };
        let (mut connect, mut disconnect) = (false, false);
        setting_glyph_row(ui, Some(glyphs::HISTORY), "Last.fm", Some(&desc), |ui| {
            if app.lastfm_user.is_some() {
                disconnect = pill(ui, "Disconnect", None, false).clicked();
            } else if busy {
                ui.spinner();
            } else {
                connect = pill(ui, "Connect", None, false).clicked();
            }
        });
        if connect {
            app.lastfm_sign_in();
        }
        if disconnect {
            app.lastfm_sign_out();
        }
        if app.lastfm_user.is_some() {
            divider(ui);
            setting_row(
                ui,
                "Send now playing",
                Some("Your Last.fm profile shows the song as it starts, before it's scrobbled."),
                |ui| {
                    toggle(ui, &mut app.lastfm_now_playing, "Send now playing");
                },
            );
            divider(ui);
            setting_row(
                ui,
                "Primary artist only",
                Some("Scrobble a song under its first artist, not everyone credited on it."),
                |ui| {
                    toggle(ui, &mut app.lastfm_primary_only, "Primary artist only");
                },
            );
        }
    });
}

fn discord_connection(app: &mut App, ui: &mut Ui) {
    let connected = app
        .discord
        .as_ref()
        .is_some_and(crate::discord::Discord::connected);
    let desc = if connected {
        "Connected to the Discord desktop app. Listening activity can appear on your profile."
    } else {
        "Sign in in the Discord desktop app to share your listening activity."
    };
    let mut enabled = app.discord_enabled;
    let mut open = false;
    setting_glyph_row(ui, Some(glyphs::DISCORD), "Discord", Some(desc), |ui| {
        if connected {
            toggle(ui, &mut enabled, "Discord rich presence");
        } else {
            open = pill(ui, "Open Discord", None, false).clicked();
        }
    });
    if open {
        enabled = true;
        ui.ctx()
            .open_url(egui::OpenUrl::new_tab("discord://-/channels/@me"));
    }
    if enabled != app.discord_enabled {
        app.set_discord_enabled(enabled);
    }
    if enabled && !connected {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
        setting_row(
            ui,
            "Discord rich presence",
            Some("Connect automatically when the Discord desktop app is open."),
            |ui| {
                toggle(ui, &mut enabled, "Discord rich presence");
            },
        );
        if enabled != app.discord_enabled {
            app.set_discord_enabled(enabled);
        }
    }
}

fn settings_shortcuts(ui: &mut Ui) {
    section_label(ui, "Keyboard shortcuts", None);
    settings_card(ui, |ui| {
        let keys: &[(&str, &[&str])] = &[
            ("Play / pause", &["Space"]),
            ("Next / previous song", &["Ctrl", "→ / ←"]),
            ("Volume up / down", &["Ctrl", "↑ / ↓"]),
            ("Search", &["Ctrl", "F"]),
            ("Lyrics", &["L"]),
            ("Queue", &["Q"]),
            ("Full-screen lyrics (in now playing)", &["F"]),
            ("Back / forward", &["Alt", "← / →"]),
            ("Close now playing", &["Esc"]),
        ];
        for (i, (what, combo)) in keys.iter().enumerate() {
            if i > 0 {
                divider(ui);
            }
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            ui.painter().text(
                pos2(rect.left(), rect.center().y),
                Align2::LEFT_CENTER,
                *what,
                theme::regular(14.0),
                theme::text(),
            );
            let mut x = rect.right();
            for (j, k) in combo.iter().enumerate().rev() {
                x = keycap(ui, pos2(x, rect.center().y), k) - 6.0;
                if j > 0 {
                    let plus = ui.painter().text(
                        pos2(x, rect.center().y),
                        Align2::RIGHT_CENTER,
                        "+",
                        theme::regular(13.0),
                        theme::text_dim(),
                    );
                    x = plus.left() - 6.0;
                }
            }
        }
    });
}

fn network(app: &mut App, ui: &mut Ui) {
    use crate::proxy::{self, Setting};
    let same = |a: &Setting, b: &Setting| std::mem::discriminant(a) == std::mem::discriminant(b);
    let mut pick = None;
    setting_row(
        ui,
        "Proxy",
        Some(
            "Send everything aveu fetches through a proxy: songs, lyrics, sign-in and Listen together.",
        ),
        |ui| {
            let btn = dropdown_button(ui, app.proxy_mode.label(), 220.0, "Proxy");
            egui::Popup::menu(&btn).show(|ui| {
                ui.set_width(220.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.add_space(4.0);
                for s in [
                    Setting::System,
                    Setting::Off,
                    Setting::Custom(String::new()),
                ] {
                    if option_row(ui, s.label(), same(&s, &app.proxy_mode)).clicked() {
                        pick = Some(s);
                        ui.close();
                    }
                }
                ui.add_space(4.0);
            });
        },
    );
    if let Some(s) = pick {
        app.proxy_error = None;
        *app.proxy_test.lock().unwrap() = None;
        app.proxy_mode = s.clone();
        if !matches!(s, Setting::Custom(_)) {
            match proxy::save(app.backend.data_dir(), &s) {
                Ok(()) => app.proxy_saved = s,
                Err(e) => app.proxy_error = Some(format!("{e:#}")),
            }
        }
    }
    match &app.proxy_mode {
        Setting::System => {
            divider(ui);
            let desc = match proxy::system() {
                Some(p) => format!("Windows is set to use {}.", proxy::redact(&p)),
                None => "Windows isn't set to use a proxy, so aveu connects directly.".to_owned(),
            };
            setting_row(ui, "Windows proxy", Some(&desc), |_| {});
        }
        Setting::Custom(_) => {
            divider(ui);
            ui.add_space(12.0);
            crate::ui::text_field(
                ui,
                "Address",
                &mut app.proxy_url,
                false,
                "http://127.0.0.1:8080 or socks5://user:pass@host:1080",
            );
            ui.add_space(10.0);
            let custom = Setting::Custom(app.proxy_url.trim().to_owned());
            let saved = app.proxy_saved == custom;
            let mut save = false;
            ui.horizontal(|ui| {
                save = pill(ui, if saved { "Saved" } else { "Save" }, None, !saved).clicked()
                    && !saved;
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "A password in the address is kept in Windows Credential Manager.",
                    )
                    .font(theme::regular(12.5))
                    .color(theme::text_dim()),
                );
            });
            if save {
                match proxy::save(app.backend.data_dir(), &custom) {
                    Ok(()) => {
                        app.proxy_saved = custom;
                        app.proxy_error = None;
                    }
                    Err(e) => app.proxy_error = Some(format!("{e:#}")),
                }
            }
            ui.add_space(12.0);
        }
        Setting::Off => {}
    }
    if let Some(e) = &app.proxy_error {
        ui.label(
            RichText::new(e)
                .font(theme::regular(12.5))
                .color(theme::RED),
        );
        ui.add_space(8.0);
    }
    divider(ui);
    let result = app.proxy_test.lock().unwrap().clone();
    let desc = match &result {
        Some(Some((_, msg))) => msg.clone(),
        Some(None) => "Checking…".to_owned(),
        None => "Checks that YouTube Music answers through this setting.".to_owned(),
    };
    setting_row(ui, "Test connection", Some(&desc), |ui| {
        if matches!(result, Some(None)) {
            ui.spinner();
        } else if pill(ui, "Test", None, false).clicked() {
            let s = match &app.proxy_mode {
                Setting::Custom(_) => Setting::Custom(app.proxy_url.trim().to_owned()),
                other => other.clone(),
            };
            let (slot, b) = (app.proxy_test.clone(), app.backend.clone());
            *slot.lock().unwrap() = Some(None);
            app.backend.spawn(async move {
                let out = match proxy::test(&s).await {
                    Ok(t) => (
                        true,
                        format!("Working: YouTube Music answered in {} ms.", t.as_millis()),
                    ),
                    Err(e) => (false, format!("Didn't connect: {e:#}")),
                };
                *slot.lock().unwrap() = Some(Some(out));
                b.wake();
            });
        }
    });
    if app.proxy_saved != *proxy::active() {
        divider(ui);
        let mut restart = false;
        setting_row(
            ui,
            "Restart to apply",
            Some("The new proxy setting is used from the next start."),
            |ui| {
                restart = pill(ui, "Restart now", None, true).clicked();
            },
        );
        if restart {
            app.restart(ui.ctx());
        }
    }
}

fn font_picker(ui: &mut Ui) -> Option<String> {
    let current = theme::font_choice();
    let btn = dropdown_button(
        ui,
        if current.is_empty() {
            "Theme's font"
        } else {
            &current
        },
        220.0,
        "Font",
    );
    let just_opened = btn.clicked();
    let mut picked = None;
    egui::Popup::menu(&btn).show(|ui| {
        ui.set_width(220.0);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                let mut row = |ui: &mut Ui, label: &str, value: &str| {
                    let on = current.eq_ignore_ascii_case(value);
                    let r = option_row(ui, label, on);
                    if on && just_opened {
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    if r.clicked() {
                        picked = Some(value.to_owned());
                        ui.close();
                    }
                };
                row(ui, "Theme's font", "");
                for name in theme::BUNDLED_FONTS {
                    row(ui, name, name);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Installed on this PC")
                            .font(theme::semibold(12.0))
                            .color(theme::text_faint()),
                    );
                });
                ui.add_space(4.0);
                let ctx = ui.ctx().clone();
                match theme::installed_fonts(move || ctx.request_repaint()) {
                    Some(fonts) => {
                        for f in fonts {
                            row(ui, &f.name, &f.name);
                        }
                    }
                    None => {
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("Looking for fonts…")
                                    .font(theme::regular(13.0))
                                    .color(theme::text_dim()),
                            );
                        });
                    }
                }
                ui.add_space(4.0);
            });
    });
    picked.filter(|p| *p != current)
}

pub(in crate::ui) const SYSTEM_DEFAULT: &str = "System default";

fn output_device_name(app: &App) -> String {
    if let Some(device) = app.audio.cast().and_then(|cast| cast.state().connected) {
        return device.name;
    }
    match &app.output_device {
        None => SYSTEM_DEFAULT.to_owned(),
        Some((id, name)) => match app.output_devices.iter().find(|d| d.id == *id) {
            Some(d) => d.name.clone(),
            None if app.output_devices.is_empty() => name.clone(),
            None => format!("{name} (not connected)"),
        },
    }
}

fn output_device_picker(app: &mut App, ui: &mut Ui) {
    let current = output_device_name(app);
    let casting = app.audio.cast().is_some_and(|cast| cast.active());
    let btn = dropdown_button(ui, &current, 210.0, "Output device");
    if btn.clicked() || app.output_devices.is_empty() {
        app.output_devices = crate::audio::output_devices();
    }
    let mut pick: Option<Option<(String, String)>> = None;
    egui::Popup::menu(&btn).show(|ui| {
        ui.set_width(340.0);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                if option_row(ui, SYSTEM_DEFAULT, !casting && app.output_device.is_none()).clicked()
                {
                    pick = Some(None);
                    ui.close();
                }
                for d in &app.output_devices {
                    if option_row(
                        ui,
                        &d.name,
                        !casting
                            && app
                                .output_device
                                .as_ref()
                                .is_some_and(|(id, _)| *id == d.id),
                    )
                    .clicked()
                    {
                        pick = Some(Some((d.id.clone(), d.name.clone())));
                        ui.close();
                    }
                }
                ui.add_space(4.0);
            });
    });
    if let Some(pick) = pick {
        select_output_device(app, pick);
    }
}

pub(in crate::ui) fn select_output_device(app: &mut App, pick: Option<(String, String)>) {
    if let Some(cast) = app.audio.cast().filter(|cast| cast.active()) {
        cast.disconnect(true);
    }
    app.audio.send(crate::audio::AudioCmd::SetDevice(
        pick.as_ref().map(|(id, _)| id.clone()),
    ));
    app.output_device = pick;
}

fn dropdown_button(ui: &mut Ui, value: &str, width: f32, name: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let resp = widgets::named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.12);
    ui.painter()
        .rect_filled(rect, 10.0, theme::glass(0.08 + 0.05 * h));
    widgets::text_at(
        ui,
        pos2(rect.left() + 14.0, rect.center().y - 9.0),
        value,
        theme::regular(14.0),
        theme::text(),
        rect.width() - 44.0,
    );
    let glyph = if open {
        theme::icon::CHEVRON_UP
    } else {
        theme::icon::CHEVRON_DOWN
    };
    widgets::icon_at(
        ui,
        pos2(rect.right() - 18.0, rect.center().y),
        glyph,
        15.0,
        theme::lerp_color(theme::text_dim(), theme::text(), h),
    );
    resp
}

fn option_row(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let resp = widgets::named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    if h > 0.0 || selected {
        ui.painter().rect_filled(
            rect,
            8.0,
            theme::glass(0.05 * selected as u8 as f32 + 0.08 * h),
        );
    }
    let font = if selected {
        theme::semibold(14.0)
    } else {
        theme::regular(14.0)
    };
    widgets::text_at(
        ui,
        pos2(rect.left() + 12.0, rect.center().y - 9.0),
        label,
        font,
        theme::text(),
        rect.width() - 44.0,
    );
    if selected {
        widgets::icon_at(
            ui,
            pos2(rect.right() - 16.0, rect.center().y),
            theme::icon::CHECK,
            15.0,
            theme::text(),
        );
    }
    resp
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub(in crate::ui) fn section_label(ui: &mut Ui, title: &str, value: Option<&str>) {
    ui.add_space(26.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        title.to_uppercase(),
        theme::bold(11.0),
        theme::text_dim(),
    );
    if let Some(v) = value {
        ui.painter().text(
            pos2(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            v,
            theme::semibold(11.5),
            theme::text_dim(),
        );
    }
    ui.add_space(2.0);
}

pub(in crate::ui) fn settings_card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new().show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui);
    });
}

pub(in crate::ui) fn setting_row(
    ui: &mut Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    if !setting_matches(ui, title, desc) {
        return;
    }
    glyph_row(ui, None, title, desc, control);
}

pub(in crate::ui) fn setting_glyph_row(
    ui: &mut Ui,
    glyph: Option<glyphs::Glyph>,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    if !setting_matches(ui, title, desc) {
        return;
    }
    glyph_row(ui, glyph, title, desc, control);
}

fn setting_matches(ui: &Ui, title: &str, desc: Option<&str>) -> bool {
    let in_settings = ui.ctx().data(|d| {
        d.get_temp::<bool>(egui::Id::unique("settings-view"))
            .unwrap_or(false)
    });
    let query = if in_settings {
        ui.ctx().data(|d| {
            d.get_temp::<String>(egui::Id::unique("settings-search-query"))
                .unwrap_or_default()
        })
    } else {
        String::new()
    };
    let matches = query.is_empty()
        || title.to_lowercase().contains(&query)
        || desc.is_some_and(|text| text.to_lowercase().contains(&query));
    if matches && in_settings {
        ui.ctx().data_mut(|d| {
            let id = egui::Id::unique("settings-search-matches");
            let n = d.get_temp::<usize>(id).unwrap_or(0);
            d.insert_temp(id, n + 1);
        });
    }
    matches
}

fn glyph_row(
    ui: &mut Ui,
    glyph: Option<glyphs::Glyph>,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    let w = ui.available_width();
    let indent = if glyph.is_some() { 36.0 } else { 0.0 };
    let text_w = (w - 230.0 - indent).max(200.0);
    let title_g = widgets::galley(ui, title, theme::semibold(13.5), theme::text(), text_w);
    let desc_g = desc.map(|d| {
        widgets::galley_wrapped(ui, d, theme::regular(11.5), theme::text_dim(), text_w, 3)
    });
    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let h = (text_h + 18.0).max(46.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
    let top = rect.center().y - text_h / 2.0;
    if let Some(g) = glyph {
        glyphs::draw(
            ui,
            pos2(rect.left() + 11.0, rect.center().y),
            20.0,
            g,
            theme::with_alpha(theme::text(), fade),
        );
    }
    let x = rect.left() + indent;
    ui.painter().galley(
        pos2(x, top),
        title_g.clone(),
        theme::with_alpha(theme::text(), fade),
    );
    if let Some(g) = desc_g {
        ui.painter().galley(
            pos2(x, top + title_g.size().y + 2.0),
            g,
            theme::with_alpha(theme::text_dim(), fade),
        );
    }
    let ctl = Rect::from_min_max(pos2(x + text_w + 20.0, rect.top()), rect.max);
    let mut cui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(ctl)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    control(&mut cui);
}

pub(in crate::ui) fn divider(_ui: &mut Ui) {}

pub(in crate::ui) fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), value, name)
    });
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let t = theme::anim_bool(ui.ctx(), resp.id.with("t"), value, 0.16);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let fade = if ui.is_enabled() { 1.0 } else { 0.4 };
    let off = theme::glass(0.16 + 0.06 * h);
    ui.painter().rect_filled(
        rect,
        12.0,
        theme::with_alpha(theme::lerp_color(off, theme::text(), t), fade),
    );
    let knob = pos2(
        egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t),
        rect.center().y,
    );
    let knob_c = theme::lerp_color(
        theme::text(),
        theme::lerp_color(theme::text(), Color32::BLACK, 0.92),
        t,
    );
    ui.painter()
        .circle_filled(knob + vec2(0.0, 1.0), 9.0, theme::shade(0.2 * fade));
    ui.painter()
        .circle_filled(knob, 9.0, theme::with_alpha(knob_c, fade));
    resp
}

fn seconds_slider(
    ui: &mut Ui,
    v: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    name: &str,
) -> egui::Response {
    let (lo, hi) = (*range.start(), *range.end());
    let label = |ui: &mut Ui, text: String, w: f32, font: egui::FontId, color: Color32| {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
        let g = widgets::galley(ui, &text, font, color, w);
        ui.painter().galley(
            pos2(
                rect.right() - g.size().x,
                rect.center().y - g.size().y / 2.0,
            ),
            g,
            color,
        );
    };
    label(
        ui,
        format!("{v} s"),
        34.0,
        theme::semibold(13.0),
        theme::text(),
    );
    ui.add_space(6.0);
    label(
        ui,
        format!("{hi} s"),
        26.0,
        theme::regular(12.0),
        theme::text_dim(),
    );
    let (rect, mut resp) = ui.allocate_exact_size(vec2(170.0, 26.0), Sense::click_and_drag());
    label(
        ui,
        format!("{lo} s"),
        22.0,
        theme::regular(12.0),
        theme::text_dim(),
    );
    let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 16.0, 4.0));
    let old = *v;
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        *v = (lo as f32 + t * (hi - lo) as f32).round() as u32;
    }
    if *v != old {
        resp.mark_changed();
    }
    let value = *v;
    resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), value as f64, name));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(
        ui.ctx(),
        resp.id.with("h"),
        resp.hovered() || resp.dragged(),
        0.12,
    );
    let accent = ui
        .ctx()
        .data(|d| d.get_temp::<Color32>(egui::Id::unique("accent")))
        .unwrap_or(theme::RED);
    let t = (value - lo) as f32 / (hi - lo) as f32;
    let knob = pos2(
        egui::lerp(track.left()..=track.right(), t),
        track.center().y,
    );
    ui.painter().rect_filled(track, 2.0, theme::glass(0.15));
    ui.painter().rect_filled(
        Rect::from_min_max(track.min, pos2(knob.x, track.max.y)),
        2.0,
        accent,
    );
    ui.painter()
        .circle_filled(knob + vec2(0.0, 1.0), 7.0 + h, theme::shade(0.25));
    ui.painter().circle_filled(knob, 7.0 + h, Color32::WHITE);
    resp
}

fn keycap(ui: &Ui, right: egui::Pos2, key: &str) -> f32 {
    let g = widgets::galley(ui, key, theme::semibold(12.5), theme::text(), 200.0);
    let size = vec2((g.size().x + 18.0).max(30.0), 26.0);
    let rect = Rect::from_min_size(pos2(right.x - size.x, right.y - size.y / 2.0), size);
    ui.painter().rect_filled(rect, 7.0, theme::glass(0.08));
    ui.painter().rect_stroke(
        rect,
        7.0,
        egui::Stroke::new(1.0, theme::glass(0.12)),
        egui::StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(rect.left() + 2.0, rect.bottom() - 2.0),
            pos2(rect.right() - 2.0, rect.bottom()),
        ),
        2.0,
        theme::shade(0.25),
    );
    ui.painter()
        .galley(rect.center() - g.size() / 2.0, g, theme::text());
    rect.left()
}

#[cfg(test)]
mod settings_picker_tests {
    use super::settings_pane_picker;
    use crate::theme;
    use crate::ui::SettingsPane;
    use egui::{Rect, pos2, vec2};

    #[test]
    fn compact_settings_and_onboarding_can_select_miscellaneous_without_scrolling() {
        for include_account in [true, false] {
            let ctx = egui::Context::default();
            theme::install_style(&ctx);
            theme::install_fonts(&ctx, "inter");
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(760.0, 480.0));
            let mut selected = SettingsPane::Appearance;
            let mut frame = |events| {
                let mut frame = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.add_space(200.0);
                        ui.set_max_width(480.0);
                        if let Some(pane) = settings_pane_picker(ui, selected, include_account) {
                            selected = pane;
                        }
                    },
                );
                frame.textures_delta.clear();
                frame
            };
            let click = |position, pressed| egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![]);
            let picker = pos2(100.0, 218.0);
            frame(vec![egui::Event::PointerMoved(picker), click(picker, true)]);
            frame(vec![click(picker, false)]);
            let menu = frame(vec![]);
            let miscellaneous = menu
                .shapes
                .iter()
                .find_map(|paint| {
                    let egui::Shape::Text(text) = &paint.shape else {
                        return None;
                    };
                    let bounds = text.galley.rect.translate(text.pos.to_vec2());
                    (text.galley.text() == "Miscellaneous" && paint.clip_rect.contains_rect(bounds))
                        .then_some(bounds.center())
                })
                .expect("the whole Miscellaneous menu item is visible at the minimum window size");
            frame(vec![
                egui::Event::PointerMoved(miscellaneous),
                click(miscellaneous, true),
            ]);
            frame(vec![click(miscellaneous, false)]);
            assert_eq!(selected, SettingsPane::Miscellaneous);
        }
    }
}
