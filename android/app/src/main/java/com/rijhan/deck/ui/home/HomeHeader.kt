package com.rijhan.deck.ui.home

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.ui.shell.connectionIndicator
import com.rijhan.deck.ui.shell.linkLevelColor
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.toFiniteSpec

/** Home header: the paired PC name and the live connection dot with its state in words. */
@Composable
fun HomeHeader(
    hostName: String,
    connection: ConnectionState,
    modifier: Modifier = Modifier,
) {
    val indicator = connectionIndicator(connection)
    val dotColor by animateColorAsState(
        targetValue = linkLevelColor(indicator.level),
        animationSpec = DeckMotion.fade.toFiniteSpec(),
        label = "homeLinkDot",
    )
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.screenGutter,
                top = DeckSpacing.md,
                bottom = DeckSpacing.sm,
            ),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
    ) {
        Text(
            text = hostName,
            style = MaterialTheme.typography.headlineMedium,
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(dotColor, CircleShape),
            )
            Text(
                text = indicator.label,
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                maxLines = 1,
            )
        }
    }
}
