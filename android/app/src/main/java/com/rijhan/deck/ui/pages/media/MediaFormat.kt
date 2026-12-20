package com.rijhan.deck.ui.pages.media

import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.KeyChord
import com.rijhan.deck.proto.MediaAction
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.proto.RepeatMode
import java.util.Locale
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.roundToLong

/**
 * Pure rules for the Media page: time text, position estimates, seek and volume math,
 * screen state, artwork sampling and the control requests. No Android types, so every
 * rule here is covered by JVM unit tests.
 */

/** Seek step for the back and forward buttons. */
const val MEDIA_SKIP_MS = 10_000L

/** Shown in place of a missing track title. */
const val MEDIA_UNKNOWN_TITLE = "Unknown title"

/** Shown when the host is unavailable but sends no reason. */
const val MEDIA_UNAVAILABLE_DEFAULT = "This PC cannot report media right now."

/** Minimum gap between two SET_VOLUME sends while the slider is dragged. */
const val VOLUME_DRAG_INTERVAL_MS = 80L

/** `m:ss`, or `h:mm:ss` from one hour up. Negative input reads as zero. */
fun formatMediaTime(ms: Long): String {
    val totalSeconds = ms.coerceAtLeast(0L) / 1_000L
    val hours = totalSeconds / 3_600L
    val minutes = (totalSeconds % 3_600L) / 60L
    val seconds = totalSeconds % 60L
    return if (hours > 0) {
        String.format(Locale.US, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.US, "%d:%02d", minutes, seconds)
    }
}

/** Total time label: `Live` when the duration is unknown (0), otherwise [formatMediaTime]. */
fun mediaTotalLabel(durationMs: Long): String =
    if (durationMs <= 0L) "Live" else formatMediaTime(durationMs)

/**
 * Position to show now. The snapshot's position was read at the PC; while playing, the phone
 * adds the time that passed on the phone since the snapshot arrived, so the PC clock is never
 * compared with the phone clock. Paused or stopped shows the snapshot position unchanged.
 * A known duration caps the estimate.
 */
fun mediaPositionMs(
    positionMs: Long,
    playing: Boolean,
    durationMs: Long,
    receivedAtMs: Long,
    nowMs: Long,
): Long {
    val base = positionMs.coerceAtLeast(0L)
    val estimate = if (playing) base + (nowMs - receivedAtMs).coerceAtLeast(0L) else base
    return if (durationMs > 0L) min(estimate, durationMs) else estimate
}

/** Seek bar fill for a position. Unknown duration gives 0, and so does a zero-length track. */
fun seekFraction(positionMs: Long, durationMs: Long): Float {
    if (durationMs <= 0L) return 0f
    return (positionMs.toDouble() / durationMs.toDouble()).coerceIn(0.0, 1.0).toFloat()
}

/** Position for a seek bar fraction, clamped to the track. A non-finite fraction reads as 0. */
fun seekPositionFor(fraction: Float, durationMs: Long): Long {
    if (durationMs <= 0L || fraction.isNaN()) return 0L
    return (fraction.toDouble().coerceIn(0.0, 1.0) * durationMs).roundToLong()
}

/** Repeat button cycle: off, then all, then track, then off again. */
fun nextRepeatMode(current: RepeatMode): RepeatMode = when (current) {
    RepeatMode.REPEAT_MODE_ALL -> RepeatMode.REPEAT_MODE_TRACK
    RepeatMode.REPEAT_MODE_TRACK -> RepeatMode.REPEAT_MODE_OFF
    else -> RepeatMode.REPEAT_MODE_ALL
}

/** `42%` for a 0.0 to 1.0 volume. */
fun formatVolumePercent(volume: Double): String {
    val clamped = if (volume.isNaN()) 0.0 else volume.coerceIn(0.0, 1.0)
    return "${(clamped * 100.0).roundToInt()}%"
}

/**
 * Limits SET_VOLUME sends during a slider drag to one per [intervalMs]. Values that fall inside
 * the interval are dropped; the release always sends the final value, so the PC ends on the
 * value the finger stopped at.
 */
class VolumeDragThrottle(private val intervalMs: Long = VOLUME_DRAG_INTERVAL_MS) {
    private var lastSentAtMs: Long? = null

    /** The volume to send now while dragging, or null when this value is inside the interval. */
    fun onDrag(volume: Double, nowMs: Long): Double? {
        val last = lastSentAtMs
        if (last != null && nowMs - last < intervalMs) return null
        lastSentAtMs = nowMs
        return volume
    }

    /** The final volume on release. Always sent, and the throttle starts over. */
    fun onRelease(volume: Double): Double {
        lastSentAtMs = null
        return volume
    }
}

/**
 * Largest power-of-two sample size that keeps both sides of an image at or under [maxPx].
 * Unknown sizes decode at full size (1).
 */
fun artworkSampleSize(width: Int, height: Int, maxPx: Int): Int {
    if (width <= 0 || height <= 0 || maxPx <= 0) return 1
    var sample = 1
    while (max(width / sample, height / sample) > maxPx) sample *= 2
    return sample
}

/** What the Media page shows for the latest snapshot. */
sealed interface MediaScreen {
    /** No snapshot yet. */
    data object Loading : MediaScreen

    /** The host cannot read media. [reason] is the host's own short text. */
    data class Unavailable(val reason: String) : MediaScreen

    /** The host can read media but no player exists. */
    data object NothingPlaying : MediaScreen

    /** At least one player: the track, its controls, or the last known track when stopped. */
    data object Track : MediaScreen
}

fun mediaScreenFor(media: MediaSnapshot?): MediaScreen = when {
    media == null -> MediaScreen.Loading
    !media.available -> MediaScreen.Unavailable(
        media.unavailableReason.takeIf { it.isNotBlank() } ?: MEDIA_UNAVAILABLE_DEFAULT,
    )
    media.playersCount == 0 -> MediaScreen.NothingPlaying
    else -> MediaScreen.Track
}

/** Track title with the fallback used when the player sends none. */
fun mediaTitleText(title: String): String = title.takeIf { it.isNotBlank() } ?: MEDIA_UNKNOWN_TITLE

/** Whether the snapshot's player is playing, ignoring any optimistic override. */
fun isPlaying(media: MediaSnapshot?): Boolean = media?.state == PlaybackState.PLAYBACK_STATE_PLAYING

/** Read by TalkBack on a control while the phone has no ready connection to the PC. */
const val MEDIA_WAITING_REASON = "Waiting for the connection to this PC"

/**
 * Why a control cannot be used, for its state description. Null when it can be used. Waiting for
 * the connection wins over the player's own limits, since nothing can be sent until it is ready.
 */
fun mediaUnavailableReason(ready: Boolean, supported: Boolean, unsupportedText: String): String? = when {
    !ready -> MEDIA_WAITING_REASON
    !supported -> unsupportedText
    else -> null
}

/**
 * Left edge of a slider's value bubble, centred on [fraction] and kept inside the track. A bubble
 * wider than the track sits at zero.
 */
fun sliderBubbleStart(fraction: Float, trackWidth: Float, bubbleWidth: Float): Float {
    if (trackWidth <= bubbleWidth) return 0f
    val clamped = if (fraction.isNaN()) 0f else fraction.coerceIn(0f, 1f)
    return (clamped * trackWidth - bubbleWidth / 2f).coerceIn(0f, trackWidth - bubbleWidth)
}

// ---- Control requests. The controller fills player_id from the active player when it is blank. ----

fun mediaActionRequest(action: MediaAction): MediaControlRequest =
    MediaControlRequest.newBuilder().setAction(action).build()

fun mediaSeekByRequest(offsetMs: Long): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SEEK_BY)
        .setSeekOffsetMs(offsetMs)
        .build()

fun mediaSeekToRequest(positionMs: Long): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SEEK_TO)
        .setPositionMs(positionMs.coerceAtLeast(0L))
        .build()

fun mediaShuffleRequest(on: Boolean): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SET_SHUFFLE)
        .setFlag(on)
        .build()

fun mediaRepeatRequest(mode: RepeatMode): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SET_REPEAT)
        .setRepeat(mode)
        .build()

fun mediaVolumeRequest(volume: Double): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SET_VOLUME)
        .setVolume(volume)
        .build()

fun mediaMuteRequest(muted: Boolean): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SET_MUTE)
        .setFlag(muted)
        .build()

fun mediaSelectPlayerRequest(playerId: String): MediaControlRequest =
    MediaControlRequest.newBuilder()
        .setAction(MediaAction.MEDIA_ACTION_SELECT_PLAYER)
        .setPlayerId(playerId)
        .build()

/** A consumer media key chord, used by the volume buttons when the PC does not report volume. */
fun mediaKeyEvent(key: String): InputEvent =
    InputEvent.newBuilder()
        .setKeyChord(KeyChord.newBuilder().setKey(key))
        .build()
