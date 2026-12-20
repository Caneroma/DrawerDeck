package com.rijhan.deck.ui.pages.media

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.R
import com.rijhan.deck.proto.RepeatMode
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckIconButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.toFiniteSpec
import com.rijhan.deck.ui.theme.DeckOnPrimary
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckText

private const val DisabledAlpha = 0.45f
private val TransportSlot = 48.dp
private val PlayLargeThreshold = 72.dp
internal const val UNSUPPORTED_CONTROLS = "This player does not accept controls"
internal const val NO_PREVIOUS = "No previous track"
internal const val NO_NEXT = "No next track"
internal const val UNSUPPORTED_SEEK = "This player cannot seek"
private val SkipGap = 16.dp

/** Play or pause in a circle. The glyph pops between the two states; reduced motion snaps. */
@Composable
fun MediaPlayButton(
    playing: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    size: Dp,
    modifier: Modifier = Modifier,
    reason: String? = null,
) {
    val interaction = remember { MutableInteractionSource() }
    val reduceMotion = rememberMediaReduceMotion()
    val label = if (playing) "Pause" else "Play"
    val glyph = if (size >= PlayLargeThreshold) 32.dp else 28.dp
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
                if (reason != null) stateDescription = reason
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
        val glyphSpec = DeckMotion.fade.toFiniteSpec<Float>()
        AnimatedContent(
            targetState = playing,
            transitionSpec = {
                if (reduceMotion) {
                    EnterTransition.None togetherWith ExitTransition.None
                } else {
                    (fadeIn(glyphSpec) + scaleIn(glyphSpec, initialScale = 0.7f)) togetherWith
                        (fadeOut(glyphSpec) + scaleOut(glyphSpec, targetScale = 0.7f))
                }
            },
            label = "playPauseGlyph",
        ) { isPlaying ->
            Icon(
                painter = painterResource(if (isPlaying) R.drawable.ic_media_pause else R.drawable.ic_media_play),
                contentDescription = null,
                tint = DeckOnPrimary,
                modifier = Modifier.size(glyph),
            )
        }
    }
}


/**
 * Previous, big play or pause, and next in the middle. Shuffle and repeat sit at the two edges.
 * The edge slots keep their width when the player cannot shuffle or repeat, so the cluster stays
 * centred. Unavailable controls are dimmed and say why.
 */
@Composable
fun MediaTransportRow(
    playing: Boolean,
    ready: Boolean,
    canControl: Boolean,
    canPrevious: Boolean,
    canNext: Boolean,
    canShuffle: Boolean,
    shuffle: Boolean,
    canRepeat: Boolean,
    repeat: RepeatMode,
    playSize: Dp,
    gap: Dp,
    haptic: (HapticFeedbackType) -> Unit,
    onPrevious: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    onShuffle: () -> Unit,
    onRepeat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val repeatOn = repeat == RepeatMode.REPEAT_MODE_ALL || repeat == RepeatMode.REPEAT_MODE_TRACK
    val controlReason = mediaUnavailableReason(ready, canControl, UNSUPPORTED_CONTROLS)
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(gap, Alignment.CenterHorizontally),
    ) {
        Box(modifier = Modifier.size(TransportSlot), contentAlignment = Alignment.Center) {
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
                    enabled = ready && canControl,
                )
            }
        }
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_previous),
            contentDescription = "Previous",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onPrevious()
            },
            enabled = ready && canControl && canPrevious,
            stateDescription = mediaUnavailableReason(ready, canControl && canPrevious, NO_PREVIOUS),
        )
        MediaPlayButton(
            playing = playing,
            enabled = ready && canControl,
            size = playSize,
            reason = controlReason,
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
            enabled = ready && canControl && canNext,
            stateDescription = mediaUnavailableReason(ready, canControl && canNext, NO_NEXT),
        )
        Box(modifier = Modifier.size(TransportSlot), contentAlignment = Alignment.Center) {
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
                    enabled = ready && canControl,
                )
            }
        }
    }
}

/** Back 10 seconds and forward 10 seconds. Shown only on landscape and tablet pages. */
@Composable
fun MediaSkipButtons(
    ready: Boolean,
    canSeek: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    onBack: () -> Unit,
    onForward: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val reason = mediaUnavailableReason(ready, canSeek, UNSUPPORTED_SEEK)
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(SkipGap, Alignment.CenterHorizontally),
    ) {
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_replay_10),
            contentDescription = "Back 10 seconds",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onBack()
            },
            enabled = ready && canSeek,
            stateDescription = reason,
        )
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_forward_10),
            contentDescription = "Forward 10 seconds",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onForward()
            },
            enabled = ready && canSeek,
            stateDescription = reason,
        )
    }
}

/**
 * Mute button that reflects [shownMuted], then the volume wheel with the percentage in mono. When
 * the PC cannot report its volume, two buttons send the volume key chords instead.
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
    val reason = mediaUnavailableReason(enabled, supported = true, unsupportedText = "")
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
                stateDescription = if (shownMuted) "Muted" else "Sound on",
                onClick = {
                    haptic(HapticFeedbackType.TextHandleMove)
                    onMuteToggle()
                },
                enabled = enabled,
                tone = if (shownMuted) DeckButtonTone.Accent else DeckButtonTone.Neutral,
            )
        }
        if (shownVolume != null) {
            VolumeWheel(
                fraction = shownVolume.toFloat(),
                muted = shownMuted == true,
                enabled = enabled,
                haptic = haptic,
                onChange = onVolumeChange,
                onChangeFinished = onVolumeChangeFinished,
                onUnmute = onMuteToggle,
                modifier = Modifier.weight(1f),
                disabledReason = reason,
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
