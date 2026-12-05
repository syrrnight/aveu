package app.aveu.night.data.settings

import org.junit.Assert.assertEquals
import org.junit.Test

class PendingLibraryChangesTest {
    @Test
    fun pendingChangeScopeMatchesAccountAndProfileUnlessUnassigned() {
        val change = PendingLibraryChange(
            LibraryChangeKind.LIKE, "song", "LIKE", "video", "account", "profile",
        )

        assertEquals(true, change.belongsToListener("account", "profile"))
        assertEquals(false, change.belongsToListener("account", "other-profile"))
        assertEquals(false, change.belongsToListener("other-account", "profile"))
        assertEquals(true, change.belongsToListener(null, null))
    }

    @Test
    fun replacesEarlierValueForSameAccountEntity() {
        val first = PendingLibraryChange(LibraryChangeKind.RELEASE, "album", "true", "playlist", "account")
        val latest = first.copy(value = "false")

        assertEquals(listOf(latest), mergePendingLibraryChange(listOf(first), latest))
    }

    @Test
    fun preservesChangesForDifferentAccounts() {
        val first = PendingLibraryChange(LibraryChangeKind.LIKE, "song", "LIKE", "song", "account-a")
        val second = first.copy(value = "DISLIKE", accountId = "account-b")

        assertEquals(listOf(first, second), mergePendingLibraryChange(listOf(first), second))
    }

    @Test
    fun preservesChangesForDifferentYouTubeProfiles() {
        val first = PendingLibraryChange(
            LibraryChangeKind.LIKE, "song", "LIKE", "song", "account", "channel-a",
        )
        val second = first.copy(value = "DISLIKE", profileId = "channel-b")

        assertEquals(listOf(first, second), mergePendingLibraryChange(listOf(first), second))
    }

    @Test
    fun preservesDifferentChangeKindsForSameEntity() {
        val like = PendingLibraryChange(LibraryChangeKind.LIKE, "song", "LIKE", "song", "account")
        val save = PendingLibraryChange(LibraryChangeKind.RELEASE, "song", "true", "playlist", "account")

        assertEquals(listOf(like, save), mergePendingLibraryChange(listOf(like), save))
    }

    @Test
    fun syncsWhenLocalOnlyIsDisabledAndOnline() {
        val state = PendingLibrarySyncState(false, true, "account", true)

        assertEquals(true, shouldStartPendingLibrarySync(state, state.copy(localOnly = true)))
    }

    @Test
    fun localOnlyWaitsUntilYouTubeConnectsOrNetworkReturns() {
        val offline = PendingLibrarySyncState(true, true, "account", false)
        val online = offline.copy(connected = true)

        assertEquals(false, shouldStartPendingLibrarySync(offline, offline))
        assertEquals(true, shouldStartPendingLibrarySync(online, offline))
    }

    @Test
    fun localOnlyDoesNotSyncOnOrdinarySettingActivity() {
        val connected = PendingLibrarySyncState(true, true, "account", true)

        assertEquals(false, shouldStartPendingLibrarySync(connected, connected))
    }

    @Test
    fun localOnlySyncsOnlyAfterSwitchingToAnotherYouTubeProfile() {
        val first = PendingLibrarySyncState(true, true, "account", true, "channel-a")
        val second = first.copy(profileId = "channel-b")

        assertEquals(true, shouldStartPendingLibrarySync(second, first))
        assertEquals(false, shouldStartPendingLibrarySync(first, first))
    }

    @Test
    fun pendingLibraryChangesRoundTripThroughBackupData() {
        val changes = listOf(
            PendingLibraryChange(
                LibraryChangeKind.LIKE, "song", "LIKE", "video", "account", "profile",
                title = "Song", subtitle = "Artist", thumbnailUrl = "cover.jpg",
            ),
            PendingLibraryChange(LibraryChangeKind.RELEASE, "album", "true", "playlist", null),
        )

        assertEquals(changes, decodePendingLibraryChanges(encodePendingLibraryChanges(changes)))
    }

    @Test
    fun restoringPendingChangesPreservesNewerLocalWrites() {
        val backedUp = listOf(
            PendingLibraryChange(LibraryChangeKind.LIKE, "song", "LIKE", "video", "account"),
            PendingLibraryChange(LibraryChangeKind.ARTIST, "artist", "true", "channel", "account"),
        )
        val local = backedUp.first().copy(value = "DISLIKE")

        assertEquals(
            listOf(backedUp.last(), local),
            mergeBackedUpPendingLibraryChanges(listOf(local), backedUp),
        )
    }
}
