package app.aveu.night.ui.components

import app.aveu.night.R
import app.aveu.night.data.settings.LibrarySort
import app.aveu.night.data.settings.SongSort
import org.junit.Assert.assertEquals
import org.junit.Test

class LibrarySortLabelResourcesTest {
    @Test
    fun librarySortsUseTheirExistingLocalizedResources() {
        assertEquals(R.string.sort_default, librarySortLabelResource(LibrarySort.DEFAULT))
        assertEquals(R.string.sort_title_ascending, librarySortLabelResource(LibrarySort.TITLE_ASC))
        assertEquals(R.string.sort_title_descending, librarySortLabelResource(LibrarySort.TITLE_DESC))
    }

    @Test
    fun songSortsUseTheirExistingLocalizedResources() {
        assertEquals(R.string.sort_default, songSortLabelResource(SongSort.DEFAULT))
        assertEquals(R.string.sort_track_number, songSortLabelResource(SongSort.TRACK_NUMBER))
        assertEquals(R.string.sort_title_ascending, songSortLabelResource(SongSort.TITLE_ASC))
        assertEquals(R.string.sort_title_descending, songSortLabelResource(SongSort.TITLE_DESC))
        assertEquals(R.string.sort_date_added_oldest, songSortLabelResource(SongSort.DATE_ADDED_ASC))
        assertEquals(R.string.sort_date_added, songSortLabelResource(SongSort.DATE_ADDED_DESC))
    }
}
