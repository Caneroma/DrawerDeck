package com.rijhan.deck.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.WindowStatus
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning

/** Shared instrument-panel card surface used by every page. */
@Composable
fun DeckCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier,
        color = DeckSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, DeckSurfaceRaised),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            content = content,
        )
    }
}

/** Threshold color for a usage percentage; shared by meters and their labels. */
fun usageLevelColor(usedPercent: Double, status: WindowStatus): Color = when {
    status == WindowStatus.WINDOW_STATUS_LIMIT_REACHED || usedPercent >= 90.0 -> DeckDanger
    usedPercent >= 70.0 -> DeckWarning
    else -> DeckText
}

fun meterColor(usedPercent: Double, status: WindowStatus): Color = when {
    status == WindowStatus.WINDOW_STATUS_LIMIT_REACHED || usedPercent >= 90.0 -> DeckDanger
    usedPercent >= 70.0 -> DeckWarning
    status == WindowStatus.WINDOW_STATUS_UNKNOWN -> DeckMuted
    else -> DeckPrimary
}

/** Thin rounded usage meter; fills from the left. */
@Composable
fun Meter(
    usedPercent: Double,
    status: WindowStatus = WindowStatus.WINDOW_STATUS_OK,
    modifier: Modifier = Modifier,
    colorOverride: Color? = null,
) {
    val fraction = if (usedPercent.isNaN()) {
        0f
    } else {
        (usedPercent.coerceIn(0.0, 100.0) / 100.0).toFloat()
    }
    val barColor = colorOverride ?: meterColor(usedPercent, status)
    Box(
        modifier = modifier
            .height(6.dp)
            .clip(RoundedCornerShape(4.dp))
            .background(DeckSurfaceRaised),
    ) {
        if (fraction > 0f) {
            Box(
                modifier = Modifier
                    .fillMaxHeight()
                    .fillMaxWidth(fraction)
                    .background(barColor),
            )
        }
    }
}

/** Compact rounded status badge with a tinted background and colored text. */
@Composable
fun StatusBadge(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        color = color.copy(alpha = 0.16f),
        shape = RoundedCornerShape(8.dp),
        border = BorderStroke(1.dp, color.copy(alpha = 0.35f)),
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.Medium,
            color = color,
            maxLines = 1,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
        )
    }
}

/** Centered empty/loading state used when no live data has arrived yet. */
@Composable
fun EmptyState(
    title: String,
    body: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 40.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = DeckText,
            textAlign = TextAlign.Center,
        )
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = DeckMuted,
            textAlign = TextAlign.Center,
        )
    }
}

/** Colored dot plus connection label, compact enough for a 360dp top bar. */
@Composable
fun ConnectionPill(
    state: ConnectionState,
    modifier: Modifier = Modifier,
) {
    val label: String
    val dotColor: Color
    when (state) {
        ConnectionState.Disconnected -> {
            label = "Offline"
            dotColor = DeckMuted
        }
        ConnectionState.Connecting -> {
            label = "Connecting"
            dotColor = DeckWarning
        }
        ConnectionState.Pairing -> {
            label = "Pairing"
            dotColor = DeckWarning
        }
        ConnectionState.AwaitingApproval -> {
            label = "Awaiting approval"
            dotColor = DeckWarning
        }
        ConnectionState.Authenticating -> {
            label = "Signing in"
            dotColor = DeckWarning
        }
        is ConnectionState.Ready -> {
            label = "Connected"
            dotColor = DeckSuccess
        }
        is ConnectionState.Reconnecting -> {
            label = "Reconnecting"
            dotColor = DeckWarning
        }
        is ConnectionState.Failed -> {
            label = "Failed"
            dotColor = DeckDanger
        }
    }
    Surface(
        modifier = modifier,
        color = DeckSurface,
        shape = RoundedCornerShape(8.dp),
        border = BorderStroke(1.dp, DeckSurfaceRaised),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = DeckText,
                maxLines = 1,
            )
        }
    }
}

/** Section title row with optional muted trailing count/text. */
@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    trailing: String? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = DeckText,
            modifier = Modifier.weight(1f),
        )
        if (trailing != null) {
            Text(
                text = trailing,
                style = MaterialTheme.typography.labelSmall,
                color = DeckMuted,
                maxLines = 1,
            )
        }
    }
}
