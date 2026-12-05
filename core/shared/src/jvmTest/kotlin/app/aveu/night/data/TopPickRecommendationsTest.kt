package app.aveu.night.data

import app.aveu.night.data.model.Song
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse

class TopPickRecommendationsTest {
    @Test
    fun recommendationsExcludeSeenBlankAndDuplicateVideoIds() {
        val recommendations = topPickRecommendations(
            tracks = listOf(song("seen"), song("one"), song("one"), song("two"), song("")),
            seen = setOf("seen"),
        )

        val ids = recommendations.mapNotNull { it.watch?.videoId }
        assertEquals(setOf("one", "two"), ids.toSet())
        assertEquals(ids.size, ids.toSet().size)
        assertFalse("seen" in ids)
        assertFalse("" in ids)
    }

    private fun song(videoId: String) = Song(videoId, videoId, "Artist", null)
}
