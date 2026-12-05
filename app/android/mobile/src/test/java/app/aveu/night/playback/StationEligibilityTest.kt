package app.aveu.night.playback

import app.aveu.night.data.model.Song
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StationEligibilityTest {
    @Test
    fun onlyRemoteSongsCanSeedStations() {
        assertTrue(song("youtube-video").canStartStation())
        assertFalse(song("").canStartStation())
        assertFalse(song("content://media/external/audio/1").canStartStation())
        assertFalse(song("file:///music/song.flac").canStartStation())
    }

    private fun song(videoId: String) = Song(videoId, "Song", "Artist", null)
}
