package app.aveu.night.data.settings

import android.content.Context
import android.content.SharedPreferences
import app.aveu.night.data.model.HomeShelf
import app.aveu.night.data.model.LibraryPage
import app.aveu.night.data.model.LikeStatus
import app.aveu.night.data.model.ShelfItem
import app.aveu.night.data.model.Song
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

@Serializable
enum class LibraryChangeKind { LIKE, RELEASE, ARTIST }

@Serializable
data class PendingLibraryChange(
    val kind: LibraryChangeKind,
    @SerialName("entity")
    val entityId: String,
    val value: String,
    @SerialName("remote")
    val remoteId: String,
    @SerialName("account")
    val accountId: String?,
    @SerialName("profile")
    val profileId: String? = null,
    val title: String? = null,
    val subtitle: String? = null,
    val thumbnailUrl: String? = null,
    val collection: String? = null,
)

internal fun PendingLibraryChange.belongsToListener(accountId: String?, profileId: String?): Boolean =
    accountId == null || (this.accountId == accountId && this.profileId == profileId)

internal data class PendingLibrarySyncState(
    val localOnly: Boolean,
    val signedIn: Boolean,
    val accountId: String?,
    val connected: Boolean,
    val profileId: String? = null,
)

internal fun shouldStartPendingLibrarySync(
    current: PendingLibrarySyncState,
    previous: PendingLibrarySyncState?,
): Boolean {
    if (!current.signedIn || current.accountId == null || !current.connected) return false
    if (!current.localOnly) return true
    return previous == null ||
        (!previous.signedIn && current.signedIn) ||
        previous.accountId != current.accountId ||
        previous.profileId != current.profileId ||
        (!previous.connected && current.connected)
}

internal fun mergePendingLibraryChange(
    existing: List<PendingLibraryChange>,
    change: PendingLibraryChange,
): List<PendingLibraryChange> = existing
    .filterNot {
        it.kind == change.kind && it.entityId == change.entityId &&
            it.accountId == change.accountId && it.profileId == change.profileId
    } + change

/** Durable, account-scoped writes held while Local Only is enabled. */
object PendingLibraryChanges {
    private const val FILE = "aveu_pending_library_changes"
    private const val LEGACY_FILE = "aveu_pending_library_changes"
    private const val KEY = "changes"
    const val BACKUP_KEY = "pending_local_library_changes"
    private val lock = Any()
    private lateinit var prefs: SharedPreferences
    private val _changes = MutableStateFlow<List<PendingLibraryChange>>(emptyList())
    val changes: StateFlow<List<PendingLibraryChange>> = _changes.asStateFlow()

    fun init(context: Context) = synchronized(lock) {
        val app = context.applicationContext
        prefs = app.getSharedPreferences(FILE, Context.MODE_PRIVATE)
        val current = decodePendingLibraryChanges(prefs.getString(KEY, "[]"))
        val legacyPrefs = app.getSharedPreferences(LEGACY_FILE, Context.MODE_PRIVATE)
        val legacy = decodePendingLibraryChanges(legacyPrefs.getString(KEY, "[]"))
        val migrated = mergeBackedUpPendingLibraryChanges(current, legacy)
        if (migrated != current) write(migrated) else _changes.value = current
        if (legacy.isNotEmpty()) legacyPrefs.edit().remove(KEY).apply()
    }

    fun save(change: PendingLibraryChange) = synchronized(lock) {
        val next = mergePendingLibraryChange(_changes.value, change)
        write(next)
    }

    fun remove(change: PendingLibraryChange) = synchronized(lock) {
        write(_changes.value.filterNot { it == change })
    }

    fun bindUnassigned(accountId: String, profileId: String?) = synchronized(lock) {
        val next = _changes.value.map {
            if (it.accountId == null) it.copy(accountId = accountId, profileId = profileId) else it
        }
        if (next != _changes.value) write(next)
    }

    fun forListener(accountId: String, profileId: String?): List<PendingLibraryChange> =
        _changes.value.filter { it.accountId == accountId && it.profileId == profileId }

    fun get(
        kind: LibraryChangeKind,
        entityId: String,
        accountId: String?,
        profileId: String?,
    ): PendingLibraryChange? =
        _changes.value.lastOrNull {
            it.kind == kind && it.entityId == entityId &&
                ((it.accountId == accountId && it.profileId == profileId) || it.accountId == null)
        }

    fun exportForBackup(): String = synchronized(lock) {
        encodePendingLibraryChanges(_changes.value)
    }

    fun restoreFromBackup(value: String) = synchronized(lock) {
        val restored = decodePendingLibraryChanges(value)
        write(mergeBackedUpPendingLibraryChanges(_changes.value, restored))
    }

    private fun write(changes: List<PendingLibraryChange>) {
        _changes.value = changes
        prefs.edit().putString(KEY, encodePendingLibraryChanges(changes)).apply()
    }

}

internal fun mergeBackedUpPendingLibraryChanges(
    local: List<PendingLibraryChange>,
    backedUp: List<PendingLibraryChange>,
): List<PendingLibraryChange> = local.fold(backedUp, ::mergePendingLibraryChange)

internal fun encodePendingLibraryChanges(changes: List<PendingLibraryChange>): String =
    pendingLibraryChangesJson.encodeToString(ListSerializer(PendingLibraryChange.serializer()), changes)

internal fun decodePendingLibraryChanges(value: String?): List<PendingLibraryChange> = runCatching {
    pendingLibraryChangesJson.decodeFromString(ListSerializer(PendingLibraryChange.serializer()), value ?: "[]")
}.getOrDefault(emptyList())

private val pendingLibraryChangesJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
}
