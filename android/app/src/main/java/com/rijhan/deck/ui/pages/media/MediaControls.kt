package com.rijhan.deck.ui.pages.media

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.R
import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.proto.RepeatMode
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckIconButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOnPrimary
import com.rijhan.deck.ui.theme.DeckOutline
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning

private const val DisabledAlpha = 0.45f

/** Square artwork: rounded tile with a hairline border, or a music glyph on the raised surface while loading. */
@Composable
fun MediaArtworkTile(
    bitmap: ImageBitmap?,
    description: String,
    modifier: Modifier = Modifier,
    dimmed: Boolean = false,
) {
    val tileAlpha = if (dimmed) 0.5f else 1f
    Box(
        modifier = modifier
            .clip(DeckShapes.tile)
            .border(1.dp, DeckHairline, DeckShapes.tile)
            .background(DeckSurfaceRaised, DeckShapes.tile),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap,
                contentDescription = description,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize().alpha(tileAlpha),
            )
        } else {
            Icon(
                painter = painterResource(R.drawable.ic_media_music),
                contentDescription = null,
                tint = DeckMuted.copy(alpha = tileAlpha),
                modifier = Modifier.size(56.dp),
            )
        }
    }
}

/**
 * Artwork for [artworkId]. Shows the placeholder while loading, when there is no id, and when
 * the request fails. The request never blocks the controls.
 */
@Composable
fun MediaArtwork(
    artworkId: String,
    loadArtwork: suspend (String) -> ByteArray?,
    description: String,
    modifier: Modifier = Modifier,
    dimmed: Boolean = false,
) {
    val bitmap by produceState<ImageBitmap?>(initialValue = null, key1 = artworkId) {
        value = null
        if (artworkId.isEmpty()) return@produceState
        val cached = MediaBitmapCache.get(artworkId)
        if (cached != null) {
            value = cached
            return@produceState
        }
        val decoded = loadArtwork(artworkId)?.let { bytes -> decodeMediaArtwork(bytes) }
        if (decoded != null) {
            MediaBitmapCache.put(artworkId, decoded)
            value = decoded
        }
    }
    MediaArtworkTile(bitmap = bitmap, description = description, modifier = modifier, dimmed = dimmed)
}

/** Horizontal chips, one per player, with the state dot. The active chip is lime-outlined. */
@Composable
fun MediaPlayerChips(
    players: List<MediaPlayer>,
    activeId: String,
    enabled: Boolean,
    onSelect: (MediaPlayer) -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyRow(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(items = players, key = { it.id }) { player ->
            PlayerChip(
                player = player,
                active = player.id == activeId,
                enabled = enabled,
                onClick = { onSelect(player) },
            )
        }
    }
}

@Composable
private fun PlayerChip(
    player: MediaPlayer,
    active: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val interaction = remember(player.id) { MutableInteractionSource() }
    val dotColor = when (player.state) {
        PlaybackState.PLAYBACK_STATE_PLAYING -> DeckSuccess
        PlaybackState.PLAYBACK_STATE_PAUSED -> DeckWarning
        else -> DeckMuted
    }
    val name = player.name.ifBlank { "Player" }
    Row(
        modifier = Modifier
            .height(36.dp)
            .pressScale(interaction, enabled)
            .clip(RoundedCornerShape(percent = 50))
            .background(DeckSurfaceRaised, RoundedCornerShape(percent = 50))
            .border(
                width = if (active) 1.5.dp else 1.dp,
                color = if (active) DeckPrimary else DeckOutline,
                shape = RoundedCornerShape(percent = 50),
            )
            .semantics {
                contentDescription = name
                selected = active
                role = Role.Tab
                if (!enabled) stateDescription = "Unavailable"
            }
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                role = Role.Tab,
                onClick = onClick,
            )
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier
                .size(7.dp)
                .clip(CircleShape)
                .background(dotColor),
        )
        Text(
            text = name,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
            color = if (active) DeckText else DeckMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Large lime play or pause button with an ink glyph. */
@Composable
fun MediaPlayButton(
    playing: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    size: Dp,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    val label = if (playing) "Pause" else "Play"
    Box(
        modifier = modifier
            .size(size)
            .pressScale(interaction, enabled)
            .alpha(if (enabled) 1f else DisabledAlpha)
            .clip(CircleShape)
            .background(DeckPrimary, CircleShape)
            .semantics {
                contentDescription = label
                role = Role.Button
            }
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(if (playing) R.drawable.ic_media_pause else R.drawable.ic_media_play),
            contentDescription = null,
            tint = DeckOnPrimary,
            modifier = Modifier.size(if (size >= 64.dp) 30.dp else 26.dp),
        )
    }
}

/** Previous, the big play or pause, and next. */
@Composable
fun MediaTransportRow(
    playing: Boolean,
    canPrevious: Boolean,
    canNext: Boolean,
    enabled: Boolean,
    playSize: Dp,
    haptic: (HapticFeedbackType) -> Unit,
    onPrevious: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterHorizontally),
    ) {
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_previous),
            contentDescription = "Previous",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onPrevious()
            },
            enabled = enabled && canPrevious,
        )
        MediaPlayButton(
            playing = playing,
            enabled = enabled,
            size = playSize,
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onPlayPause()
            },
        )
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_next),
            contentDescription = "Next",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onNext()
            },
            enabled = enabled && canNext,
        )
    }
}

/**
 * Back 10 s, forward 10 s, then shuffle and repeat. Shuffle and repeat are hidden when the
 * player cannot do them. A lime icon marks a toggle that is on.
 */
@Composable
fun MediaSecondaryRow(
    canSeek: Boolean,
    enabled: Boolean,
    canShuffle: Boolean,
    shuffle: Boolean,
    canRepeat: Boolean,
    repeat: RepeatMode,
    haptic: (HapticFeedbackType) -> Unit,
    onBack: () -> Unit,
    onForward: () -> Unit,
    onShuffle: () -> Unit,
    onRepeat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val repeatOn = repeat == RepeatMode.REPEAT_MODE_ALL || repeat == RepeatMode.REPEAT_MODE_TRACK
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
    ) {
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_replay_10),
            contentDescription = "Back 10 seconds",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onBack()
            },
            enabled = enabled && canSeek,
        )
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_forward_10),
            contentDescription = "Forward 10 seconds",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onForward()
            },
            enabled = enabled && canSeek,
        )
        if (canShuffle) {
            DeckIconButton(
                icon = painterResource(R.drawable.ic_media_shuffle),
                contentDescription = "Shuffle",
                stateDescription = if (shuffle) "On" else "Off",
                tone = if (shuffle) DeckButtonTone.Accent else DeckButtonTone.Neutral,
                onClick = {
                    haptic(HapticFeedbackType.TextHandleMove)
                    onShuffle()
                },
                enabled = enabled,
            )
        }
        if (canRepeat) {
            DeckIconButton(
                icon = painterResource(
                    if (repeat == RepeatMode.REPEAT_MODE_TRACK) R.drawable.ic_media_repeat_one else R.drawable.ic_media_repeat,
                ),
                contentDescription = "Repeat",
                stateDescription = when (repeat) {
                    RepeatMode.REPEAT_MODE_ALL -> "All"
                    RepeatMode.REPEAT_MODE_TRACK -> "Track"
                    else -> "Off"
                },
                tone = if (repeatOn) DeckButtonTone.Accent else DeckButtonTone.Neutral,
                onClick = {
                    haptic(HapticFeedbackType.TextHandleMove)
                    onRepeat()
                },
                enabled = enabled,
            )
        }
    }
}

/**
 * Mute button that reflects [muted], then a volume slider with the percentage in mono. When the
 * PC cannot report its volume, two buttons send the volume key chords instead.
 */
@Composable
fun MediaVolumeRow(
    shownVolume: Double?,
    shownMuted: Boolean?,
    enabled: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    onMuteToggle: () -> Unit,
    onVolumeChange: (Float) -> Unit,
    onVolumeChangeFinished: () -> Unit,
    onVolumeDown: () -> Unit,
    onVolumeUp: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (shownMuted != null) {
            DeckIconButton(
                icon = painterResource(
                    if (shownMuted) R.drawable.ic_media_volume_off else R.drawable.ic_media_volume,
                ),
                contentDescription = if (shownMuted) "Unmute" else "Mute",
                onClick = {
                    haptic(HapticFeedbackType.TextHandleMove)
                    onMuteToggle()
                },
                enabled = enabled,
                tone = if (shownMuted) DeckButtonTone.Accent else DeckButtonTone.Neutral,
            )
        }
        if (shownVolume != null) {
            MediaSlider(
                fraction = shownVolume.toFloat(),
                enabled = enabled,
                label = "Volume",
                onChange = onVolumeChange,
                onChangeFinished = onVolumeChangeFinished,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = formatVolumePercent(shownVolume),
                style = DeckMonoSmall.copy(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                color = DeckText,
                maxLines = 1,
                modifier = Modifier.width(48.dp),
            )
        } else {
            DeckQuietButton(
                text = "Vol -",
                onClick = onVolumeDown,
                enabled = enabled,
                compact = true,
                minWidth = 72.dp,
                modifier = Modifier.weight(1f),
            )
            DeckQuietButton(
                text = "Vol +",
                onClick = onVolumeUp,
                enabled = enabled,
                compact = true,
                minWidth = 72.dp,
                modifier = Modifier.weight(1f),
            )
        }
    }
}
