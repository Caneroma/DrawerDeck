package com.rijhan.deck.ui.shell

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import com.rijhan.deck.R
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckWarning
import com.rijhan.deck.ui.theme.toFiniteSpec

/**
 * The settings gear as a page-like item. It is not a page: it opens the settings sheet and is
 * selected only while the sheet is open. It has no text label, only the icon. A small dot on the
 * gear shows the connection level. The dot is never the only signal: the item description names
 * the state in words.
 */
@Composable
internal fun SettingsNavItem(
    indicator: ConnectionIndicator,
    selected: Boolean,
    edge: IndicatorEdge,
    onClick: () -> Unit,
    modifier: Modifier,
) {
    NavItem(
        title = "Settings",
        description = "Settings, ${indicator.label}",
        selected = selected,
        edge = edge,
        onClick = onClick,
        modifier = modifier,
        labelled = false,
    ) { tint ->
        GearWithLinkDot(level = indicator.level, tint = tint)
    }
}

@Composable
private fun GearWithLinkDot(level: LinkLevel, tint: Color) {
    val dotColor by animateColorAsState(
        targetValue = linkLevelColor(level),
        animationSpec = DeckMotion.fade.toFiniteSpec(),
        label = "linkDot",
    )
    Box(modifier = Modifier.size(24.dp)) {
        Icon(
            painter = painterResource(R.drawable.ic_settings),
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(24.dp),
        )
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .offset(x = 4.dp, y = (-4).dp)
                .size(12.dp)
                .clip(CircleShape)
                .background(dotColor, CircleShape)
                .border(2.dp, DeckSurface, CircleShape),
        )
    }
}

/** Dot and banner colour for each level. Green, amber and red, always paired with words. */
internal fun linkLevelColor(level: LinkLevel): Color = when (level) {
    LinkLevel.CONNECTED -> DeckSuccess
    LinkLevel.RECONNECTING -> DeckWarning
    LinkLevel.OFFLINE -> DeckDanger
}
