package com.rijhan.deck.ui.pages.media

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.MediaAction
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.ui.components.DeckSpinner
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import kotlinx.coroutines.delay

/** How long an optimistic play or mute state is shown before the host's value wins. */
private const val OPTIMISTIC_HOLD_MS = 2_000L

/** How long a released seek or volume value is shown while the next snapshot is on its way. */
private const val SEEK_HOLD_MS = 1_500L
private const val VALUE_HOLD_MS = 1_500L

/** Clock tick for the extrapolated position while playing. */
private const val CLOCK_TICK_MS = 250L

/** Phones shorter than this get the compact play button; shorter still drops the album line. */
private val CompactHeight = 480.dp
private val AlbumMinHeight = 400.dp
private val PlayButtonRegular = 64.dp
private val PlayButtonCompact = 56.dp
private val PortraitArtworkMax = 360.dp
private val LandscapeArtworkShare = 0.42f
private val ChipRowHeight = 44.dp

/**
 * The Media page: what the PC is playing and its controls. [media] is the latest snapshot from
 * the media stream (null until the first one), [receivedAtMs] is the phone clock when it came in.
 * [onControl] sends a media control, [onInput] sends the volume key chords, and [loadArtwork]
 * fetches artwork bytes by id. Nothing here blocks on the network.
 */
@Composable
fun MediaPage(
    media: MediaSnapshot?,
    receivedAtMs: Long,
    connection: ConnectionState,
    haptics: Boolean,
    onControl: (MediaControlRequest) -> Unit,
    onInput: (InputEvent) -> Unit,
    loadArtwork: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
) {
    val ready = connection is ConnectionState.Ready
    val haptic = rememberHaptic(haptics)
    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = DeckSpacing.screenGutter),
    ) {
        if (!ready) {
            Text(
                text = "Waiting for the host connection to become ready.",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                modifier = Modifier.padding(vertical = DeckSpacing.sm),
            )
        }
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (val screen = mediaScreenFor(media)) {
                MediaScreen.Loading -> MediaLoading()

                is MediaScreen.Unavailable -> EmptyState(
                    title = "Media unavailable",
                    body = screen.reason,
                    modifier = Modifier.align(Alignment.Center),
                )

                MediaScreen.NothingPlaying -> EmptyState(
                    title = "Nothing playing",
                    body = "Start music or a video on this PC and it shows up here.",
                    modifier = Modifier.align(Alignment.Center),
                )

                MediaScreen.Track -> {
                    if (media != null) {
                        MediaTrack(
                            media = media,
                            receivedAtMs = receivedAtMs,
                            ready = ready,
                            haptic = haptic,
                            onControl = onControl,
                            onInput = onInput,
                            loadArtwork = loadArtwork,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MediaLoading() {
    Column(
        modifier = Modifier.fillMaxSize(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        DeckSpinner(size = 20.dp)
        Spacer(modifier = Modifier.height(DeckSpacing.sm))
        Text(
            text = "Looking for media on this PC",
            style = MaterialTheme.typography.titleMedium,
            color = DeckMuted,
            textAlign = TextAlign.Center,
        )
    }
}

/**
 * The track, its scrubber and controls. Holds the transient state: drags, released values that
 * wait for the next snapshot, and optimistic play and mute. Portrait scrolls one column; wide
 * screens put the artwork on the left and the controls on the right.
 */
@Composable
private fun MediaTrack(
    media: MediaSnapshot,
    receivedAtMs: Long,
    ready: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    onControl: (MediaControlRequest) -> Unit,
    onInput: (InputEvent) -> Unit,
    loadArtwork: suspend (String) -> ByteArray?,
) {
    val volumeThrottle = remember { VolumeDragThrottle() }
    var seekDrag by remember { mutableStateOf<Float?>(null) }
    var seekHeld by remember { mutableStateOf<Long?>(null) }
    var volumeDrag by remember { mutableStateOf<Double?>(null) }
    var volumeHeld by remember { mutableStateOf<Double?>(null) }
    var playingOverride by remember { mutableStateOf<Boolean?>(null) }
    var mutedOverride by remember { mutableStateOf<Boolean?>(null) }

    val playingNow = media.state == PlaybackState.PLAYBACK_STATE_PLAYING
    val playing = playingOverride ?: playingNow
    val mutedNow: Boolean? = if (media.hasMuted()) media.muted else null
    val volumeNow: Double? = if (media.hasVolume()) media.volume else null
    val duration = media.durationMs

    LaunchedEffect(playingNow, playingOverride) {
        val pending = playingOverride ?: return@LaunchedEffect
        if (pending == playingNow) {
            playingOverride = null
            return@LaunchedEffect
        }
        delay(OPTIMISTIC_HOLD_MS)
        playingOverride = null
    }
    LaunchedEffect(mutedNow, mutedOverride) {
        val pending = mutedOverride ?: return@LaunchedEffect
        if (pending == mutedNow) {
            mutedOverride = null
            return@LaunchedEffect
        }
        delay(OPTIMISTIC_HOLD_MS)
        mutedOverride = null
    }
    LaunchedEffect(seekHeld) {
        if (seekHeld != null) {
            delay(SEEK_HOLD_MS)
            seekHeld = null
        }
    }
    LaunchedEffect(volumeHeld) {
        if (volumeHeld != null) {
            delay(VALUE_HOLD_MS)
            volumeHeld = null
        }
    }

    val nowMs by produceState(initialValue = System.currentTimeMillis(), key1 = playing, key2 = receivedAtMs) {
        value = System.currentTimeMillis()
        while (playing) {
            delay(CLOCK_TICK_MS)
            value = System.currentTimeMillis()
        }
    }
    val livePositionMs = mediaPositionMs(
        positionMs = media.positionMs,
        playing = playing,
        durationMs = duration,
        receivedAtMs = receivedAtMs,
        nowMs = nowMs,
    )
    val shownPositionMs = seekDrag?.let { seekPositionFor(it, duration) } ?: seekHeld ?: livePositionMs
    val shownSeekFraction = seekDrag ?: seekFraction(shownPositionMs, duration)
    val seekInteractive = ready && media.canSeek && duration > 0L

    val shownVolume: Double? = if (volumeNow == null) null else volumeDrag ?: volumeHeld ?: volumeNow
    val shownMuted: Boolean? = if (mutedNow == null) null else mutedOverride ?: mutedNow
    val dimmed = media.state == PlaybackState.PLAYBACK_STATE_STOPPED
    val title = mediaTitleText(media.title)
    val controlsEnabled = ready && media.canControl

    val onPlayPause: () -> Unit = {
        val target = !playing
        playingOverride = target
        onControl(
            mediaActionRequest(
                if (target) MediaAction.MEDIA_ACTION_PLAY
                else MediaAction.MEDIA_ACTION_PAUSE,
            ),
        )
    }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val landscape = maxWidth > maxHeight
        val compact = landscape || maxHeight < CompactHeight
        val showAlbum = maxHeight >= AlbumMinHeight
        val showChips = media.playersCount > 1
        val playSize: Dp = if (compact) PlayButtonCompact else PlayButtonRegular

        val chips: @Composable () -> Unit = {
            if (showChips) {
                MediaPlayerChips(
                    players = media.playersList,
                    activeId = media.activePlayerId,
                    enabled = ready,
                    onSelect = { player -> onControl(mediaSelectPlayerRequest(player.id)) },
                    modifier = Modifier.height(36.dp),
                )
            }
        }
        val info: @Composable () -> Unit = {
            Column(
                modifier = Modifier.fillMaxWidth().alphaIf(dimmed),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (media.artist.isNotBlank()) {
                    Text(
                        text = media.artist,
                        style = MaterialTheme.typography.bodyMedium,
                        color = DeckMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (showAlbum && media.album.isNotBlank()) {
                    Text(
                        text = media.album,
                        style = MaterialTheme.typography.bodySmall,
                        color = DeckMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        val scrubber: @Composable () -> Unit = {
            Column(modifier = Modifier.fillMaxWidth()) {
                MediaSlider(
                    fraction = shownSeekFraction,
                    enabled = seekInteractive,
                    label = "Seek",
                    onChange = { fraction -> seekDrag = fraction },
                    onChangeFinished = {
                        val fraction = seekDrag
                        if (fraction != null) {
                            val target = seekPositionFor(fraction, duration)
                            seekDrag = null
                            seekHeld = target
                            onControl(mediaSeekToRequest(target))
                        }
                    },
                )
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(text = formatMediaTime(shownPositionMs), style = DeckMonoSmall, color = DeckMuted)
                    Text(text = mediaTotalLabel(duration), style = DeckMonoSmall, color = DeckMuted)
                }
            }
        }
        val transport: @Composable () -> Unit = {
            MediaTransportRow(
                playing = playing,
                canPrevious = media.canPrevious,
                canNext = media.canNext,
                enabled = controlsEnabled,
                playSize = playSize,
                haptic = haptic,
                onPrevious = { onControl(mediaActionRequest(MediaAction.MEDIA_ACTION_PREVIOUS)) },
                onPlayPause = onPlayPause,
                onNext = { onControl(mediaActionRequest(MediaAction.MEDIA_ACTION_NEXT)) },
            )
        }
        val secondary: @Composable () -> Unit = {
            MediaSecondaryRow(
                canSeek = media.canSeek,
                enabled = ready,
                canShuffle = media.canShuffle,
                shuffle = media.shuffle,
                canRepeat = media.canRepeat,
                repeat = media.repeat,
                haptic = haptic,
                onBack = { onControl(mediaSeekByRequest(-MEDIA_SKIP_MS)) },
                onForward = { onControl(mediaSeekByRequest(MEDIA_SKIP_MS)) },
                onShuffle = { onControl(mediaShuffleRequest(!media.shuffle)) },
                onRepeat = { onControl(mediaRepeatRequest(nextRepeatMode(media.repeat))) },
            )
        }
        val volume: @Composable () -> Unit = {
            MediaVolumeRow(
                shownVolume = shownVolume,
                shownMuted = shownMuted,
                enabled = ready,
                haptic = haptic,
                onMuteToggle = {
                    val target = !(shownMuted ?: false)
                    mutedOverride = target
                    onControl(mediaMuteRequest(target))
                },
                onVolumeChange = { fraction ->
                    val value = fraction.toDouble()
                    volumeDrag = value
                    volumeThrottle.onDrag(value, System.currentTimeMillis())?.let { sent ->
                        onControl(mediaVolumeRequest(sent))
                    }
                },
                onVolumeChangeFinished = {
                    val value = volumeDrag
                    if (value != null) {
                        volumeDrag = null
                        volumeHeld = volumeThrottle.onRelease(value)
                        onControl(mediaVolumeRequest(value))
                    }
                },
                onVolumeDown = { onInput(mediaKeyEvent("volume_down")) },
                onVolumeUp = { onInput(mediaKeyEvent("volume_up")) },
            )
        }

        if (landscape) {
            val artSize = minOf(maxHeight - (if (showChips) ChipRowHeight else 0.dp), maxWidth * LandscapeArtworkShare)
            Row(
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.xl),
            ) {
                Column(
                    modifier = Modifier.width(artSize),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    chips()
                    MediaArtwork(
                        artworkId = media.artworkId,
                        loadArtwork = loadArtwork,
                        description = "Album art for $title",
                        modifier = Modifier.size(artSize),
                        dimmed = dimmed,
                    )
                }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    info()
                    scrubber()
                    transport()
                    secondary()
                    volume()
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
            ) {
                chips()
                MediaArtwork(
                    artworkId = media.artworkId,
                    loadArtwork = loadArtwork,
                    description = "Album art for $title",
                    modifier = Modifier
                        .fillMaxWidth()
                        .widthIn(max = PortraitArtworkMax)
                        .aspectRatio(1f),
                    dimmed = dimmed,
                )
                info()
                scrubber()
                transport()
                secondary()
                volume()
            }
        }
    }
}

private fun Modifier.alphaIf(dimmed: Boolean): Modifier = if (dimmed) this.alpha(0.5f) else this
