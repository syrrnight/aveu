use super::*;

impl Backend {
    pub(super) async fn explore(
        &self,
        preferred_artists: &[String],
        me: bool,
    ) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let (shelves, charts) = tokio::join!(ytm::explore(api, me), ytm::charts(api));
        let shelves = shelves.unwrap_or_default();
        let charts = charts.unwrap_or(ytm::Charts {
            top: Vec::new(),
            playlists: Vec::new(),
            artists: Vec::new(),
        });
        let new = if shelves.is_empty() {
            ytm::new_albums(api, me).await.unwrap_or_default()
        } else {
            Vec::new()
        };
        anyhow::ensure!(
            !shelves.is_empty()
                || !new.is_empty()
                || !charts.top.is_empty()
                || !charts.playlists.is_empty(),
            "Explore couldn't load. Try again."
        );
        let mut seen_albums = std::collections::HashSet::new();
        let mut seen_artists = std::collections::HashSet::new();
        let albums: Vec<_> = shelves
            .iter()
            .flat_map(|s| match &s.kind {
                model::ShelfKind::Cards(c) => c.as_slice(),
                _ => &[],
            })
            .chain(new.iter())
            .filter_map(|card| {
                let Target::Album(id) = &card.target else {
                    return None;
                };
                let artist = card
                    .links
                    .first()
                    .map(|link| link.id.clone().unwrap_or_else(|| link.name.to_lowercase()))
                    .unwrap_or_else(|| card.subtitle.trim().to_lowercase());
                (seen_albums.insert(id) && (artist.is_empty() || seen_artists.insert(artist)))
                    .then(|| id.clone())
            })
            .take(14)
            .collect();
        use futures_util::{StreamExt, stream};
        let fresh_tracks = stream::iter(albums.into_iter().map(|id| async move {
            let album = ytm::album(api, &id).await.ok()?;
            album.tracks.into_iter().next()
        }))
        .buffered(6)
        .filter_map(std::future::ready)
        .collect()
        .await;
        let mut explore = Explore {
            shelves,
            new_albums: popular_new_albums(&new, &charts.artists, preferred_artists),
            charts: charts.playlists,
            top: charts.top,
            fresh_tracks,
        };
        explore.keep_distinct_tracks();
        Ok(Resp::Explore(explore))
    }

    pub(super) async fn search(&self, query: String, me: bool) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let (t, al, ar, pl) = tokio::join!(
            ytm::search_songs(api, &query, me),
            ytm::search_cards(api, &query, ytm::Filter::Albums, me),
            ytm::search_cards(api, &query, ytm::Filter::Artists, me),
            ytm::search_cards(api, &query, ytm::Filter::Playlists, me),
        );
        Ok(Resp::Search(SearchResults {
            tracks: t?,
            albums: al.unwrap_or_default(),
            artists: ar.unwrap_or_default(),
            playlists: pl.unwrap_or_default(),
            query,
        }))
    }

    pub(super) async fn search_addons(&self, query: &str) -> Result<Vec<Track>, String> {
        let clients = self.hires.read().unwrap().clone();
        if clients.is_empty() {
            return Err("Enable an add-on in Settings → Sources.".to_owned());
        }
        let results = futures_util::future::join_all(
            clients
                .iter()
                .map(|client| async { client.search_tracks(&self.http(), query).await }),
        )
        .await;
        if results.iter().all(Result::is_err) {
            return Err("The enabled add-ons could not be reached.".to_owned());
        }
        let mut rows: Vec<_> = results.into_iter().flatten().map(Vec::into_iter).collect();
        let mut seen = std::collections::HashSet::new();
        Ok((0..20)
            .flat_map(|_| {
                rows.iter_mut()
                    .filter_map(Iterator::next)
                    .collect::<Vec<_>>()
            })
            .filter(|track| seen.insert(track.id.clone()))
            .collect())
    }

    pub(super) async fn library(&self) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let (pls, albums, artists) = tokio::join!(
            ytm::saved_playlists(api),
            ytm::saved_albums(api),
            ytm::saved_artists(api)
        );
        if let (Err(error), Err(_), Err(_)) = (&pls, &albums, &artists) {
            return Err(anyhow::anyhow!("saved library didn't load: {error:#}"));
        }
        if let Err(e) = &pls {
            log::warn!("saved playlists didn't load: {e:#}");
        }
        if let Err(e) = &albums {
            log::warn!("saved albums didn't load: {e:#}");
        }
        if let Err(e) = &artists {
            log::warn!("saved artists didn't load: {e:#}");
        }
        Ok(Resp::Library(Library {
            playlists_failed: pls.is_err(),
            albums_failed: albums.is_err(),
            artists_failed: artists.is_err(),
            playlists: pls
                .map(|p| p.into_iter().filter(saved_playlist_visible).collect())
                .unwrap_or_default(),
            albums: albums.unwrap_or_default(),
            artists: artists.unwrap_or_default(),
        }))
    }

    pub(super) async fn upload(&self, files: &[PathBuf]) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let session = api
            .account()
            .ok_or_else(|| anyhow::anyhow!("sign in to upload music"))?;
        let (mut done, mut failed) = (0, Vec::new());
        for f in files {
            let name = f
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match session.upload(&self.http(), f).await {
                Ok(()) => done += 1,
                Err(e) => {
                    log::warn!("upload {name}: {e:#}");
                    failed.push(name);
                }
            }
        }
        if done > 0 {
            let this = self.clone();
            self.rt.spawn(async move {
                for wait in [20, 40, 60] {
                    tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                    if let Ok(t) = ytm::uploads(&this.api).await {
                        let _ = this.tx.send(Resp::Uploads(t));
                        this.wake();
                    }
                }
            });
        }
        Ok(Resp::Uploaded { done, failed })
    }
}

fn popular_new_albums(
    albums: &[Card],
    ranked_artists: &[String],
    preferred_artists: &[String],
) -> Vec<Card> {
    let chart_ids: std::collections::HashSet<&str> = ranked_artists
        .iter()
        .chain(preferred_artists)
        .map(String::as_str)
        .collect();
    let mut seen = std::collections::HashSet::new();
    albums
        .iter()
        .filter(|album| {
            album
                .links
                .iter()
                .any(|a| a.id.as_deref().is_some_and(|id| chart_ids.contains(id)))
        })
        .filter(|album| {
            seen.insert(match &album.target {
                Target::Album(id) => id.as_str(),
                _ => album.title.as_str(),
            })
        })
        .take(16)
        .cloned()
        .collect()
}

fn saved_playlist_visible(card: &Card) -> bool {
    card.target != Target::Playlist("SE".into())
        || card
            .subtitle
            .split_whitespace()
            .any(|w| w.parse::<u64>().is_ok_and(|n| n > 0))
}

#[cfg(test)]
mod tests {
    use super::{popular_new_albums, saved_playlist_visible};
    use crate::model::{Card, Link, Target};

    fn card(title: &str, target: Target, artist_id: Option<&str>, subtitle: &str) -> Card {
        Card {
            title: title.into(),
            subtitle: subtitle.into(),
            thumbs: vec![],
            target,
            round: false,
            links: artist_id
                .map(|id| Link {
                    name: "Artist".into(),
                    id: Some(id.into()),
                })
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn new_releases_only_include_charting_artists_and_deduplicate() {
        let album = |id: &str, artist_id: &str| {
            card(id, Target::Album(id.into()), Some(artist_id), "Album")
        };
        let albums = vec![
            album("obscure", "other"),
            album("favorite-release", "favorite"),
            album("first-release", "popular"),
            album("second-release", "popular"),
            album("first-release", "popular"),
        ];
        let found = popular_new_albums(
            &albums,
            &["popular".into(), "popular".into()],
            &["favorite".into()],
        );
        assert_eq!(
            found
                .iter()
                .map(|card| card.title.as_str())
                .collect::<Vec<_>>(),
            ["favorite-release", "first-release", "second-release"]
        );
    }

    #[test]
    fn empty_episodes_for_later_is_hidden() {
        let item = |id: &str, subtitle: &str| {
            card(
                "Episodes for later",
                Target::Playlist(id.into()),
                None,
                subtitle,
            )
        };
        assert!(!saved_playlist_visible(&item("SE", "Auto playlist")));
        assert!(!saved_playlist_visible(&item(
            "SE",
            "Auto playlist • 0 episodes"
        )));
        assert!(saved_playlist_visible(&item(
            "SE",
            "Auto playlist • 2 episodes"
        )));
        assert!(saved_playlist_visible(&item("PLcustom", "Playlist")));
    }
}
