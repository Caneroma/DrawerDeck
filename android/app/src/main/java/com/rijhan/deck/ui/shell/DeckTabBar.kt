package com.rijhan.deck.ui.shell

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.layout.tabScrollTarget
import com.rijhan.deck.ui.pages.macros.rememberMacroReduceMotion
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckSurface

private val TabBarHeight = 56.dp

/**
 * The bottom bar: one item per visible PC page, then Settings. Items share the width while each
 * stays at least 48 dp. Otherwise the bar scrolls and keeps the selected item in view.
 */
@Composable
internal fun DeckTabBar(
    tabs: List<PageConfig>,
    selectedId: String?,
    settingsOpen: Boolean,
    indicator: ConnectionIndicator,
    onSelect: (PageConfig) -> Unit,
    onOpenSettings: () -> Unit,
) {
    val density = LocalDensity.current
    val scrollState = rememberScrollState()
    val reduceMotion = rememberMacroReduceMotion()
    val slots = rememberTabSlots(tabs, reduceMotion)
    val itemCount = slots.size + 1
    Column(modifier = Modifier.fillMaxWidth()) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(1.dp)
                .background(DeckHairline),
        )
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .background(DeckSurface),
        ) {
            val sizing = tabBarSizing(itemCount, maxWidth.value.toInt())
            val viewportPx = with(density) { maxWidth.roundToPx() }
            val itemPx = with(density) { sizing.itemWidthDp.dp.roundToPx() }
            val selectedIndex = if (settingsOpen) slots.size else slots.indexOfFirst { it.page.id == selectedId }
            LaunchedEffect(selectedIndex, sizing.scrolls, viewportPx) {
                if (sizing.scrolls && selectedIndex >= 0) {
                    scrollState.scrollTo(
                        tabScrollTarget(
                            tabStartPx = selectedIndex * itemPx,
                            tabWidthPx = itemPx,
                            viewportPx = viewportPx,
                            contentPx = itemCount * itemPx,
                        ),
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(TabBarHeight)
                    .then(if (sizing.scrolls) Modifier.horizontalScroll(scrollState) else Modifier),
            ) {
                slots.forEach { slot ->
                    DeckTabSlot(
                        slot = slot,
                        selected = !settingsOpen && slot.page.id == selectedId,
                        onSelect = onSelect,
                        scrolls = sizing.scrolls,
                        widthDp = sizing.itemWidthDp,
                        reduceMotion = reduceMotion,
                    )
                }
                SettingsNavItem(
                    indicator = indicator,
                    selected = settingsOpen,
                    edge = IndicatorEdge.TOP,
                    onClick = onOpenSettings,
                    modifier = shareOrWidth(sizing.scrolls, sizing.itemWidthDp).fillMaxHeight(),
                )
            }
        }
    }
}

/** One tab that fades and resizes in or out when the PC adds or removes its page. */
@Composable
private fun RowScope.DeckTabSlot(
    slot: TabSlot,
    selected: Boolean,
    onSelect: (PageConfig) -> Unit,
    scrolls: Boolean,
    widthDp: Int,
    reduceMotion: Boolean,
) {
    AnimatedVisibility(
        visible = slot.present,
        modifier = shareOrWidth(scrolls, widthDp),
        enter = if (reduceMotion) EnterTransition.None else fadeIn(tween(TAB_EXIT_MS)) + expandHorizontally(),
        exit = if (reduceMotion) ExitTransition.None else fadeOut(tween(TAB_EXIT_MS)) + shrinkHorizontally(),
        label = "tabPresence",
    ) {
        NavItem(
            title = slot.page.title,
            description = slot.page.title,
            selected = selected,
            edge = IndicatorEdge.TOP,
            onClick = { onSelect(slot.page) },
            modifier = Modifier.fillMaxSize(),
        ) { tint ->
            PageIcon(type = slot.page.type, tint = tint)
        }
    }
}

/** An equal share of the bar when it does not scroll, otherwise the fixed scrolling width. */
private fun RowScope.shareOrWidth(scrolls: Boolean, widthDp: Int): Modifier =
    if (scrolls) Modifier.width(widthDp.dp) else Modifier.weight(1f)
