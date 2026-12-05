package app.aveu.night.data

import app.aveu.night.data.model.AiMusicFilter
import app.aveu.night.data.model.Song
import app.aveu.night.data.model.TopPick
import app.aveu.night.data.model.TopPickKind
import app.aveu.night.data.model.WatchTarget

internal fun topPickRecommendations(tracks: List<Song>, seen: Set<String>): List<TopPick> =
    tracks.distinctBy(Song::videoId)
        .filterNot { it.videoId in seen || it.videoId.isBlank() || AiMusicFilter.shouldHide(it) }
        .shuffled()
        .take(24)
        .map { song ->
            TopPick(
                kind = TopPickKind.RECOMMENDATION,
                title = song.title,
                subtitle = song.artist,
                images = listOfNotNull(song.thumbnailUrl),
                watch = WatchTarget("RDAMVM${song.videoId}", song.videoId),
            )
        }
