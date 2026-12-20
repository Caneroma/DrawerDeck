package com.rijhan.deck.ui.pages.media

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOutline
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText

/** The player name as plain text, used when the PC has exactly one player. */
@Composable
fun MediaPlayerName(label: String, modifier: Modifier = Modifier) {
    Text(
        text = label,
        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
        color = DeckMuted,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}

/**
 * The player pill. Tapping it opens a menu of every player with its state. Choosing one calls
 * [onSelect] with the player id; the host keeps that choice for the session.
 */
@Composable
fun MediaPlayerDropdown(
    players: List<MediaPlayer>,
    activeId: String,
    enabled: Boolean,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val entries = remember(players, activeId) { playerMenuEntries(players, activeId) }
    val shown = entries.firstOrNull { it.selected }
    var expanded by remember { mutableStateOf(false) }
    Box(modifier = modifier) {
        PlayerPill(
            label = shown?.label.orEmpty(),
            playing = shown?.playing == true,
            enabled = enabled,
            expanded = expanded && enabled,
            onClick = { expanded = true },
        )
        DropdownMenu(
            expanded = expanded && enabled,
            onDismissRequest = { expanded = false },
            shape = DeckShapes.tray,
            containerColor = DeckSurfaceRaised,
        ) {
            entries.forEach { entry ->
                DropdownMenuItem(
                    text = {
                        Text(
                            text = entry.label,
                            style = MaterialTheme.typography.bodyLarge.copy(
                                fontWeight = if (entry.selected) FontWeight.SemiBold else FontWeight.Normal,
                            ),
                            color = if (entry.selected) DeckText else DeckMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    },
                    leadingIcon = { PlayingIndicator(playing = entry.playing) },
                    onClick = {
                        expanded = false
                        onSelect(entry.id)
                    },
                    modifier = Modifier.semantics {
                        stateDescription = if (entry.selected) "${entry.stateLabel}, selected" else entry.stateLabel
                    },
                )
            }
        }
    }
}

@Composable
private fun PlayerPill(
    label: String,
    playing: Boolean,
    enabled: Boolean,
    expanded: Boolean,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .height(PillHeight)
            .widthIn(max = PillMaxWidth)
            .pressScale(interaction, enabled)
            .background(DeckSurfaceRaised, RoundedCornerShape(percent = 50))
            .border(
                width = 1.dp,
                color = if (expanded) DeckPrimary else DeckOutline,
                shape = RoundedCornerShape(percent = 50),
            )
            .semantics {
                contentDescription = "Player: $label"
                role = Role.Button
                stateDescription = when {
                    !enabled -> "Unavailable"
                    expanded -> "Menu open"
                    else -> "Menu closed"
                }
            }
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(start = 14.dp, end = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (playing) PlayingIndicator(playing = true)
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
            color = if (enabled) DeckText else DeckMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        Chevron(up = expanded, color = DeckMuted)
    }
}

/** Green dot while the player plays. Nothing is drawn otherwise, so the labels stay aligned. */
@Composable
private fun PlayingIndicator(playing: Boolean) {
    Box(modifier = Modifier.size(IndicatorSize)) {
        if (playing) {
            Box(
                modifier = Modifier
                    .size(IndicatorSize)
                    .clip(CircleShape)
                    .background(DeckSuccess),
            )
        }
    }
}

/** A small chevron drawn in code: down when closed, up when the menu is open. */
@Composable
private fun Chevron(up: Boolean, color: Color) {
    Canvas(modifier = Modifier.size(ChevronSize)) {
        val w = size.width
        val h = size.height
        val path = Path().apply {
            if (up) {
                moveTo(w * 0.2f, h * 0.65f)
                lineTo(w * 0.5f, h * 0.35f)
                lineTo(w * 0.8f, h * 0.65f)
            } else {
                moveTo(w * 0.2f, h * 0.35f)
                lineTo(w * 0.5f, h * 0.65f)
                lineTo(w * 0.8f, h * 0.35f)
            }
        }
        drawPath(
            path = path,
            color = color,
            style = Stroke(width = 1.6.dp.toPx(), cap = StrokeCap.Round),
        )
    }
}

private val PillHeight = 40.dp
private val PillMaxWidth = 240.dp
private val IndicatorSize = 8.dp
private val ChevronSize = 10.dp
