package app.aveu.night.ui.screens

import app.aveu.night.data.model.BrowseItem
import app.aveu.night.data.model.BrowseType
import app.aveu.night.data.model.SearchFilter
import app.aveu.night.data.model.SearchResult
import app.aveu.night.data.model.Song
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class SearchSectionsTest {
    @Test
    fun mixedSearchResultsAreGroupedInDisplayOrder() {
        val track = SearchResult.Track(song("track"))
        val promoted = SearchResult.TopTrack(song("promoted"))
        val playlist = browse("playlist", BrowseType.PLAYLIST)
        val artist = browse("artist", BrowseType.ARTIST)
        val album = browse("album", BrowseType.ALBUM)
        val other = browse("other", BrowseType.OTHER)

        val sections = searchSections(
            listOf(playlist, track, promoted, artist, album, other),
            SearchFilter.ALL,
        )

        assertEquals(listOf("Songs", "Artists", "Albums", "Playlists", "More"), sections.map { it.title })
        assertEquals(listOf(track), sections[0].rows)
        assertEquals(listOf(artist), sections[1].rows)
        assertEquals(listOf(album), sections[2].rows)
        assertEquals(listOf(playlist), sections[3].rows)
        assertEquals(listOf(other), sections[4].rows)
    }

    @Test
    fun filteredSearchKeepsRowsAndOrderWithoutSectionHeadings() {
        val rows = listOf(browse("album", BrowseType.ALBUM), SearchResult.Track(song("track")))

        val section = searchSections(rows, SearchFilter.ALBUMS).single()

        assertNull(section.title)
        assertEquals(rows, section.rows)
    }

    private fun song(id: String) = Song(id, id, "Artist", null)

    private fun browse(id: String, type: BrowseType) = SearchResult.Browse(
        BrowseItem(id, id, "", null, type),
    )
}
