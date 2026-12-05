use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crossbeam_channel::Sender;
use tokio::runtime::Runtime;

use crate::art::Art;
use crate::audio::{AudioCmd, AudioHandle};
use crate::lyrics::{self, LyricsSet};
use crate::model::{self, Card, Shelf, Target, Thumb, Track, sized};
use crate::stream::{self, Shared};
use crate::{hires, innertube, jsc, webmusic, ytdlp, ytm, ytmapi};

mod quality;
pub use quality::DownloadQuality;

pub enum Req {
    Home(Option<String>),
    HomeMore(String),
    ShelfMore(model::ShelfPage),
    HomePicks { shelves: Vec<Shelf>, local: Vec<Track> },
    HomePicksMore { seeds: Vec<Track>, exclude: Vec<String>, used: Vec<String> },
    HomeStation { destination: crate::top_picks::Destination, history: Vec<Track>, generation: u64 },
    MoreQuickPicks(String),
    Explore(Vec<String>),
    Moods,
    Mixes,
    Mood { browse_id: String, params: Option<String> },
    Search(String),
    AddonSearch(String),
    RadioSearch(String),
    RadioSeeds,
    YoutubeSearch(String),
    Suggest { query: String, round: u64 },
    ForgetSearch(String),
    Album { id: String, load: u64 },
    Artist(String),
    Playlist { id: String, load: u64, stream: bool },
    Library,
    LocalMusic(PathBuf),
    History,
    Uploads,
    Account,
    Channels,
    SwitchChannel { page_id: Option<String>, epoch: u64 },
    ServerQueue,
    Upload(Vec<PathBuf>),
    Download { track: Track, for_video: Option<String> },
    DownloadAll { name: String, targets: Vec<model::Target> },
    Lyrics(Track),
    Segments { video_id: String },
    LyricsExtras { video_id: String, source: String, lines: Vec<String>, lang: Option<String>, target: String },
    Art { key: String, url: String },
    AppleArtist { id: String, name: String },
    SongCover { track: Track },
    Canvas { key: String, album: String, artist: String, title: Option<String>, spotify_enabled: bool, spotify_first: bool },
    Video { id: String, height: u32 },
    VideoOf { generation: u64, track: Track },
    ArtistSignature { key: String, endpoint: String, name: String },
    Radio { seed: String, song_of: Option<Track> },
    PlayCollection { target: Target },
    Play { video_id: String, generation: u64, at: std::time::Duration, report: bool, song_of: Option<Track>, song: Option<Track>, track: Option<Track>, from: Option<String> },
    Prefetch { video_id: String, song_of: Option<Track>, track: Option<Track> },
    Like { video_id: String, like: bool },
    LikeMany { video_ids: Vec<String>, like: bool },
    Dislike(String),
    SetSubscription { channel_id: String, followed: bool },
    SyncLibraryChange(model::PendingLibraryChange),
    SyncLocalPlaylist(model::LocalPlaylist),
    CreatePlaylist { title: String, video_ids: Vec<String> },
    EditPlaylist { id: String, title: String, description: String, privacy: Option<String> },
    AddToPlaylist { playlist_id: String, video_ids: Vec<String> },
    RemoveFromPlaylist { playlist_id: String, items: Vec<(String, String)> },
    DeletePlaylist(String),
    Collaboration(String),
    SetCollaboration { info: ytm::Collaboration, change: ytm::CollabChange },
    SaveCollection { id: String, save: bool },
    SetCookie(String),
    Logout,
}

impl Req {
    fn name(&self) -> &'static str {
        match self {
            Req::Home(_) | Req::HomeMore(_) => "Loading home",
            Req::ShelfMore(_) => "Loading more shelf items",
            Req::HomePicks { .. } => "Loading top picks",
            Req::HomePicksMore { .. } => "Loading more recommendations",
            Req::HomeStation { .. } => "Starting station",
            Req::MoreQuickPicks(_) => "Loading more picks",
            Req::Explore(_) => "Loading explore",
            Req::Moods => "Loading moods",
            Req::Mixes => "Loading mixes",
            Req::Mood { .. } => "Loading the mood",
            Req::Search(_) | Req::YoutubeSearch(_) => "Search",
            Req::AddonSearch(_) => "Add-on search",
            Req::Suggest { .. } => "Suggest",
            Req::ForgetSearch(_) => "Removing the search",
            Req::Album { .. } => "Loading album",
            Req::Artist(_) => "Loading artist",
            Req::Playlist { .. } => "Loading playlist",
            Req::Library => "Loading library",
            Req::LocalMusic(_) => "Reading local music",
            Req::History => "Loading history",
            Req::Uploads => "Loading uploads",
            Req::Account => "Account",
            Req::Channels => "Channels",
            Req::SwitchChannel { .. } => "Switching channel",
            Req::ServerQueue => "Queue from other devices",
            Req::Upload(_) => "Upload",
            Req::Download { .. } | Req::DownloadAll { .. } => "Download",
            Req::Lyrics(_) => "Lyrics",
            Req::Segments { .. } => "SponsorBlock",
            Req::LyricsExtras { .. } => "Translation",
            Req::Art { .. } => "Art",
            Req::AppleArtist { .. } => "Apple artist",
            Req::Canvas { .. } => "Canvas",
            Req::Video { .. } => "Video",
            Req::VideoOf { .. } => "Finding the video",
            Req::SongCover { .. } => "Cover",
            Req::ArtistSignature { .. } => "Artist signature",
            Req::Radio { .. } | Req::RadioSearch(_) | Req::RadioSeeds => "Loading radio",
            Req::PlayCollection { .. } => "Playback",
            Req::Play { .. } => "Playback",
            Req::Prefetch { .. } => "Prefetch",
            Req::Like { .. } | Req::LikeMany { .. } => "Like",
            Req::Dislike(_) => "Dislike",
            Req::SetSubscription { .. } => "Follow artist",
            Req::SyncLibraryChange(_) => "Sync local library",
            Req::SyncLocalPlaylist(_) => "Sync local playlist",
            Req::CreatePlaylist { .. } => "Create playlist",
            Req::EditPlaylist { .. } => "Edit playlist",
            Req::AddToPlaylist { .. } => "Add to playlist",
            Req::RemoveFromPlaylist { .. } => "Remove from playlist",
            Req::DeletePlaylist(_) => "Delete playlist",
            Req::Collaboration(_) => "Loading collaboration",
            Req::SetCollaboration { .. } => "Collaboration",
            Req::SaveCollection { .. } => "Save to library",
            Req::SetCookie(_) => "Sign in",
            Req::Logout => "Sign out",
        }
    }

    fn quiet(&self) -> bool {
        matches!(self, Req::Suggest { .. } | Req::Moods | Req::Mixes | Req::Account | Req::Channels | Req::ServerQueue | Req::Art { .. } | Req::AppleArtist { .. } | Req::Canvas { .. } | Req::Video { .. } | Req::SongCover { .. } | Req::ArtistSignature { .. } | Req::Prefetch { .. } | Req::HomeMore(_) | Req::Lyrics(_) | Req::Segments { .. } | Req::LyricsExtras { .. })
    }
}

pub struct Explore {
    pub shelves: Vec<Shelf>,
    pub new_albums: Vec<Card>,
    pub charts: Vec<Card>,
    pub top: Vec<Track>,
    pub fresh_tracks: Vec<Track>,
}

pub struct SearchResults {
    pub query: String,
    pub tracks: Vec<Track>,
    pub albums: Vec<Card>,
    pub artists: Vec<Card>,
    pub playlists: Vec<Card>,
}

impl Explore {
    pub fn keep_distinct_tracks(&mut self) {
        let mut songs = std::collections::HashSet::new();
        let mut albums = std::collections::HashSet::new();
        let mut covers = std::collections::HashSet::new();
        let mut keep = |track: &Track| {
            if !songs.insert(track.id.clone()) { return false; }
            if track.music_video || track.youtube_video { return true; }
            let album = track.album.as_ref().map(|album| album.id.clone()
                .unwrap_or_else(|| format!("{}:{}", track.artist_line().to_lowercase(), album.name.to_lowercase())));
            let cover = track.thumbs.first().map(|thumb| thumb.url.split('=').next().unwrap_or_default())
                .filter(|url| url.contains("googleusercontent.com/") || url.contains("ggpht.com/"));
            if album.as_ref().is_some_and(|key| albums.contains(key)) || cover.is_some_and(|key| covers.contains(key)) {
                return false;
            }
            albums.extend(album);
            covers.extend(cover.map(str::to_owned));
            true
        };
        self.fresh_tracks.retain(&mut keep);
        self.top.retain(&mut keep);
        for shelf in &mut self.shelves {
            match &mut shelf.kind {
                model::ShelfKind::Songs { tracks, .. } => tracks.retain(&mut keep),
                model::ShelfKind::Cards(cards) => cards.retain(|card| match &card.target {
                    Target::Song(track) => keep(track),
                    _ => true,
                }),
            }
        }
    }
}

pub struct Collection {
    pub id: String,
    pub is_album: bool,
    pub save_id: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub artists: Vec<model::Link>,
    pub description: Option<String>,
    pub thumbs: Vec<Thumb>,
    pub tracks: Vec<Track>,
    pub set_ids: Vec<Option<String>>,
    pub count: Option<u64>,
    pub owned: bool,
}

impl Collection {
    pub fn byline(&self) -> String {
        match self.count {
            Some(n) if self.subtitle.is_empty() => format!("{n} songs"),
            Some(n) => format!("{} • {n} songs", self.subtitle),
            None => self.subtitle.clone(),
        }
    }

    pub fn remove_rows(&mut self, rows: &[usize]) {
        for &i in rows.iter().rev() {
            if i < self.tracks.len() {
                self.tracks.remove(i);
                if i < self.set_ids.len() {
                    self.set_ids.remove(i);
                }
                self.count = self.count.map(|n| n.saturating_sub(1));
            }
        }
    }
}

pub struct ArtistPage {
    pub id: String,
    pub name: String,
    pub banner: Vec<Thumb>,
    pub subscribers: Option<u64>,
    pub subscription: Option<Subscription>,
    pub description: Option<String>,
    pub top: Vec<Track>,
    pub top_playlist: Option<String>,
    pub albums: Vec<Card>,
    pub playlists: Vec<Card>,
    pub similar: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Subscription {
    pub channel_id: String,
    pub subscribed: bool,
}

pub struct Library {
    pub playlists: Vec<Card>,
    pub albums: Vec<Card>,
    pub artists: Vec<Card>,
    pub playlists_failed: bool,
    pub albums_failed: bool,
    pub artists_failed: bool,
}

pub struct Channels {
    pub list: Vec<ytm::Channel>,
    pub current: Option<String>,
    pub epoch: u64,
}

pub enum Resp {
    Home(ytm::HomePage),
    HomeMore(ytm::HomePage),
    ShelfMore { source: model::ShelfPage, result: Result<model::ShelfBatch, String> },
    HomePicks(Vec<crate::top_picks::Pick>),
    HomePicksMore { seeds: Vec<String>, result: Result<Vec<crate::top_picks::Pick>, String> },
    HomeStation { destination: crate::top_picks::Destination, generation: u64, tracks: Result<Vec<Track>, String> },
    QuickPicksMore { seed: String, tracks: Vec<Track> },
    Explore(Explore),
    Moods(Vec<model::MoodSection>),
    Mixes(Result<Vec<Card>, String>),
    Mood(model::MoodPage),
    Search(SearchResults),
    AddonSearch { query: String, tracks: Result<Vec<Track>, String> },
    YoutubeSearch { query: String, tracks: Result<Vec<Track>, String> },
    RadioSearch { query: String, tracks: Result<Vec<Track>, String> },
    RadioSeeds(Result<Vec<Track>, String>),
    Suggest { query: String, round: u64, terms: Vec<ytm::Suggestion> },
    Collection { load: u64, c: Collection, more: bool },
    CollectionMore { id: String, load: u64, tracks: Vec<Track>, set_ids: Vec<Option<String>>, more: bool },
    Artist(ArtistPage),
    Library(Library),
    LocalMusic { folder: PathBuf, tracks: Vec<Track> },
    History(Vec<Track>),
    Uploads(Vec<Track>),
    Account { name: Option<String>, photo: Option<String> },
    Channels(Channels),
    SwitchedChannel { page_id: Option<String>, epoch: u64, error: Option<String> },
    ServerQueue(ytm::ServerQueue),
    Uploaded { done: usize, failed: Vec<String> },
    Downloaded { title: String, path: PathBuf },
    DownloadedAll { name: String, done: usize, failed: usize },
    Lyrics { video_id: String, lyrics: LyricsSet },
    Segments { video_id: String, segments: Vec<crate::sponsorblock::Segment> },
    LyricsExtras { video_id: String, source: String, target: String, extras: crate::translate::Extras },
    Art { key: String, art: Art },
    AppleArtist { id: String, info: Option<crate::apple::Artwork> },
    SongCover { id: String, song: Option<Track> },
    Canvas { key: String, artwork: Option<crate::canvas::Artwork> },
    Video { id: String, height: u32, clip: Option<crate::motion::Clip> },
    VideoOf { generation: u64, listed: String, video: Option<Track> },
    ArtistSignature { key: String, signature: Option<crate::artist_signature::Signature> },
    Radio { seed: String, tracks: Vec<Track> },
    PlayQueue { target: Target, tracks: Vec<Track> },
    Liked { video_id: String, like: bool },
    SubscriptionChanged { channel_id: String, followed: bool, error: Option<String> },
    LibraryChangeSynced { change: model::PendingLibraryChange, error: Option<String> },
    LocalPlaylistSynced { snapshot: model::LocalPlaylist, remote_id: Option<String>, error: Option<String> },
    LikeProgress { taken: Vec<String>, done: usize, total: usize, like: bool },
    LikedMany { video_ids: Vec<String>, failed: Vec<String>, like: bool },
    PlaylistCreated { id: String, songs: usize },
    PlaylistChanged { id: String, message: &'static str },
    Collaboration(ytm::Collaboration),
    PlayError { generation: u64, msg: String },
    AudioInfo { generation: u64, info: crate::hires::Info },
    PlayingAs { generation: u64, listed: String, song: Option<Track> },
    LoggedIn(bool),
    SearchForgotten,
    Error(String),
}

impl Resp {
    fn is_account_scoped(&self) -> bool {
        matches!(
            self,
            Resp::Home(_)
                | Resp::HomeMore(_)
                | Resp::Explore(_)
                | Resp::ShelfMore { .. }
                | Resp::HomePicks(_)
                | Resp::HomePicksMore { .. }
                | Resp::HomeStation { .. }
                | Resp::QuickPicksMore { .. }
                | Resp::Suggest { .. }
                | Resp::Library(_)
                | Resp::History(_)
                | Resp::Mixes(_)
                | Resp::Uploads(_)
                | Resp::Account { .. }
                | Resp::Channels(_)
                | Resp::ServerQueue(_)
                | Resp::Liked { .. }
                | Resp::LikeProgress { .. }
                | Resp::LikedMany { .. }
                | Resp::SubscriptionChanged { .. }
                | Resp::LibraryChangeSynced { .. }
        )
    }

    fn ended(id: String, load: u64) -> Self {
        Resp::CollectionMore { id, load, tracks: Vec::new(), set_ids: Vec::new(), more: false }
    }
}

pub const LIKE_GAP: std::time::Duration = std::time::Duration::from_millis(400);

fn playlist_delta(local: &model::LocalPlaylist, remote: &Collection) -> (Vec<(String, String)>, Vec<String>) {
    let desired: std::collections::HashSet<_> = local.tracks.iter().map(|t| t.id.as_str()).collect();
    let base: std::collections::HashSet<_> = local.base_tracks.iter().map(String::as_str).collect();
    let remote_ids: std::collections::HashSet<_> = remote.tracks.iter().map(|t| t.id.as_str()).collect();
    let remove = remote.tracks.iter().enumerate().filter(|(_, t)| base.contains(t.id.as_str()) && !desired.contains(t.id.as_str()))
        .filter_map(|(i, t)| remote.set_ids.get(i)?.as_ref().map(|set| (t.id.clone(), set.clone()))).collect();
    let add = local.tracks.iter().filter(|t| !remote_ids.contains(t.id.as_str())).map(|t| t.id.clone()).collect();
    (remove, add)
}

async fn sync_local_playlist(api: &ytmapi::Api, playlist: &model::LocalPlaylist, remote_id: &mut Option<String>) -> anyhow::Result<()> {
    let epoch = api.epoch();
    let check = || -> anyhow::Result<()> {
        anyhow::ensure!(api.epoch() == epoch && api.library_scope().is_some_and(|(account, profile)| playlist.account_id.as_deref() == Some(account.as_str()) && playlist.profile_id == profile), "the active YouTube Music account changed");
        Ok(())
    };
    check()?;
    if playlist.deleted {
        if let Some(id) = remote_id { ytm::delete_playlist(api, id).await?; }
        return Ok(());
    }
    if remote_id.is_none() { *remote_id = Some(ytm::create_playlist(api, &playlist.title, None).await?); }
    let id = remote_id.as_deref().unwrap();
    check()?;
    ytm::edit_playlist(api, id, &playlist.title, &playlist.description, None).await?;
    let remote = ytm::playlist(api, id, true, None).await?;
    let (remove, add) = playlist_delta(playlist, &remote);
    for chunk in remove.chunks(50) { check()?; ytm::remove_videos(api, id, chunk).await?; }
    for chunk in add.chunks(50) { check()?; ytm::add_videos(api, id, chunk).await?; }
    Ok(())
}

pub static LIKES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub const LIKE_WAIT: std::time::Duration = std::time::Duration::from_millis(1500);

async fn like_one(api: &ytmapi::Api, id: &str, like: bool) -> bool {
    for tries in 0..3 {
        match tokio::time::timeout(LIKE_WAIT, ytm::set_like(api, id, like)).await {
            Ok(Ok(())) => return true,
            Ok(Err(e)) => log::debug!("like={like} {id}: {e:#}"),
            Err(_) => {
                log::debug!("like={like} {id}: no answer in {LIKE_WAIT:?}; sending it again");
                continue;
            }
        }
        if tries < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }
    false
}

pub async fn like_many(api: &ytmapi::Api, ids: Vec<String>, like: bool, mut progress: impl FnMut(Option<&str>, usize)) -> (Vec<String>, Vec<String>) {
    let epoch = api.epoch();
    let _turn = match LIKES.try_lock() {
        Ok(turn) => turn,
        Err(_) => {
            progress(None, 0);
            LIKES.lock().await
        }
    };
    if api.epoch() != epoch {
        log::info!("likes: {} not sent, the account or channel changed while they waited", ids.len());
        return (Vec::new(), ids);
    }
    let total = ids.len();
    let mut failed = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let taken = like_one(api, id, like).await;
        if !taken {
            failed.push(id.clone());
        }
        progress(taken.then_some(id.as_str()), i + 1);
        tokio::time::sleep(LIKE_GAP).await;
    }
    let (mut before, mut stuck) = (usize::MAX, 0);
    for round in 0..10 {
        if total < 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let listed: std::collections::HashSet<String> = match ytm::playlist(api, "LM", true, None).await {
            Ok(lm) => lm.tracks.into_iter().map(|t| t.id).collect(),
            Err(e) => {
                log::warn!("checking likes: {e:#}");
                break;
            }
        };
        let left: Vec<String> = ids.iter().filter(|id| listed.contains(*id) != like && !failed.contains(*id)).cloned().collect();
        log::debug!("like={like} check {round}: Liked Music lists {}, {} of {total} not taken yet", listed.len(), left.len());
        if left.is_empty() {
            break;
        }
        stuck = if left.len() < before { 0 } else { stuck + 1 };
        before = left.len();
        if stuck == 2 || round == 9 {
            if !like {
                failed.extend(left);
            }
            break;
        }
        for id in &left {
            like_one(api, id, like).await;
            tokio::time::sleep(LIKE_GAP).await;
        }
    }
    let done: Vec<String> = ids.into_iter().filter(|id| !failed.contains(id)).collect();
    (done, failed)
}

type StreamSlot = Arc<std::sync::Mutex<Option<(String, Arc<Shared>)>>>;
type SongCell = Arc<tokio::sync::OnceCell<Option<Track>>>;

const PLAY_SONG_WAIT: std::time::Duration = std::time::Duration::from_millis(2500);
const PREFETCH_SONG_WAIT: std::time::Duration = PLAY_SONG_WAIT;
const HIRES_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
const PREFETCH_HEADROOM_BYTES: u64 = 2 * 1024 * 1024;
const PREFETCH_POLL: std::time::Duration = std::time::Duration::from_millis(200);

#[derive(Clone)]
pub struct Backend {
    rt: Arc<Runtime>,
    api: Arc<ytmapi::Api>,
    tx: Sender<Resp>,
    audio: AudioHandle,
    wake: Arc<dyn Fn() + Send + Sync>,
    data_dir: PathBuf,
    lyrics: Arc<lyrics::Client>,
    translate: Arc<crate::translate::Client>,
    prefetched: StreamSlot,
    current: StreamSlot,
    jsc: Arc<jsc::Solver>,
    premium: Arc<tokio::sync::Mutex<Result<bool, Option<std::time::Instant>>>>,
    hq: Arc<std::sync::atomic::AtomicBool>,
    hires: Arc<std::sync::RwLock<Vec<Arc<hires::Client>>>>,
    atmos: Arc<std::sync::atomic::AtomicBool>,
    reverted: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    upgrading: Arc<std::sync::Mutex<Option<u64>>>,
    automix_attempted: Arc<std::sync::Mutex<Option<u64>>>,
    songs: Arc<std::sync::Mutex<std::collections::HashMap<String, SongCell>>>,
    offline_only: Arc<std::sync::atomic::AtomicBool>,
    youtube_disabled: Arc<std::sync::atomic::AtomicBool>,
    download_quality: Arc<std::sync::RwLock<DownloadQuality>>,
}

impl Backend {
    pub fn new(
        storage: PathBuf,
        tx: Sender<Resp>,
        audio: AudioHandle,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> anyhow::Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("net")
            .enable_all()
            .build()?;
        std::fs::create_dir_all(&storage)?;
        let data_dir = storage;
        let http = crate::proxy::http();
        let lyrics = Arc::new(lyrics::Client::new(http.clone(), &data_dir));
        let translate = Arc::new(crate::translate::Client::new(http, &data_dir));
        let jsc = Arc::new(jsc::Solver::new(&data_dir));
        let api = Arc::new(ytmapi::Api::new(&data_dir));
        if crate::proxy::needs_relay()
            && let Err(e) = rt.block_on(crate::proxy::start_relay())
        {
            log::warn!("proxy relay: {e:#}");
        }
        let backend = Self { rt: Arc::new(rt), api, tx, audio, wake, prefetched: Default::default(), current: Default::default(), data_dir, lyrics, translate, jsc, premium: Arc::new(tokio::sync::Mutex::new(Err(None))), hq: Default::default(), hires: Default::default(), atmos: Default::default(), reverted: Default::default(), upgrading: Default::default(), automix_attempted: Default::default(), songs: Default::default(), offline_only: Default::default(), youtube_disabled: Default::default(), download_quality: Default::default() };
        backend.audio.init_cast(backend.rt.handle().clone(), backend.http(), backend.wake.clone());
        backend.keep_signed_in();
        Ok(backend)
    }

    fn keep_signed_in(&self) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(10 * 60);
        let this = self.clone();
        self.rt.spawn(async move {
            loop {
                tokio::time::sleep(EVERY).await;
                if this.api.account().is_some() && !this.is_offline_only() {
                    this.api.ensure_visitor().await;
                    match this.api.rotate().await {
                        Ok(()) => log::debug!("session cookies refreshed"),
                        Err(e) if e.is::<webmusic::Revoked>() => this.check_session().await,
                        Err(e) => log::info!("refreshing session cookies failed: {e:#}"),
                    }
                }
            }
        });
    }

    async fn check_session(&self) {
        static CHECKING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _one = CHECKING.lock().await;
        if self.api.account().is_none() || self.is_offline_only() {
            return;
        }
        for attempt in 0..2 {
            if let Err(e) = self.api.rotate().await {
                log::info!("rotating cookies while checking the session: {e:#}");
            }
            let Some(account) = self.api.account() else { return };
            match self.api.session_from_cookie(&account.cookie).await {
                Ok(_) => return,
                Err(e) if e.is::<ytmapi::NotSignedIn>() => {
                    log::warn!("signed-in session looks signed out ({}): {e:#}", if attempt == 0 { "checking again in a minute" } else { "twice" });
                    if attempt == 0 {
                        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    }
                }
                Err(e) => {
                    log::info!("couldn't check the session: {e:#}");
                    return;
                }
            }
        }
        log::warn!("signed-in session no longer valid");
        self.forget_session().await;
        let _ = self.tx.send(Resp::LoggedIn(false));
        let _ = self.tx.send(Resp::Error("Your YouTube sign-in expired. Sign in again to get your library back".into()));
        self.wake();
    }

    async fn switch_channel(&self, page_id: Option<String>, epoch: u64) -> anyhow::Result<u64> {
        let _likes = LIKES.try_lock().map_err(|_| anyhow::anyhow!("Wait until the likes going through are done"))?;
        let mut premium = self.premium.lock().await;
        let epoch = self.api.switch_channel(page_id, epoch)?;
        *premium = Err(None);
        drop(premium);
        self.warm_signed_in();
        log::info!("switched channel");
        Ok(epoch)
    }

    async fn forget_session(&self) {
        self.api.sign_out();
        *self.premium.lock().await = Err(None);
        let profile = self.login_profile();
        let _ = tokio::task::spawn_blocking(move || crate::login::forget(&profile)).await;
    }

    pub fn api(&self) -> Arc<ytmapi::Api> {
        self.api.clone()
    }

    pub fn set_offline_only(&self, enabled: bool) {
        self.offline_only.store(enabled, Ordering::Relaxed);
        if enabled {
            if let Some((_, stream)) = self.current.lock().unwrap().as_ref()
                && !stream.is_complete()
            {
                stream.cancel();
            }
            if let Some((_, stream)) = self.prefetched.lock().unwrap().take()
                && !stream.is_complete()
            {
                stream.cancel();
            }
        }
    }

    fn is_offline_only(&self) -> bool {
        self.offline_only.load(Ordering::Relaxed)
    }

    pub fn http(&self) -> reqwest::Client {
        crate::proxy::http()
    }

    pub fn spawn<F: Future<Output = ()> + Send + 'static>(&self, f: F) -> tokio::task::JoinHandle<()> {
        self.rt.spawn(f)
    }

    pub fn wake(&self) {
        (self.wake)()
    }

    pub fn request(&self, req: Req) {
        let (what, quiet) = (req.name(), req.quiet());
        let play_gen = match &req {
            Req::Play { generation, .. } => Some(*generation),
            _ => None,
        };
        let collection = match &req {
            Req::Album { id, load } | Req::Playlist { id, load, .. } => Some((id.clone(), *load)),
            _ => None,
        };
        let this = self.clone();
        let t0 = std::time::Instant::now();
        let epoch = self.api.epoch();
        let task = self.rt.spawn(async move {
            let r = this.handle(req).await;
            log::debug!("{what}: done in {:?}", t0.elapsed());
            r
        });
        let this = self.clone();
        self.rt.spawn(async move {
            let resp = match task.await {
                Ok(resp) => resp,
                Err(e) if e.is_panic() => {
                    log::error!("{what}: request panicked");
                    match play_gen {
                        Some(generation) => Some(Resp::PlayError { generation, msg: "YouTube didn't respond properly".into() }),
                        None => (!quiet).then(|| Resp::Error(format!("{what} failed: YouTube didn't respond properly"))),
                    }
                }
                Err(_) => None,
            };
            if let Some((id, load)) = collection
                && !matches!(resp, Some(Resp::Collection { .. } | Resp::CollectionMore { .. }))
            {
                let _ = this.tx.send(Resp::ended(id, load));
            }
            let resp = resp.filter(|r| {
                let stale = this.api.epoch() != epoch && r.is_account_scoped();
                if stale {
                    log::debug!("{what}: answer for the previous account or channel dropped");
                }
                !stale
            });
            if let Some(resp) = resp {
                let _ = this.tx.send(resp);
                this.wake();
            }
            if this.api.take_signed_out() {
                this.check_session().await;
            }
        });
    }

    async fn handle(&self, req: Req) -> Option<Resp> {
        if self.is_offline_only() && !allowed_during_offline(&req) {
            return (!req.quiet()).then(|| Resp::Error(
                "Offline Only is on. Downloaded songs can play; turn it off to use online features.".into(),
            ));
        }
        let api = &*self.api;
        let me = self.is_logged_in();
        let (what, quiet) = (req.name(), req.quiet());
        let res: anyhow::Result<Option<Resp>> = async {
            Ok(Some(match req {
                Req::Home(params) => Resp::Home(ytm::home(api, params.as_deref(), me).await?),
                Req::HomeMore(token) => Resp::HomeMore(ytm::home_more(api, &token, me).await?),
                Req::ShelfMore(source) => {
                    let result = ytm::shelf_more(api, &source, me).await.map_err(|e| format!("{e:#}"));
                    Resp::ShelfMore { source, result }
                }
                Req::HomePicks { shelves, local } => Resp::HomePicks(crate::top_picks::build(api, &shelves, &local, me).await),
                Req::HomePicksMore { seeds, exclude, used } => {
                    let (seeds, result) = crate::top_picks::more(api, seeds, exclude, used, me).await;
                    Resp::HomePicksMore { seeds, result }
                }
                Req::HomeStation { destination, history, generation } => {
                    let tracks = crate::top_picks::queue(api, &destination, &history, me).await.map_err(|e| format!("{e:#}"));
                    Resp::HomeStation { destination, generation, tracks }
                }
                Req::MoreQuickPicks(seed) => {
                    let tracks = ytm::radio(api, &seed, me, 0).await?;
                    Resp::QuickPicksMore { seed, tracks }
                }
                Req::Explore(preferred_artists) => self.explore(&preferred_artists, me).await?,
                Req::Moods => {
                    let mut sections = ytm::moods(api, me).await?;
                    let _ = self.tx.send(Resp::Moods(sections.clone()));
                    self.wake();
                    ytm::mood_art(api, &mut sections, me).await;
                    Resp::Moods(sections)
                }
                Req::Mixes => Resp::Mixes(ytm::mixed_for_you(api).await.map_err(|e| format!("{e:#}"))),
                Req::Mood { browse_id, .. } if browse_id == ytm::PODCASTS => Resp::Mood(ytm::podcasts(api, me).await?),
                Req::Mood { browse_id, params } => Resp::Mood(ytm::mood_page(api, &browse_id, params.as_deref(), me).await?),
                Req::Search(query) => self.search(query, me).await?,
                Req::AddonSearch(query) => Resp::AddonSearch { tracks: self.search_addons(&query).await, query },
                Req::RadioSearch(query) => {
                    let tracks = ytm::search_songs(api, &query, me).await.map_err(|e| format!("{e:#}"));
                    Resp::RadioSearch { query, tracks }
                }
                Req::RadioSeeds => {
                    let tracks = ytm::search_songs(api, "popular songs", false).await.map_err(|e| format!("{e:#}"));
                    Resp::RadioSeeds(tracks)
                }
                Req::YoutubeSearch(query) => Resp::YoutubeSearch { tracks: ytm::youtube_search(api, &query).await.map_err(|e| format!("{e:#}")), query },
                Req::Suggest { query, round } => {
                    let terms = ytm::suggestions(api, &query, me).await?.into_iter().take(8).collect();
                    Resp::Suggest { query, round, terms }
                }
                Req::ForgetSearch(token) => {
                    ytm::forget_search(api, &token).await?;
                    Resp::SearchForgotten
                }
                Req::Album { id, load } => Resp::Collection { load, c: ytm::album(api, &id).await?, more: false },
                Req::Playlist { id, load, stream: false } => Resp::Collection { load, c: ytm::playlist(api, &id, me, None).await?, more: false },
                Req::Playlist { id, load, stream: true } => self.stream_playlist(id, load, me).await?,
                Req::Artist(id) => Resp::Artist(ytm::artist(api, &id).await?),
                Req::Library => self.library().await?,
                Req::LocalMusic(folder) => {
                    let scan = folder.clone();
                    let tracks = tokio::task::spawn_blocking(move || crate::downloads::local_media_in(&scan)).await?;
                    Resp::LocalMusic { folder, tracks }
                }
                Req::History => Resp::History(ytm::history(api).await?),
                Req::Uploads => Resp::Uploads(ytm::uploads(api).await?),
                Req::Account => {
                    let (name, photo) = ytm::account(api).await?;
                    Resp::Account { name, photo }
                }
                Req::Channels => {
                    let epoch = api.epoch();
                    let list = ytm::channels(api).await?;
                    Resp::Channels(Channels { list, current: api.account().and_then(|a| a.channel().map(str::to_owned)), epoch })
                }
                Req::SwitchChannel { page_id, epoch } => match self.switch_channel(page_id.clone(), epoch).await {
                    Ok(epoch) => Resp::SwitchedChannel { page_id, epoch, error: None },
                    Err(e) => {
                        log::warn!("switching channel failed: {e:#}");
                        Resp::SwitchedChannel { page_id, epoch, error: Some(e.to_string()) }
                    }
                },
                Req::ServerQueue => match ytm::server_queue(api).await? {
                    Some(q) => Resp::ServerQueue(q),
                    None => return Ok(None),
                },
                Req::Upload(files) => self.upload(&files).await?,
                Req::Lyrics(track) => {
                    let video_id = track.id.clone();
                    Resp::Lyrics { lyrics: self.lyrics_for(&track).await, video_id }
                }
                Req::Segments { video_id } => {
                    let segments = crate::sponsorblock::segments(&self.http(), &video_id).await?;
                    Resp::Segments { video_id, segments }
                }
                Req::LyricsExtras { video_id, source, lines, lang, target } => {
                    let key = format!("{video_id}_{source}");
                    let Some(extras) = self.translate.extras(&key, &lines, lang.as_deref(), &target).await else { return Ok(None) };
                    Resp::LyricsExtras { video_id, source, target, extras }
                }
                Req::Art { key, url } => {
                    let url = model::sized(&url, 2 * crate::art::SIZE);
                    let bytes = self.http().get(&url).send().await?.error_for_status()?.bytes().await?;
                    let art = tokio::task::spawn_blocking(move || crate::art::process(&bytes)).await??;
                    Resp::Art { key, art }
                }
                Req::AppleArtist { id, name } => {
                    let info = crate::apple::artist(&self.http(), &name).await;
                    log::info!("apple artist '{name}': {}", match &info {
                        Some(a) => match &a.logo {
                            Some(l) => format!("'{}' wordmark {}x{}", a.name, l.w, l.h),
                            None => format!("'{}' in type (no wordmark)", a.name),
                        },
                        None => "no answer".to_owned(),
                    });
                    Resp::AppleArtist { id, info }
                }
                Req::SongCover { track } => {
                    let premium = match self.api.account() {
                        Some(session) => self.is_premium(&session).await,
                        None => false,
                    };
                    let song = match premium {
                        true => ytm::paired_song(&self.api, &track.id).await.ok().flatten(),
                        false => ytm::cover_song(&self.api, &track).await.ok().flatten(),
                    };
                    log::info!("cover for '{}': {}", track.title, song.as_ref().map_or("none".to_owned(), |s| format!("'{}'", s.title)));
                    Resp::SongCover { id: track.id, song }
                }
                Req::Canvas { key, album, artist, title, spotify_enabled, spotify_first } => {
                    let http = self.http();
                    let album = Some(album.as_str()).filter(|a| !a.is_empty());
                    let artwork = crate::canvas::resolve(&http, self.data_dir(), title.as_deref(), &artist, album, spotify_enabled, spotify_first).await;
                    log::info!("canvas for '{}': {:?}", title.as_deref().or(album).unwrap_or_default(), artwork.as_ref().map(|a| a.source));
                    Resp::Canvas { key, artwork }
                }
                Req::Video { id, height } => {
                    let clip = self.video_file(&id, height).await.inspect_err(|e| log::warn!("video {id}: {e:#}")).ok();
                    Resp::Video { id, height, clip }
                }
                Req::VideoOf { generation, track } => {
                    let video = ytm::video_of(&self.api, &track).await?;
                    log::info!("video of '{}': {}", track.title, video.as_ref().map_or("none", |v| v.id.as_str()));
                    Resp::VideoOf { generation, listed: track.id, video }
                }
                Req::ArtistSignature { key, endpoint, name } => {
                    let signature = crate::artist_signature::lookup(&self.http(), &endpoint, &name).await;
                    log::info!("artist signature: {}", match &signature {
                        Some(s) => format!("found one for '{name}' ({}x{})", s.width, s.height),
                        None => format!("none for '{name}'"),
                    });
                    Resp::ArtistSignature { key, signature }
                }
                Req::Radio { seed, song_of } => {
                    let song = self.song_version(&seed, song_of.as_ref(), PREFETCH_SONG_WAIT).await;
                    let from = song.as_ref().map_or(&seed, |s| &s.id);
                    let mut tracks = ytm::radio(api, from, false, 50).await?;
                    tracks.retain(|t| t.id != *from);
                    Resp::Radio { seed, tracks }
                }
                Req::PlayCollection { target } => {
                    let tracks = match &target {
                        Target::Album(id) => ytm::album(api, id).await?.tracks,
                        Target::Playlist(id) => ytm::playlist(api, id, me, None).await?.tracks,
                        Target::Artist(id) => ytm::artist(api, id).await?.top,
                        Target::Song(t) => vec![t.clone()],
                    };
                    Resp::PlayQueue { target, tracks }
                }
                Req::Download { track: t, for_video } => {
                    let path = self.download(&t, for_video).await?;
                    Resp::Downloaded { title: t.title, path }
                }
                Req::DownloadAll { name, targets } => {
                    let mut tracks = Vec::new();
                    let mut collections = Vec::new();
                    for target in targets {
                        let c = match &target {
                            model::Target::Album(id) => ytm::album(api, id).await,
                            model::Target::Playlist(id) => ytm::playlist(api, id, me, None).await,
                            model::Target::Song(track) => {
                                tracks.push(track.clone());
                                continue;
                            }
                            _ => continue,
                        };
                        match c {
                            Ok(c) => {
                                tracks.extend(c.tracks.iter().cloned());
                                collections.push(c);
                            }
                            Err(e) => log::warn!("download all {target:?}: {e:#}"),
                        }
                    }
                    let mut seen = std::collections::HashSet::new();
                    tracks.retain(|t| crate::downloads::path(&t.id).is_none()
                        && crate::downloads::local_path(&t.id).is_none() && seen.insert(t.id.clone()));
                    let results = futures_util::future::join_all(tracks.iter().map(|t| self.download(t, None))).await;
                    for collection in collections {
                        if let Err(error) = crate::downloads::save_collection(collection) {
                            log::warn!("Saving downloaded collection: {error:#}");
                        }
                    }
                    let failed = results.iter().filter(|r| r.is_err()).count();
                    Resp::DownloadedAll { name, done: results.len() - failed, failed }
                }
                Req::Play { video_id, generation, at, report, song_of, song, track, from } => match self.start_playback(&video_id, song_of.as_ref(), song, track.as_ref(), generation, at, report, from.as_deref()).await {
                    Ok(()) => return Ok(None),
                    Err(e) => Resp::PlayError { generation, msg: format!("{e:#}") },
                },
                Req::Prefetch { video_id, song_of, track } => {
                    self.prefetch(video_id, song_of, track).await?;
                    return Ok(None);
                }
                Req::Like { video_id, like } => {
                    ytm::set_like(api, &video_id, like).await?;
                    Resp::Liked { video_id, like }
                }
                Req::LikeMany { video_ids, like } => self.like_many(video_ids, like).await?,
                Req::Dislike(video_id) => {
                    ytm::dislike(api, &video_id).await?;
                    Resp::Liked { video_id, like: false }
                }
                Req::SetSubscription { channel_id, followed } => {
                    match ytm::set_subscription(api, &channel_id, followed).await {
                        Ok(()) => Resp::SubscriptionChanged { channel_id, followed, error: None },
                        Err(error) => Resp::SubscriptionChanged { channel_id, followed, error: Some(format!("{error:#}")) },
                    }
                }
                Req::SyncLibraryChange(change) => {
                    let error = match self.api.library_scope() {
                        Some((account, profile)) if change.account_id.as_deref() == Some(account.as_str()) && change.profile_id.as_deref() == profile.as_deref() => {
                            match apply_library_change(api, &change).await {
                                Ok(()) => None,
                                Err(error) => Some(format!("{error:#}")),
                            }
                        }
                        _ => Some("the active YouTube Music account changed".to_owned()),
                    };
                    Resp::LibraryChangeSynced { change, error }
                }
                Req::CreatePlaylist { title, video_ids } => {
                    let id = match video_ids.as_slice() {
                        [] => ytm::create_playlist(api, &title, None).await?,
                        [one] => ytm::create_playlist(api, &title, Some(one)).await?,
                        many => ytm::create_playlist_with(api, &title, many).await?,
                    };
                    Resp::PlaylistCreated { id, songs: video_ids.len() }
                }
                Req::SyncLocalPlaylist(snapshot) => {
                    let mut remote_id = snapshot.remote_id.clone();
                    let error = sync_local_playlist(api, &snapshot, &mut remote_id).await.err().map(|e| format!("{e:#}"));
                    Resp::LocalPlaylistSynced { snapshot, remote_id, error }
                }
                Req::EditPlaylist { id, title, description, privacy } => {
                    ytm::edit_playlist(api, &id, &title, &description, privacy.as_deref()).await?;
                    Resp::PlaylistChanged { id, message: "Playlist updated" }
                }
                Req::AddToPlaylist { playlist_id, video_ids } => {
                    ytm::add_videos(api, &playlist_id, &video_ids).await?;
                    Resp::PlaylistChanged { id: playlist_id, message: "Added to playlist" }
                }
                Req::RemoveFromPlaylist { playlist_id, items } => {
                    ytm::remove_videos(api, &playlist_id, &items).await?;
                    Resp::PlaylistChanged { id: playlist_id, message: "Removed from playlist" }
                }
                Req::DeletePlaylist(id) => {
                    ytm::delete_playlist(api, &id).await?;
                    Resp::PlaylistChanged { id, message: "Playlist deleted" }
                }
                Req::Collaboration(id) => Resp::Collaboration(ytm::collaboration(api, &id).await?),
                Req::SetCollaboration { info, change } => {
                    ytm::set_collaboration(api, &info, change).await?;
                    Resp::Collaboration(ytm::collaboration(api, &info.playlist_id).await?)
                }
                Req::SaveCollection { id, save } => {
                    ytm::save_collection(api, &id, save).await?;
                    Resp::PlaylistChanged { id, message: if save { "Saved to library" } else { "Removed from library" } }
                }
                Req::SetCookie(input) => {
                    self.set_cookie(&input).await?;
                    *self.premium.lock().await = Err(None);
                    self.warm_signed_in();
                    log::info!("signed in");
                    Resp::LoggedIn(true)
                }
                Req::Logout => {
                    self.forget_session().await;
                    Resp::LoggedIn(false)
                }
            }))
        }
        .await;
        res.unwrap_or_else(|e| {
            log::warn!("{what} failed: {e:#}");
            (!quiet).then(|| Resp::Error(format!("{what} failed: {e}")))
        })
    }

    async fn explore(&self, preferred_artists: &[String], me: bool) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let (shelves, charts) = tokio::join!(ytm::explore(api, me), ytm::charts(api));
        let shelves = shelves.unwrap_or_default();
        let charts = charts.unwrap_or(ytm::Charts { top: Vec::new(), playlists: Vec::new(), artists: Vec::new() });
        let new = if shelves.is_empty() { ytm::new_albums(api, me).await.unwrap_or_default() } else { Vec::new() };
        anyhow::ensure!(!shelves.is_empty() || !new.is_empty() || !charts.top.is_empty() || !charts.playlists.is_empty(), "Explore couldn't load. Try again.");
        let mut seen_albums = std::collections::HashSet::new();
        let mut seen_artists = std::collections::HashSet::new();
        let albums: Vec<_> = shelves.iter().flat_map(|s| match &s.kind { model::ShelfKind::Cards(c) => c.as_slice(), _ => &[] })
            .chain(new.iter())
            .filter_map(|card| {
                let Target::Album(id) = &card.target else { return None };
                let artist = card.links.first().map(|link| link.id.clone().unwrap_or_else(|| link.name.to_lowercase()))
                    .unwrap_or_else(|| card.subtitle.trim().to_lowercase());
                (seen_albums.insert(id) && (artist.is_empty() || seen_artists.insert(artist))).then(|| id.clone())
            })
            .take(14).collect();
        use futures_util::{StreamExt, stream};
        let fresh_tracks = stream::iter(albums.into_iter().map(|id| async move {
            let album = ytm::album(api, &id).await.ok()?;
            album.tracks.into_iter().next()
        }))
            .buffered(6).filter_map(std::future::ready).collect().await;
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

    async fn search(&self, query: String, me: bool) -> anyhow::Result<Resp> {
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

    async fn search_addons(&self, query: &str) -> Result<Vec<Track>, String> {
        let clients = self.hires.read().unwrap().clone();
        if clients.is_empty() {
            return Err("Enable an add-on in Settings → Sources.".to_owned());
        }
        let results = futures_util::future::join_all(clients.iter().map(|client| async {
            client.search_tracks(&self.http(), query).await
        })).await;
        if results.iter().all(Result::is_err) {
            return Err("The enabled add-ons could not be reached.".to_owned());
        }
        let mut rows: Vec<_> = results.into_iter().flatten().map(Vec::into_iter).collect();
        let mut seen = std::collections::HashSet::new();
        Ok((0..20).flat_map(|_| rows.iter_mut().filter_map(Iterator::next).collect::<Vec<_>>())
            .filter(|track| seen.insert(track.id.clone())).collect())
    }

    async fn library(&self) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let (pls, albums, artists) = tokio::join!(ytm::saved_playlists(api), ytm::saved_albums(api), ytm::saved_artists(api));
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
            playlists: pls.map(|p| p.into_iter().filter(saved_playlist_visible).collect()).unwrap_or_default(),
            albums: albums.unwrap_or_default(),
            artists: artists.unwrap_or_default(),
        }))
    }

    async fn upload(&self, files: &[PathBuf]) -> anyhow::Result<Resp> {
        let api = &*self.api;
        let session = api.account().ok_or_else(|| anyhow::anyhow!("sign in to upload music"))?;
        let (mut done, mut failed) = (0, Vec::new());
        for f in files {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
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

    async fn prefetch(&self, video_id: String, song_of: Option<Track>, track: Option<Track>) -> anyhow::Result<()> {
        let generation = self.audio.status.wanted_gen.load(Ordering::Relaxed);
        let song = self.song_version(&video_id, song_of.as_ref(), PREFETCH_SONG_WAIT).await;
        let meta = song.clone().or_else(|| song_of.clone()).or_else(|| track);
        let video_id = song.map_or(video_id, |s| s.id);
        let playing = self.current.lock().unwrap().as_ref().map(|(_, s)| s.clone());
        if let Some(s) = playing {
            while self.audio.status.wanted_gen.load(Ordering::Relaxed) == generation
                && !s.download_finished()
                && s.buffered_ahead_bytes() < PREFETCH_HEADROOM_BYTES
                && s.error().is_none()
            {
                tokio::time::sleep(PREFETCH_POLL).await;
            }
        }
        if self.audio.status.wanted_gen.load(Ordering::Relaxed) != generation
            || self.prefetched.lock().unwrap().as_ref().is_some_and(|(id, _)| *id == video_id)
        {
            return Ok(());
        }
        log::debug!("prefetch {video_id}");
        let shared = self.open_stream(&video_id, true, meta.as_ref()).await?;
        if let Some((_, old)) = self.prefetched.lock().unwrap().replace((video_id, shared)) {
            old.cancel();
        }
        Ok(())
    }

    async fn lyrics_for(&self, t: &Track) -> LyricsSet {
        let artist = t.artist_line();
        let query = lyrics::Query {
            video_id: &t.id,
            song: &t.title,
            artist: &artist,
            album: t.album.as_ref().map(|a| a.name.as_str()),
            duration: match t.duration {
                Some(d) => Some(d),
                None => self.stream_duration(&t.id).await,
            },
        };
        let mut set = self.lyrics.fetch(&query).await.unwrap_or_else(|e| {
            log::warn!("lyrics failed: {e:#}");
            LyricsSet::default()
        });
        if let Ok(fail) = std::env::var("AVEU_LYRICS_FAIL") {
            set.sources.retain(|l| !fail.split(',').any(|k| k.trim() == l.provider.key()));
        }
        set
    }

    async fn stream_duration(&self, video_id: &str) -> Option<u32> {
        for _ in 0..150 {
            let ms = self.current.lock().unwrap().as_ref().filter(|(id, _)| id == video_id).map(|(_, s)| s.duration_ms);
            let ms = ms.filter(|ms| *ms > 0).or_else(|| self.audio.status.duration().map(|d| d.as_millis() as u64));
            if let Some(ms) = ms.filter(|ms| *ms > 0) {
                return Some((ms / 1000) as u32);
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        log::info!("lyrics: no duration for {video_id}");
        None
    }

    async fn set_cookie(&self, cookie: &str) -> anyhow::Result<()> {
        let cookie = cookie.trim();
        anyhow::ensure!(!cookie.is_empty(), "no youtube.com cookies found");
        let session = self.api.session_from_cookie(cookie).await.inspect_err(|e| {
            let names: Vec<&str> = cookie.split(';').filter_map(|kv| kv.trim().split('=').next()).take(40).collect();
            log::warn!("cookie sign-in rejected: {e:#}; cookie names: {names:?}");
        })?;
        self.api.sign_in(session);
        let profile = self.login_profile();
        let _ = tokio::task::spawn_blocking(move || crate::login::forget(&profile)).await;
        Ok(())
    }

    async fn start_playback(&self, listed: &str, song_of: Option<&Track>, carried: Option<Track>, track: Option<&Track>, generation: u64, at: std::time::Duration, report: bool, from: Option<&str>) -> anyhow::Result<()> {
        let t0 = std::time::Instant::now();
        let was_carried = carried.is_some();
        let mut song = if self.is_offline_only() {
            carried
                .filter(|song| crate::downloads::path(&song.id).is_some() || crate::downloads::local_path(&song.id).is_some())
                .or_else(|| crate::downloads::song_for(listed))
        } else {
            match carried {
                Some(song) => Some(song),
                None => self.song_version(listed, song_of, PLAY_SONG_WAIT).await,
            }
        };
        let meta = song.clone().or_else(|| song_of.cloned()).or_else(|| track.cloned());
        if self.audio.status.wanted_gen.load(Ordering::Relaxed) != generation {
            return Ok(());
        }
        let mut video_id = song.as_ref().map_or(listed, |s| s.id.as_str()).to_owned();
        anyhow::ensure!(
            !self.is_offline_only() || crate::downloads::path(&video_id).is_some() || crate::downloads::local_path(&video_id).is_some(),
            "This media file is no longer available on this device",
        );
        let prefetched = self.prefetched.lock().unwrap().take();
        let reverted = self.reverted.lock().unwrap().contains(&video_id);
        let replay = self.current.lock().unwrap().take().filter(|(id, s)| !reverted && *id == video_id && s.info.is_none() && s.is_complete()).map(|(_, s)| s);
        let ready = match prefetched {
            Some((id, s)) if id == video_id => Some(s),
            other if replay.is_some() => {
                *self.prefetched.lock().unwrap() = other;
                replay
            }
            other => {
                if let Some((_, s)) = other {
                    s.cancel();
                }
                None
            }
        };
        let shared = match ready {
            Some(s) => {
                log::debug!("play {video_id} (gen {generation}): using buffered stream");
                s
            }
            None => {
                if self.audio.status.wanted_gen.load(Ordering::Relaxed) != generation {
                    return Ok(());
                }
                match self.open_stream(&video_id, false, meta.as_ref()).await {
                    Ok(s) => s,
                    Err(e) if song.is_some() => {
                        log::warn!("{listed}'s song {video_id} won't play ({e:#}); playing the music video");
                        (song, video_id) = (None, listed.to_owned());
                        if was_carried {
                            let _ = self.tx.send(Resp::PlayingAs { generation, listed: listed.to_owned(), song: None });
                        }
                        self.open_stream(listed, false, None).await?
                    }
                    Err(e) => return Err(e),
                }
            }
        };
        let fallback = song.is_some().then(|| (self.clone(), listed.to_owned(), report, video_id.clone()));
        if let Some(song) = song {
            log::info!("play {listed} as its song {video_id}");
            if !was_carried {
                let _ = self.tx.send(Resp::PlayingAs { generation, listed: listed.to_owned(), song: Some(song) });
                (self.wake)();
            }
        }
        let video_id = video_id.as_str();
        let at = from.map_or(at, |from| self.api.version_position(from, video_id, at));
        {
            let mut current = self.current.lock().unwrap();
            if self.audio.status.wanted_gen.load(Ordering::Acquire) != generation {
                shared.cancel();
                return Ok(());
            }
            *current = Some((video_id.to_owned(), shared.clone()));
        }
        log::debug!("play {video_id} (gen {generation}): stream open in {:?}", t0.elapsed());

        if !self.is_offline_only() && let Some(cast) = self.audio.cast().filter(|cast| cast.active()) {
            let track = meta.clone().ok_or_else(|| anyhow::anyhow!("No track metadata for casting"))?;
            cast.load(track, shared, at, generation).await?;
            if !video_id.starts_with("addon:") && report && self.is_logged_in() && reports_plays() && !self.is_offline_only() {
                let this = self.clone();
                let id = video_id.to_owned();
                self.rt.spawn(async move {
                    if let Ok(watch) = ytm::report_play(&this.api, &id).await { this.report_watchtime(&id, generation, watch).await; }
                });
            }
            return Ok(());
        }

        let audio = self.audio.clone();
        let tx = self.tx.clone();
        let wake = self.wake.clone();
        let seek = !at.is_zero();
        let shared2 = shared.clone();
        let eligible = |track: &Track| track.id == video_id && !track.music_video && !track.youtube_video;
        let upgrade = meta.as_ref().filter(|track| track.id == video_id && shared.info.is_none() && crate::downloads::path(video_id).is_none()).cloned();
        let automix_track = meta.filter(eligible);
        let this = self.clone();
        let report = (!video_id.starts_with("addon:") && report && self.is_logged_in() && reports_plays() && !self.is_offline_only()).then(|| (self.clone(), video_id.to_owned()));
        let open = move || -> anyhow::Result<crate::audio::TrackDecoder> {
            let mut d = stream::decoder(shared.clone(), seek).map_err(|error|
                shared.error().map_or(error, |cause| anyhow::anyhow!("Unable to load audio: {cause}"))
            )?;
            if seek {
                rodio::Source::try_seek(&mut d, at).map_err(|e| anyhow::anyhow!("seek: {e}"))?;
            }
            Ok(d)
        };
        tokio::task::spawn_blocking(move || match open() {
            Ok(decoder) => {
                log::debug!("play gen {generation}: decoder ready at {at:?} in {:?}", t0.elapsed());
                if let Some(mut info) = shared2.info.clone() {
                    info.sample_rate = Some(rodio::Source::sample_rate(&decoder).get());
                    info.channels = Some(rodio::Source::channels(&decoder).get() as u8);
                    let _ = tx.send(Resp::AudioInfo { generation, info });
                    wake();
                }
                audio.send(AudioCmd::Start { generation, decoder, shared: shared2, at });
                if let Some(track) = upgrade {
                    this.check_quality_upgrade(generation, track);
                }
                if let Some(track) = automix_track {
                    this.analyze_automix(generation, track);
                }
                if let Some((this, id)) = report.filter(|_| audio.status.wanted_gen.load(Ordering::Relaxed) == generation) {
                    let rt = this.rt.clone();
                    rt.spawn(async move {
                        match ytm::report_play(&this.api, &id).await {
                            Ok(w) => {
                                log::debug!("reported play of {id}");
                                this.report_watchtime(&id, generation, w).await;
                            }
                            Err(e) => log::warn!("couldn't report play of {id}: {e:#}"),
                        }
                    });
                }
            }
            Err(e) => match fallback {
                Some((this, listed, report, from)) => {
                    log::warn!("{listed}'s song won't start ({e}); playing the music video");
                    let _ = tx.send(Resp::PlayingAs { generation, listed: listed.clone(), song: None });
                    this.request(Req::Play { video_id: listed, generation, at, report, song_of: None, song: None, track: None, from: Some(from) });
                    wake();
                }
                None => {
                    let _ = tx.send(Resp::PlayError { generation, msg: format!("decode: {e}") });
                    wake();
                }
            },
        });
        Ok(())
    }

    async fn report_watchtime(&self, id: &str, generation: u64, w: ytm::Watchtime) {
        let epoch = self.api.epoch();
        let status = &self.audio.status;
        let started = std::time::Instant::now();
        let mut flush = w.flush_at.iter().copied();
        let mut due = flush.next().unwrap_or(w.flush_every);
        let pos = || status.position().as_secs_f64();
        let (mut from, mut at) = (pos(), pos());
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let gone = status.wanted_gen.load(Ordering::Relaxed) != generation;
            if !gone {
                let now = pos();
                if now < at || now > at + 5.0 {
                    from = now;
                }
                at = now;
            }
            let elapsed = started.elapsed().as_secs();
            if !gone && elapsed < due {
                continue;
            }
            if self.api.epoch() != epoch {
                log::debug!("stopped reporting listening time of {id}: the account or channel changed");
                return;
            }
            if at > from || gone {
                if let Err(e) = ytm::report_watchtime(&self.api, &w, from, at, started.elapsed().as_secs_f64(), gone).await {
                    log::warn!("couldn't report listening time of {id}: {e:#}");
                }
                from = at;
            }
            if gone {
                log::debug!("reported listening time of {id}");
                return;
            }
            due = flush.next().unwrap_or(due + w.flush_every);
        }
    }

    async fn song_version(&self, listed: &str, song_of: Option<&Track>, wait: std::time::Duration) -> Option<Track> {
        let video = song_of.filter(|t| t.id == listed && t.music_video)?;
        if crate::downloads::path(listed).is_some() {
            return None;
        }
        if let Some(song) = crate::downloads::song_for(listed) {
            return Some(song);
        }
        let start = std::time::Instant::now();
        let premium = match self.api.account() {
            Some(session) => {
                let this = self.clone();
                let check = tokio::spawn(async move { this.is_premium(&session).await });
                tokio::time::timeout(wait, check).await.is_ok_and(|p| p.unwrap_or(false))
            }
            None => false,
        };
        if !premium && (video.duration.is_none() || video.artists.is_empty()) {
            return None;
        }
        let cell = {
            let mut songs = self.songs.lock().unwrap();
            let key = format!("{listed} {premium}");
            match songs.get(&key) {
                Some(cell) => cell.clone(),
                None => {
                    if songs.len() >= 1000 {
                        songs.retain(|_, c| !c.initialized());
                    }
                    songs.entry(key).or_default().clone()
                }
            }
        };
        let (this, video) = (self.clone(), video.clone());
        let lookup = tokio::spawn(async move {
            cell.get_or_try_init(|| async {
                let found = this.look_up_song(&video, premium).await?;
                match &found {
                    Some(s) => log::info!("song version of {} \"{}\": {} \"{}\"", video.id, video.title, s.id, s.title),
                    None => log::info!("song version of {} \"{}\": none found", video.id, video.title),
                }
                anyhow::Ok(found)
            })
            .await
            .cloned()
        });
        match tokio::time::timeout(wait.saturating_sub(start.elapsed()), lookup).await {
            Ok(Ok(Ok(found))) => found,
            Ok(Ok(Err(e))) => {
                log::debug!("song version of {listed}: {e:#}");
                None
            }
            Ok(Err(e)) => {
                log::debug!("song version of {listed}: lookup stopped: {e}");
                None
            }
            Err(_) => {
                log::debug!("song version of {listed}: not found in {wait:?}, playing the music video");
                None
            }
        }
    }

    async fn look_up_song(&self, video: &Track, _premium: bool) -> anyhow::Result<Option<Track>> {
        if self.api.account().is_some() {
            match ytm::paired_song(&self.api, &video.id).await {
                Ok(Some(found)) => return Ok(Some(found)),
                Ok(None) => {},
                Err(e) => log::debug!("song pair of {}: {e:#}; searching instead", video.id),
            }
        }
        ytm::searched_song(&self.api, video).await
    }

    async fn open_stream(&self, video_id: &str, prefetch: bool, track: Option<&Track>) -> anyhow::Result<Arc<Shared>> {
        let id = video_id.to_owned();
        if let Some(shared) = tokio::task::spawn_blocking(move || crate::downloads::open(&id)).await? {
            return Ok(shared);
        }
        anyhow::ensure!(!self.is_offline_only(), "Download this song before using Offline Only mode");
        let (source, s) = self.resolve_audio(video_id, false, track.filter(|track| (!prefetch || video_id.starts_with("addon:")) && track.id == video_id)).await?;
        if let Some(data) = s.data {
            return Ok(Shared::from_bytes_with_format(data, s.duration_ms, s.loudness_db, s.format, s.info));
        }
        let shared = Shared::new(s.size, s.duration_ms, s.loudness_db, s.format.clone(), s.info, prefetch);
        self.rt.spawn(stream::download(
            self.http(),
            s.url,
            s.user_agent,
            shared.clone(),
            Some(self.refresher(source, video_id, s.format, s.size, track.cloned())),
            s.ranging,
        ));
        Ok(shared)
    }

    async fn resolve_audio(&self, video_id: &str, best: bool, track: Option<&Track>) -> anyhow::Result<(Source, ResolvedStream)> {
        if video_id.starts_with("addon:") {
            return match self.resolve_from(Source::HiRes, video_id, track).await {
                Ok(stream) => Ok((Source::HiRes, stream)),
                Err(error) => {
                    let sources = self.hires.read().unwrap().clone();
                    let Some(track) = track.filter(|track| sources.iter().any(|source| source.owns(&track.id))) else {
                        return Err(error);
                    };
                    let Some(duration) = track.duration else { return Err(error) };
                    let mut recording = track.clone();
                    recording.id.clear();
                    self.from_hires(&sources, &recording, None, Some(u64::from(duration) * 1000)).await
                        .map(|stream| (Source::HiRes, stream)).ok_or(error)
                }
            };
        }
        match self.resolve_youtube(video_id, best).await {
            Ok(stream) => Ok(stream),
            Err(error) => {
                let Some(track) = track else { return Err(error) };
                let Some(stream) = self.find_hires(track).await else { return Err(error) };
                Ok((Source::HiRes, stream))
            }
        }
    }

    fn refresher(&self, source: Source, video_id: &str, format: stream::Format, size: u64, track: Option<Track>) -> stream::Refresh {
        let (this, id) = (self.clone(), video_id.to_owned());
        Arc::new(move || {
            let (this, id, track) = (this.clone(), id.clone(), track.clone());
            let format = format.clone();
            Box::pin(async move {
                let s = this.resolve_from(source, &id, track.as_ref()).await?;
                anyhow::ensure!(s.format == format && s.size == size, "the stream changed format or size");
                Ok(s.url)
            })
        })
    }

    async fn download(&self, t: &Track, for_video: Option<String>) -> anyhow::Result<PathBuf> {
        let quality = *self.download_quality.read().unwrap();
        static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
        let _slot = SLOTS.acquire().await?;
        let mut selected = None;
        for attempt in quality.fallback_order().iter().copied() {
            let youtube = match attempt {
                _ if t.id.starts_with("addon:") => None,
                DownloadQuality::Standard => {
                    let source = Source::VisionOs(innertube::AudioTier::Standard);
                    self.resolve_from(source, &t.id, None).await.ok().map(|stream| (source, stream))
                }
                DownloadQuality::High => self.resolve_youtube(&t.id, true).await.ok(),
                DownloadQuality::Lossless => None,
            };
            let found = if let Some(stream) = youtube {
                Some(stream)
            } else {
                let sources = self.hires.read().unwrap().clone();
                self.from_hires(&sources, t, Some(attempt), None).await.map(|stream| (Source::HiRes, stream))
            };
            if let Some((source, stream)) = found {
                selected = Some((source, stream, attempt));
                break;
            }
        }
        let (source, s, selected_quality) = if let Some(selected) = selected {
            selected
        } else {
            let tried = quality.fallback_order().iter().map(|quality| quality.label()).collect::<Vec<_>>().join(" → ");
            anyhow::bail!("No source could provide a playable download; tried {tried}")
        };
        if selected_quality != quality {
            log::info!(
                "{} unavailable for {}; saving at {} quality instead",
                quality.label(), t.id, selected_quality.label(),
            );
        }
        log::info!("download {}: {} bytes from {source:?}", t.id, s.size);
        let audio = if let Some(data) = s.data {
            data
        } else {
            let shared = Shared::new(s.size, s.duration_ms, s.loudness_db, s.format.clone(), s.info, false);
            let refresh = match source {
                Source::HiRes => {
                    let (this, track, format, size) = (self.clone(), t.clone(), s.format, s.size);
                    let refresh: stream::Refresh = Arc::new(move || {
                        let (this, track, format) = (this.clone(), track.clone(), format.clone());
                        Box::pin(async move {
                            let sources = this.hires.read().unwrap().clone();
                            let next = this.from_hires(&sources, &track, Some(selected_quality), None).await.ok_or_else(|| anyhow::anyhow!("The download is no longer available"))?;
                            anyhow::ensure!(next.format == format && next.size == size, "The download stream changed format or size");
                            Ok(next.url)
                        })
                    });
                    refresh
                }
                _ => self.refresher(source, &t.id, s.format, s.size, None),
            };
            stream::download(self.http(), s.url, s.user_agent, shared.clone(), Some(refresh), s.ranging).await;
            if let Some(e) = shared.error() {
                anyhow::bail!("{e}");
            }
            shared.bytes().ok_or_else(|| anyhow::anyhow!("the download stopped early"))?
        };
        let cover = match model::pick(&t.thumbs, 120).map(|u| sized(u, 1200)) {
            Some(url) => async { self.http().get(url).send().await?.error_for_status()?.bytes().await }.await.ok().map(|b| b.to_vec()),
            None => None,
        };
        let (t, duration_ms, loudness) = (t.clone(), s.duration_ms, s.loudness_db);
        tokio::task::spawn_blocking(move || crate::downloads::save(&t, &audio, duration_ms, loudness, cover, for_video)).await?
    }

    async fn resolve_youtube(&self, video_id: &str, best: bool) -> anyhow::Result<(Source, ResolvedStream)> {
        anyhow::ensure!(!self.youtube_disabled.load(Ordering::Relaxed), "YouTube Music playback is off and no enabled add-on has this track");
        if best
            && !self.jsc.ready()
            && let Some(session) = self.api.account()
            && self.is_premium(&session).await
            && let Err(e) = self.jsc.warm(&self.http()).await
        {
            log::warn!("solver warm-up failed: {e:#}");
        }
        let solver_ready = self.jsc.ready();
        if best && !solver_ready && self.api.account().is_some() && !self.known_not_premium() {
            log::info!("{video_id}: solver not ready yet, standard quality for now");
            self.warm_signed_in();
        }
        if best
            && solver_ready
            && let Some(session) = self.api.account()
            && self.is_premium(&session).await
        {
            match self.resolve_from(Source::WebMusic, video_id, None).await {
                Ok(s) => return Ok((Source::WebMusic, s)),
                Err(e) => log::warn!("high quality stream failed for {video_id} ({e:#}); using standard quality"),
            }
        }
        let tier = if best { innertube::AudioTier::Aac } else { innertube::AudioTier::Startup };
        let source = Source::VisionOs(tier);
        match self.resolve_from(source, video_id, None).await {
            Ok(s) => Ok((source, s)),
            Err(e) if needs_account(&e) => {
                log::info!("{video_id} needs a signed-in player ({e:#})");
                let session = self.api.account().ok_or_else(|| anyhow::anyhow!("sign in to play this song"))?;
                if self.is_premium(&session).await {
                    match self.resolve_from(Source::WebMusic, video_id, None).await {
                        Ok(s) => return Ok((Source::WebMusic, s)),
                        Err(e) => log::warn!("web music player failed ({e:#}); using yt-dlp"),
                    }
                }
                Ok((Source::YtDlp, self.resolve_from(Source::YtDlp, video_id, None).await?))
            }
            Err(e) => Err(e),
        }
    }

    async fn resolve_from(&self, source: Source, video_id: &str, track: Option<&Track>) -> anyhow::Result<ResolvedStream> {
        anyhow::ensure!(matches!(source, Source::HiRes) || !self.youtube_disabled.load(Ordering::Relaxed), "YouTube Music playback is off in Sources");
        let plain = |s: innertube::Stream, ua: &str| ResolvedStream {
            url: s.url,
            size: s.size,
            duration_ms: s.duration_ms,
            user_agent: ua.to_owned(),
            loudness_db: s.loudness_db,
            format: stream::Format::from_opus(s.opus),
            info: None,
            ranging: stream::Ranging::Query,
            data: None,
        };
        Ok(match source {
            Source::VisionOs(tier) => plain(self.visionos_stream(video_id, tier).await?, innertube::UA),
            Source::WebMusic => {
                let session = self.api.account().ok_or_else(|| anyhow::anyhow!("signed out"))?;
                plain(session.audio_stream(&self.http(), &self.jsc, video_id).await?, webmusic::UA)
            }
            Source::YtDlp => {
                let session = self.api.account().ok_or_else(|| anyhow::anyhow!("sign in to play this song"))?;
                let s = ytdlp::resolve(&self.http(), &self.data_dir, &session.cookie, video_id).await?;
                self.api.keep(&session, s.replaced.iter().map(String::as_str));
                ResolvedStream { url: s.url, size: s.size, duration_ms: s.duration_ms, user_agent: s.user_agent, loudness_db: None, format: stream::Format::Aac, info: None, ranging: stream::Ranging::Header, data: None }
            }
            Source::HiRes => {
                let track = track.ok_or_else(|| anyhow::anyhow!("no song to look up"))?;
                let sources = self.hires.read().unwrap().clone();
                anyhow::ensure!(!sources.is_empty(), "no hi-res source is set");
                self.from_hires(&sources, track, None, None).await.ok_or_else(|| anyhow::anyhow!("no hi-res source has a copy"))?
            }
        })
    }

    async fn from_hires(
        &self, sources: &[Arc<hires::Client>], track: &Track, quality: Option<DownloadQuality>,
        upgrade_duration: Option<u64>,
    ) -> Option<ResolvedStream> {
        let atmos = self.atmos.load(Ordering::Relaxed);
        let mut tasks = tokio::task::JoinSet::new();
        for client in sources.iter().filter(|client| !track.id.starts_with("addon:") || client.owns(&track.id)) {
            let (http, track, client) = (self.http(), track.clone(), client.clone());
            tasks.spawn(async move {
                let found = client.find(&http, &track, atmos, upgrade_duration.is_some(), |stream| {
                    quality.is_none_or(|quality| quality.accepts(&stream.info))
                        && upgrade_duration.is_none_or(|expected| {
                            stream.duration_ms > 0 && expected.abs_diff(stream.duration_ms) <= 2_000
                        })
                }).await;
                (client, found)
            });
        }

        let deadline = tokio::time::Instant::now() + HIRES_WAIT;
        let mut best = None;
        while let Ok(Some(joined)) = tokio::time::timeout_at(deadline, tasks.join_next()).await {
            match joined {
                Ok((_, Ok(Some(found)))) => {
                    let is_final = upgrade_duration.is_none() || found.info.atmos;
                    if best.as_ref().is_none_or(|current: &hires::Stream| found.info.playback_rank() > current.info.playback_rank()) {
                        best = Some(found);
                    }
                    if is_final { break; }
                }
                Ok((client, Ok(None))) => log::info!("hi-res {}: no copy of \"{}\"", client.host(), track.title),
                Ok((client, Err(e))) => log::info!("hi-res {}: {e:#}", client.host()),
                Err(e) => log::info!("hi-res: a lookup stopped: {e}"),
            }
        }
        best.map(|found| ResolvedStream {
            url: found.url,
            size: found.size,
            duration_ms: found.duration_ms,
            user_agent: hires::USER_AGENT.to_owned(),
            loudness_db: None,
            format: found.format,
            info: Some(found.info),
            ranging: stream::Ranging::Header,
            data: found.data,
        })
    }

    pub fn warm_signed_in(&self) {
        let this = self.clone();
        self.rt.spawn(async move {
            let Some(session) = this.api.account() else { return };
            if this.is_premium(&session).await
                && let Err(e) = this.jsc.warm(&this.http()).await
            {
                log::warn!("solver warm-up failed: {e:#}");
            }
        });
    }

    fn known_not_premium(&self) -> bool {
        self.premium.try_lock().is_ok_and(|p| matches!(*p, Ok(false)))
    }

    async fn is_premium(&self, session: &webmusic::Session) -> bool {
        const PREMIUM_RETRY: std::time::Duration = std::time::Duration::from_secs(300);
        let mut premium = self.premium.lock().await;
        match *premium {
            Ok(p) => return p,
            Err(Some(at)) if at.elapsed() < PREMIUM_RETRY => return false,
            Err(_) => {}
        }
        match session.is_premium(&self.http()).await {
            Ok(p) => {
                log::info!("account has Premium: {p}");
                *premium = Ok(p);
                p
            }
            Err(e) => {
                log::warn!("Premium check failed: {e:#}");
                *premium = Err(Some(std::time::Instant::now()));
                false
            }
        }
    }

    async fn video_file(&self, id: &str, height: u32) -> anyhow::Result<crate::motion::Clip> {
        anyhow::ensure!(!self.youtube_disabled.load(Ordering::Relaxed), "YouTube Music playback is off in Sources");
        let dir = std::env::temp_dir().join("aveu-video");
        let path = dir.join(format!("{id}-{height}.mp4"));
        if path.exists() {
            return Ok(crate::motion::Clip::read(path));
        }
        let vd = self.api.visitor_data(false).await?;
        let (url, size) = innertube::video_stream(&self.http(), id, &vd, height).await?;
        let shared = stream::Shared::new(size, 0, None, stream::Format::Aac, None, false);
        stream::download(self.http(), url, innertube::UA.to_owned(), shared.clone(), None, stream::Ranging::Query).await;
        let mut bytes = shared.bytes().ok_or_else(|| anyhow::anyhow!("download incomplete"))?;
        crate::motion::drop_edit_lists(&mut bytes);
        std::fs::create_dir_all(&dir)?;
        let mut old: Vec<_> = std::fs::read_dir(&dir)?.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        old.sort();
        for (_, p) in old.iter().rev().skip(2) {
            let _ = std::fs::remove_file(p);
        }
        std::fs::write(&path, bytes)?;
        log::info!("video {id}: {:.1} MB saved", size as f64 / 1e6);
        Ok(crate::motion::Clip::read(path))
    }

    async fn visionos_stream(&self, video_id: &str, tier: innertube::AudioTier) -> anyhow::Result<innertube::Stream> {
        let vd = self.api.visitor_data(false).await?;
        match innertube::audio_stream(&self.http(), video_id, &vd, tier).await {
            Ok(s) => Ok(s),
            Err(e) if needs_account(&e) => Err(e),
            Err(e) => {
                log::info!("visionOS player: {e:#}; retrying with new visitor data");
                let vd = self.api.visitor_data(true).await?;
                innertube::audio_stream(&self.http(), video_id, &vd, tier).await
            }
        }
    }

    pub fn login_profile(&self) -> PathBuf {
        self.data_dir.join("webview")
    }

    pub fn report_error(&self, msg: String) {
        let _ = self.tx.send(Resp::Error(msg));
        self.wake();
    }

    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }

    pub fn set_high_quality(&self, on: bool) {
        self.hq.store(on, Ordering::Relaxed);
    }

    pub fn set_prefer_atmos(&self, on: bool) {
        self.atmos.store(on, Ordering::Relaxed);
    }

    pub fn revert_quality(&self, video_id: &str) {
        self.reverted.lock().unwrap().insert(video_id.to_owned());
    }

    pub fn analyze_automix(&self, generation: u64, track: Track) {
        if !self.audio.status.automix_enabled()
            || track.music_video
            || track.youtube_video
            || self.audio.status.wanted_gen.load(Ordering::Acquire) != generation
        {
            return;
        }
        let Some((id, shared)) = self.current.lock().unwrap().as_ref().filter(|(id, _)| id == &track.id).cloned() else { return };
        let mut attempted = self.automix_attempted.lock().unwrap();
        if *attempted == Some(generation) {
            return;
        }
        *attempted = Some(generation);
        drop(attempted);

        let this = self.clone();
        self.rt.spawn(async move {
            let result: anyhow::Result<crate::automix::Guidance> = async {
                let models = crate::automix::ensure_models(&this.http(), &this.data_dir).await?;
                if this.audio.status.wanted_gen.load(Ordering::Acquire) != generation {
                    anyhow::bail!("playback changed while automix models were downloading");
                }
                tokio::task::spawn_blocking(move || crate::automix::analyze(shared, &models)).await?
            }.await;
            match result {
                Ok(guidance) if this.audio.status.set_ai_guidance(generation, guidance.bpm, guidance.mix_ms) => {
                    log::info!("automix: Beat This! measured {:.1} BPM and Open-Unmix chose a {} ms transition for {id}", guidance.bpm, guidance.mix_ms);
                }
                Ok(_) => log::debug!("automix: analysis for {id} completed too late to affect the current transition"),
                Err(error) => log::info!("automix: model analysis for {id} unavailable; using the live tempo estimate ({error:#})"),
            }
            (this.wake)();
        });
    }

    async fn find_hires(&self, track: &Track) -> Option<ResolvedStream> {
        if self.reverted.lock().unwrap().contains(&track.id) {
            return None;
        }
        let sources = self.hires.read().unwrap().clone();
        self.from_hires(&sources, track, None, None).await
    }

    pub fn check_quality_upgrade(&self, generation: u64, track: Track) {
        if track.music_video || track.youtube_video || self.reverted.lock().unwrap().contains(&track.id) {
            return;
        }
        {
            let mut upgrading = self.upgrading.lock().unwrap();
            if *upgrading == Some(generation) {
                return;
            }
            *upgrading = Some(generation);
        }
        let this = self.clone();
        self.rt.spawn(async move {
            let result = this.prepare_upgrade(generation, &track).await;
            if let Err(error) = result {
                log::debug!("hi-res upgrade for {}: {error:#}", track.id);
            }
            let mut upgrading = this.upgrading.lock().unwrap();
            if *upgrading == Some(generation) {
                *upgrading = None;
            }
        });
    }

    async fn prepare_upgrade(&self, generation: u64, track: &Track) -> anyhow::Result<()> {
        const MAX_BUFFER: usize = 128 * 1024 * 1024;
        let current = || self.audio.status.wanted_gen.load(Ordering::Relaxed) == generation;
        let active = self.current.lock().unwrap().as_ref().filter(|(id, _)| *id == track.id).map(|(_, stream)| stream.clone());
        let Some(active) = active else { return Ok(()) };
        let expected = if active.duration_ms > 0 { active.duration_ms } else { track.duration.map_or(0, |seconds| u64::from(seconds) * 1000) };
        if expected == 0 || !current() {
            return Ok(());
        }
        let matches_track = |stream: &ResolvedStream| stream.duration_ms > 0 && expected.abs_diff(stream.duration_ms) <= 2_000;
        let mut lookup_track = track.clone();
        if lookup_track.id.starts_with("addon:") {
            lookup_track.id.clear();
        }
        let playing_info = active.info.clone().unwrap_or_else(|| {
            let codec = match &active.format {
                stream::Format::Aac => "AAC".to_owned(),
                stream::Format::Opus => "Opus".to_owned(),
                stream::Format::File { hint, .. } => hint.to_ascii_uppercase(),
                stream::Format::Pcm { .. } => "PCM".to_owned(),
            };
            hires::Info {
                source: "YouTube Music".into(),
                host: "music.youtube.com".into(),
                codec,
                quality: "High".into(),
                bitrate_kbps: active.total.saturating_mul(8).checked_div(expected)
                    .and_then(|kbps| u32::try_from(kbps).ok()),
                sample_rate: None,
                bit_depth: None,
                channels: None,
                atmos: false,
                size: active.total,
                duration_ms: expected,
            }
        });
        let hires = if track.music_video || track.youtube_video {
            None
        } else {
            let sources = self.hires.read().unwrap().clone();
            self.from_hires(&sources, &lookup_track, None, Some(expected)).await.filter(|stream| {
                stream.info.as_ref().is_some_and(|next| next.is_upgrade_over(&playing_info))
            })
        };
        if !current() { return Ok(()) }
        let (source, candidate) = if let Some(hires) = hires {
            (Source::HiRes, hires)
        } else {
            if track.id.starts_with("addon:") || active.info.as_ref().is_some_and(|info| info.lossless() || info.atmos) {
                return Ok(());
            }
            let (source, mut stream) = if self.hq.load(Ordering::Relaxed) && self.api.account().is_some() {
                self.resolve_youtube(&track.id, true).await?
            } else {
                let source = Source::VisionOs(innertube::AudioTier::Preferred);
                (source, self.resolve_from(source, &track.id, None).await?)
            };
            if !matches_track(&stream) || stream.size <= active.total || stream.size > MAX_BUFFER as u64 || !current() {
                return Ok(());
            }
            stream.info = Some(hires::Info {
                source: "YouTube Music".into(),
                host: "music.youtube.com".into(),
                codec: if stream.format == stream::Format::Opus { "Opus".into() } else { "AAC".into() },
                quality: "High".into(),
                bitrate_kbps: u32::try_from(stream.size * 8 / stream.duration_ms).ok(),
                sample_rate: None,
                bit_depth: None,
                channels: None,
                atmos: false,
                size: stream.size,
                duration_ms: stream.duration_ms,
            });
            (source, stream)
        };
        let next = if let Some(bytes) = candidate.data {
            if bytes.is_empty() || bytes.len() > MAX_BUFFER {
                return Ok(());
            }
            Shared::from_bytes_with_format(bytes, candidate.duration_ms, candidate.loudness_db, candidate.format, candidate.info)
        } else if matches!(source, Source::HiRes) {
            let mut response = self.http().get(candidate.url).header(reqwest::header::USER_AGENT, candidate.user_agent)
                .timeout(std::time::Duration::from_secs(45)).send().await?.error_for_status()?;
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await? {
                if !current() || bytes.len() + chunk.len() > MAX_BUFFER {
                    return Ok(());
                }
                bytes.extend_from_slice(&chunk);
            }
            if bytes.is_empty() {
                return Ok(());
            }
            Shared::from_bytes_with_format(bytes, candidate.duration_ms, candidate.loudness_db, candidate.format, candidate.info)
        } else {
            let ready = Shared::new(candidate.size, candidate.duration_ms, candidate.loudness_db, candidate.format.clone(), candidate.info, false);
            stream::download(self.http(), candidate.url, candidate.user_agent, ready.clone(),
                Some(self.refresher(source, &track.id, candidate.format, candidate.size, None)), candidate.ranging).await;
            if let Some(error) = ready.error() {
                anyhow::bail!("{error}");
            }
            ready
        };
        if !current() {
            return Ok(());
        }
        let incoming = next.clone();
        let decoder = tokio::task::spawn_blocking(move || stream::decoder(incoming, true)).await??;
        if current() && !self.reverted.lock().unwrap().contains(&track.id) {
            self.audio.send(AudioCmd::Upgrade { generation, id: track.id.clone(), decoder, shared: next });
        }
        Ok(())
    }

    pub fn accept_upgrade(&self, id: String, stream: Arc<Shared>) {
        let mut current = self.current.lock().unwrap();
        if current.as_ref().is_some_and(|(playing, _)| *playing == id) {
            *current = Some((id, stream));
        }
    }

    pub fn set_hires_source(&self, links: &str) {
        let mut clients: Vec<Arc<hires::Client>> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut rejected = 0;
        for line in links.lines() {
            let line = line.trim();
            if line.is_empty() || !seen.insert(line.to_owned()) {
                continue;
            }
            match hires::Client::new(line) {
                Some(client) => clients.push(Arc::new(client)),
                None => rejected += 1,
            }
        }
        let hosts: Vec<String> = clients.iter().map(|c| c.host()).collect();
        match clients.len() {
            0 if rejected == 0 => log::info!("hi-res sources: none"),
            0 => log::warn!("hi-res sources: none usable ({rejected} not an http(s) link)"),
            1 => log::info!("hi-res source set: {}", hosts[0]),
            n => log::info!("{n} hi-res sources set: {}", hosts.join(", ")),
        }
        if rejected > 0 && !clients.is_empty() {
            log::warn!("hi-res sources: {rejected} entry(s) aren't http(s) links and were skipped");
        }
        *self.hires.write().unwrap() = clients;
    }

    pub fn set_youtube_music_enabled(&self, enabled: bool) {
        self.youtube_disabled.store(!enabled, Ordering::Relaxed);
        self.prefetched.lock().unwrap().take();
    }

    pub fn set_download_quality(&self, quality: DownloadQuality) {
        *self.download_quality.write().unwrap() = quality;
    }

    async fn like_many(&self, ids: Vec<String>, like: bool) -> anyhow::Result<Resp> {
        let total = ids.len();
        let (done, failed) = like_many(&self.api, ids, like, |taken, n| {
            let _ = self.tx.send(Resp::LikeProgress { taken: taken.into_iter().map(str::to_owned).collect(), done: n, total, like });
            self.wake();
        })
        .await;
        Ok(Resp::LikedMany { video_ids: done, failed, like })
    }

    async fn stream_playlist(&self, id: String, load: u64, me: bool) -> anyhow::Result<Resp> {
        let (c, mut token, limit) = ytm::playlist_start(&self.api, &id, me, None).await?;
        let mut have = c.tracks.len();
        let mut resp = Resp::Collection { load, c, more: token.is_some() && have < limit };
        while let Some(t) = token.take().filter(|_| have < limit) {
            let _ = self.tx.send(resp);
            self.wake();
            let (mut tracks, mut set_ids, next) = ytm::playlist_more(&self.api, &t, me).await?;
            tracks.truncate(limit - have);
            set_ids.truncate(limit - have);
            have += tracks.len();
            token = next.filter(|_| !tracks.is_empty());
            resp = Resp::CollectionMore { id: id.clone(), load, more: token.is_some() && have < limit, tracks, set_ids };
        }
        Ok(resp)
    }

    pub fn is_logged_in(&self) -> bool {
        self.api.account().is_some()
    }
}

fn reports_plays() -> bool {
    std::env::var_os("AVEU_BACKGROUND").is_none() || std::env::var_os("AVEU_REPORT_PLAYS").is_some()
}

#[derive(Clone, Copy, Debug)]
enum Source {
    VisionOs(innertube::AudioTier),
    WebMusic,
    YtDlp,
    HiRes,
}

struct ResolvedStream {
    url: String,
    size: u64,
    duration_ms: u64,
    user_agent: String,
    loudness_db: Option<f32>,
    format: stream::Format,
    info: Option<hires::Info>,
    ranging: stream::Ranging,
    data: Option<Vec<u8>>,
}

fn needs_account(e: &anyhow::Error) -> bool {
    let msg = e.to_string();
    msg.contains("LOGIN_REQUIRED") || msg.contains("Premium")
}

fn popular_new_albums(albums: &[Card], ranked_artists: &[String], preferred_artists: &[String]) -> Vec<Card> {
    let chart_ids: std::collections::HashSet<&str> = ranked_artists.iter().chain(preferred_artists).map(String::as_str).collect();
    let mut seen = std::collections::HashSet::new();
    albums
        .iter()
        .filter(|album| album.links.iter().any(|a| a.id.as_deref().is_some_and(|id| chart_ids.contains(id))))
        .filter(|album| seen.insert(match &album.target {
            Target::Album(id) => id.as_str(),
            _ => album.title.as_str(),
        }))
        .take(16)
        .cloned()
        .collect()
}

fn saved_playlist_visible(card: &Card) -> bool {
    card.target != Target::Playlist("SE".into()) || card.subtitle.split_whitespace().any(|w| w.parse::<u64>().is_ok_and(|n| n > 0))
}

fn allowed_during_offline(req: &Req) -> bool {
    matches!(req, Req::Play { .. } | Req::LocalMusic(_))
}

async fn apply_library_change(api: &ytmapi::Api, change: &model::PendingLibraryChange) -> anyhow::Result<()> {
    use model::{LibraryMutation, LocalRating};
    match &change.mutation {
        LibraryMutation::Rate { track, rating: LocalRating::Like } => ytm::set_like(api, &track.id, true).await,
        LibraryMutation::Rate { track, rating: LocalRating::Dislike } => ytm::dislike(api, &track.id).await,
        LibraryMutation::Rate { track, rating: LocalRating::Clear } => ytm::set_like(api, &track.id, false).await,
        LibraryMutation::SaveCollection { remote_id, saved, .. } => ytm::save_collection(api, remote_id, *saved).await,
        LibraryMutation::FollowArtist { channel_id, followed, .. } => ytm::set_subscription(api, channel_id, *followed).await,
    }
}

pub fn compact(n: u64) -> String {
    let (v, unit) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (n as f64 / 1e3, "K"),
        1_000_000..1_000_000_000 => (n as f64 / 1e6, "M"),
        _ => (n as f64 / 1e9, "B"),
    };
    let s = if v >= 100.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{}{unit}", s.strip_suffix(".0").unwrap_or(&s))
}

pub fn art_url(t: &Track) -> Option<String> {
    model::pick(&t.thumbs, 120).map(|u| sized(u, 544))
}

#[cfg(test)]
mod explore_tests {
    use super::*;

    #[test]
    fn offline_mode_allows_download_playback_but_blocks_network_requests() {
        let play = Req::Play {
            video_id: "downloaded".into(),
            generation: 1,
            at: std::time::Duration::ZERO,
            report: false,
            song_of: None,
            song: None,
            track: None,
            from: None,
        };
        assert!(allowed_during_offline(&play));
        assert!(allowed_during_offline(&Req::LocalMusic(PathBuf::new())));
        assert!(!allowed_during_offline(&Req::Home(None)));
        assert!(!allowed_during_offline(&Req::Search("query".into())));
    }

    #[test]
    fn local_playlist_sync_preserves_remote_additions_and_avoids_retry_duplicates() {
        let track = |id: &str| Track { id: id.into(), title: id.into(), artists: vec![], album: None, duration: None, thumbs: vec![], track_nr: None, plays: None, music_video: false, youtube_video: false };
        let local = model::LocalPlaylist { tracks: vec![track("kept"), track("added")], base_tracks: vec!["kept".into(), "removed".into()], ..Default::default() };
        let remote = Collection { id: "PLtest".into(), is_album: false, save_id: None, title: String::new(), subtitle: String::new(), artists: vec![], description: None, thumbs: vec![], tracks: vec![track("kept"), track("removed"), track("from-another-device")], set_ids: vec![Some("s1".into()), Some("s2".into()), Some("s3".into())], count: None, owned: true };
        assert_eq!(playlist_delta(&local, &remote), (vec![("removed".into(), "s2".into())], vec!["added".into()]));
        let retried = Collection { tracks: vec![track("kept"), track("added"), track("from-another-device")], set_ids: vec![None; 3], ..remote };
        assert_eq!(playlist_delta(&local, &retried), (vec![], vec![]));
    }

    fn card(title: &str, target: Target, artist_id: Option<&str>, subtitle: &str) -> Card {
        Card {
            title: title.into(),
            subtitle: subtitle.into(),
            thumbs: vec![],
            target,
            round: false,
            links: artist_id.map(|id| model::Link { name: "Artist".into(), id: Some(id.into()) }).into_iter().collect(),
        }
    }

    #[test]
    fn new_releases_only_include_charting_artists_and_deduplicate() {
        let album = |id: &str, artist_id: &str| card(id, Target::Album(id.into()), Some(artist_id), "Album");
        let albums = vec![album("obscure", "other"), album("favorite-release", "favorite"), album("first-release", "popular"), album("second-release", "popular"), album("first-release", "popular")];
        let found = popular_new_albums(&albums, &["popular".into(), "popular".into()], &["favorite".into()]);
        assert_eq!(found.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["favorite-release", "first-release", "second-release"]);
    }

    #[test]
    fn empty_episodes_for_later_is_hidden() {
        let item = |id: &str, subtitle: &str| card("Episodes for later", Target::Playlist(id.into()), None, subtitle);
        assert!(!saved_playlist_visible(&item("SE", "Auto playlist")));
        assert!(!saved_playlist_visible(&item("SE", "Auto playlist • 0 episodes")));
        assert!(saved_playlist_visible(&item("SE", "Auto playlist • 2 episodes")));
        assert!(saved_playlist_visible(&item("PLcustom", "Playlist")));
    }
}
