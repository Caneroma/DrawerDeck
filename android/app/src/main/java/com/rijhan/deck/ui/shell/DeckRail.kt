package com.rijhan.deck.ui.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.layout.RAIL_WIDTH_DP
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurface

private val RailWidth = RAIL_WIDTH_DP.dp
private val RailTabHeight = 48.dp

/**
 * Landscape rail: the PC pages down the side, scrolling if they do not fit. Settings sits alone at
 * the bottom, below a divider.
 */
@Composable
internal fun DeckRail(
    tabs: List<PageConfig>,
    selectedId: String?,
    settingsOpen: Boolean,
    updateAvailable: Boolean = false,
    indicator: ConnectionIndicator,
    onSelect: (PageConfig) -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier,
) {
    Box(
        modifier = modifier
            .width(RailWidth)
            .background(DeckSurface),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(vertical = DeckSpacing.sm),
        ) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
            ) {
                tabs.forEach { page ->
                    NavItem(
                        title = page.title,
                        description = page.title,
                        selected = !settingsOpen && page.id == selectedId,
                        edge = IndicatorEdge.START,
                        onClick = { onSelect(page) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(RailTabHeight),
                    ) { tint ->
                        PageIcon(type = page.type, tint = tint)
                    }
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = DeckSpacing.md)
                    .height(1.dp)
                    .background(DeckHairline),
            )
            SettingsNavItem(
                indicator = indicator,
                updateAvailable = updateAvailable,
                selected = settingsOpen,
                edge = IndicatorEdge.START,
                onClick = onOpenSettings,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(RailTabHeight),
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .width(1.dp)
                .fillMaxHeight()
                .background(DeckHairline),
        )
    }
}
