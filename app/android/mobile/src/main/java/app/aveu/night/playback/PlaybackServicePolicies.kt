package app.aveu.night.playback

import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.decoder.ffmpeg.FfmpegLibrary
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import app.aveu.night.data.lyrics.LyricsSource
import app.aveu.night.data.model.Song
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged

/** Limits explicit retries; automatic quality upgrades do not use this gate. */
internal class ManualUpgradeThrottle(private val cooldownMs: Long) {
    private var lastAcceptedAtMs: Long? = null

    @Synchronized
    fun tryAcquire(nowMs: Long): Long {
        val previous = lastAcceptedAtMs
        if (previous != null) {
            val remaining = cooldownMs - (nowMs - previous)
            if (remaining > 0) return remaining
        }
        lastAcceptedAtMs = nowMs
        return 0L
    }
}

/** Local media IDs cannot be sent to the remote station resolver. */
internal fun Song.canStartStation(): Boolean =
    videoId.isNotBlank() &&
        !videoId.startsWith("content://") &&
        !videoId.startsWith("file://")

/** Prefer FFmpeg for ALAC and AC-4 when available; affected platform decoders can fail mid-track. */
internal fun withoutUnreliablePlatformDecoders(selector: MediaCodecSelector) =
    MediaCodecSelector { mimeType, requiresSecureDecoder, requiresTunnelingDecoder ->
        val ffmpegFirst = when (mimeType) {
            MimeTypes.AUDIO_ALAC -> ffmpegDecodesAlac
            MimeTypes.AUDIO_AC4 -> ffmpegDecodesAc4
            else -> false
        }
        if (ffmpegFirst) {
            emptyList()
        } else {
            selector.getDecoderInfos(mimeType, requiresSecureDecoder, requiresTunnelingDecoder)
        }
    }

/** Keep native capability probes lazy so player construction does not load FFmpeg on the UI thread. */
private val ffmpegDecodesAlac by lazy { FfmpegLibrary.supportsFormat(MimeTypes.AUDIO_ALAC) }
private val ffmpegDecodesAc4 by lazy { FfmpegLibrary.supportsFormat(MimeTypes.AUDIO_AC4) }

/** A change to any lyrics source preference requires a fresh lookup. */
internal fun lyricsSettingChanges(
    synced: Flow<Boolean>,
    sources: Flow<Set<LyricsSource>>,
    order: Flow<List<LyricsSource>>,
    prioritizeSyllableSync: Flow<Boolean>,
): Flow<List<Any>> = combine(synced, sources, order, prioritizeSyllableSync) { s, src, o, p ->
    listOf(s, src, o, p)
}.distinctUntilChanged()

/** The session wrapper routes pause to whichever output currently owns playback. */
internal fun sleepPauseTarget(sessionPlayer: Player?, localPlayer: Player?): Player? =
    sessionPlayer ?: localPlayer

internal fun safeCurrentIndex(current: Int, count: Int): Int =
    if (count <= 0) 0 else current.coerceIn(0, count - 1)

/** A local version swap cannot replace the stream on a remote speaker. */
internal fun shouldDeferVersionSwap(remoteSpeakerActive: Boolean): Boolean = remoteSpeakerActive

/** Release both old players before the replacement takes audio focus. */
internal fun retireThenStart(
    oldActive: ExoPlayer,
    oldSpare: ExoPlayer,
    newActive: ExoPlayer,
    playWhenReady: Boolean,
) {
    oldActive.release()
    oldSpare.release()
    newActive.playWhenReady = playWhenReady
}

private val TRUSTED_CONTROLLER_PACKAGES = setOf(
    "android",
    "com.android.systemui",
    "com.android.bluetooth",
    "com.google.android.gms",
    "com.google.android.googlequicksearchbox",
    "com.google.android.projection.gearhead",
)

/** Limit the session to aveu, trusted system surfaces, and approved car controllers. */
internal fun isControllerAllowed(
    packageName: String,
    ownPackage: String,
    trusted: Boolean,
    automotive: Boolean,
    autoCompanion: Boolean,
): Boolean = packageName == ownPackage ||
    trusted ||
    automotive ||
    autoCompanion ||
    packageName in TRUSTED_CONTROLLER_PACKAGES
