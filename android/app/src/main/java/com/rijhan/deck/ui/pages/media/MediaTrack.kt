package com.rijhan.deck.ui.pages.media

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.MediaAction
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckText
import kotlinx.coroutines.delay

/** How long an optimistic play or mute state is shown before the host's value wins. */
private const val OPTIMISTIC_HOLD_MS = 2_000L

/** How long a released seek or volume value is shown while the next snapshot is on its way. */
private const val SEEK_HOLD_MS = 1_500L
private const val VALUE_HOLD_MS = 1_500L

/** Clock tick for the extrapolated position while playing. */
private const val CLOCK_TICK_MS = 250L

private const val NO_LENGTH = "This track has no known length"
private val ScrubberTextGap = 4.dp
private val TimeRowHeight = 16.dp
private val TouchRow = 48.dp
private val LandscapeSkipGap = 12.dp

/**
 * The track, its scrubber and controls, laid out from [MediaLayout.plan]. Portrait stacks one
 * column that never scrolls. Landscape puts the artwork and player on the left and the controls
 * on the right. The transient state lives here: drags, released values that wait for the next
 * snapshot, and optimistic play and mute.
 */
@Composable
fun MediaTrack(
    media: MediaSnapshot,
    receivedAtMs: Long,
    ready: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    onControl: (MediaControlRequest) -> Unit,
    onInput: (InputEvent) -> Unit,
    loadArtwork: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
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
    val seekReason = mediaUnavailableReason(ready, media.canSeek, UNSUPPORTED_SEEK)
        ?: if (duration <= 0L) NO_LENGTH else null

    val shownVolume: Double? = if (volumeNow == null) null else volumeDrag ?: volumeHeld ?: volumeNow
    val shownMuted: Boolean? = if (mutedNow == null) null else mutedOverride ?: mutedNow
    val dimmed = media.state == PlaybackState.PLAYBACK_STATE_STOPPED
    val title = mediaTitleText(media.title)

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

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val landscape = maxWidth > maxHeight
        val plan = MediaLayout.plan(
            widthDp = maxWidth.value,
            heightDp = maxHeight.value,
            isLandscape = landscape,
            hasSecondaryControls = media.canSeek,
            hasMultiplePlayers = media.playersCount > 1,
        )
        val padding = MediaLayout.GUTTER_DP.dp
        val verticalPadding = MediaLayout.VERTICAL_PAD_DP.dp

        val playerRow: @Composable (Modifier) -> Unit = { rowModifier ->
            if (showPlayerDropdown(media.playersCount)) {
                MediaPlayerDropdown(
                    players = media.playersList,
                    activeId = media.activePlayerId,
                    enabled = ready,
                    onSelect = { id -> onControl(mediaSelectPlayerRequest(id)) },
                    modifier = rowModifier,
                )
            } else {
                MediaPlayerName(
                    label = activePlayerLabel(media.playersList, media.activePlayerId),
                    modifier = rowModifier,
                )
            }
        }
        val artwork: @Composable (Modifier) -> Unit = { artModifier ->
            MediaArtwork(
                artworkId = media.artworkId,
                loadArtwork = loadArtwork,
                description = "Album art for $title",
                modifier = artModifier,
                dimmed = dimmed,
            )
        }
        val info: @Composable (Modifier) -> Unit = { infoModifier ->
            Column(modifier = infoModifier.alphaIf(dimmed), verticalArrangement = Arrangement.Center) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.SemiBold),
                    color = DeckText,
                    maxLines = 1,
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
                if (plan.showAlbum && media.album.isNotBlank()) {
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
        val scrubber: @Composable (Modifier) -> Unit = { scrubModifier ->
            Column(modifier = scrubModifier) {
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
                            haptic(HapticFeedbackType.TextHandleMove)
                            onControl(mediaSeekToRequest(target))
                        }
                    },
                    valueLabel = { fraction -> formatMediaTime(seekPositionFor(fraction, duration)) },
                    disabledReason = seekReason,
                )
                Spacer(modifier = Modifier.height(ScrubberTextGap))
                Row(
                    modifier = Modifier.fillMaxWidth().height(TimeRowHeight),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(text = formatMediaTime(shownPositionMs), style = DeckMonoSmall, color = DeckMuted)
                    Text(text = mediaTotalLabel(duration), style = DeckMonoSmall, color = DeckMuted)
                }
            }
        }
        val transport: @Composable (Modifier) -> Unit = { transportModifier ->
            MediaTransportRow(
                playing = playing,
                ready = ready,
                canControl = media.canControl,
                canPrevious = media.canPrevious,
                canNext = media.canNext,
                canShuffle = media.canShuffle,
                shuffle = media.shuffle,
                canRepeat = media.canRepeat,
                repeat = media.repeat,
                playSize = plan.playButtonDp.dp,
                gap = plan.transportGapDp.dp,
                haptic = haptic,
                onPrevious = { onControl(mediaActionRequest(MediaAction.MEDIA_ACTION_PREVIOUS)) },
                onPlayPause = onPlayPause,
                onNext = { onControl(mediaActionRequest(MediaAction.MEDIA_ACTION_NEXT)) },
                onShuffle = { onControl(mediaShuffleRequest(!media.shuffle)) },
                onRepeat = { onControl(mediaRepeatRequest(nextRepeatMode(media.repeat))) },
                modifier = transportModifier,
            )
        }
        val skip: @Composable (Modifier) -> Unit = { skipModifier ->
            MediaSkipButtons(
                ready = ready,
                canSeek = media.canSeek,
                haptic = haptic,
                onBack = { onControl(mediaSeekByRequest(-MEDIA_SKIP_MS)) },
                onForward = { onControl(mediaSeekByRequest(MEDIA_SKIP_MS)) },
                modifier = skipModifier,
            )
        }
        val volume: @Composable (Modifier) -> Unit = { volumeModifier ->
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
                        haptic(HapticFeedbackType.TextHandleMove)
                        onControl(mediaVolumeRequest(value))
                    }
                },
                onVolumeDown = { onInput(mediaKeyEvent("volume_down")) },
                onVolumeUp = { onInput(mediaKeyEvent("volume_up")) },
                modifier = volumeModifier,
            )
        }

        if (landscape) {
            Row(
                modifier = Modifier.fillMaxSize().padding(horizontal = padding, vertical = verticalPadding),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(plan.columnGapDp.dp),
            ) {
                Column(
                    modifier = Modifier.width(plan.artworkDp.dp),
                    verticalArrangement = Arrangement.spacedBy(plan.gapDp.dp),
                ) {
                    playerRow(Modifier.fillMaxWidth().height(plan.playerRowDp.dp))
                    artwork(Modifier.size(plan.artworkDp.dp))
                }
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(plan.gapDp.dp),
                ) {
                    info(Modifier.fillMaxWidth().height(plan.infoDp.dp))
                    scrubber(Modifier.fillMaxWidth().height(plan.scrubberDp.dp))
                    transport(Modifier.fillMaxWidth().height(plan.playButtonDp.dp))
                    if (plan.volumeInline) {
                        Row(
                            modifier = Modifier.fillMaxWidth().height(TouchRow),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(LandscapeSkipGap),
                        ) {
                            skip(Modifier)
                            volume(Modifier.weight(1f))
                        }
                    } else {
                        if (plan.showSkipButtons) skip(Modifier.fillMaxWidth().height(TouchRow))
                        volume(Modifier.fillMaxWidth().height(plan.volumeRowDp.dp))
                    }
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(start = padding, end = padding, top = verticalPadding, bottom = plan.bottomPadDp.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(plan.gapDp.dp),
            ) {
                playerRow(Modifier.fillMaxWidth().height(plan.playerRowDp.dp))
                artwork(Modifier.size(plan.artworkDp.dp))
                info(Modifier.fillMaxWidth().height(plan.infoDp.dp))
                scrubber(Modifier.fillMaxWidth().height(plan.scrubberDp.dp))
                transport(Modifier.fillMaxWidth().height(plan.playButtonDp.dp))
                if (plan.showSkipButtons) skip(Modifier.fillMaxWidth().height(TouchRow))
                volume(Modifier.fillMaxWidth().height(plan.volumeRowDp.dp))
            }
        }
    }
}

private fun Modifier.alphaIf(dimmed: Boolean): Modifier = if (dimmed) this.alpha(0.5f) else this
