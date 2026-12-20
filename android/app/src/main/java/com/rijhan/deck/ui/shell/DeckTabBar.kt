package com.rijhan.deck.ui.shell

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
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
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.toFiniteSpec
import com.rijhan.deck.ui.theme.DeckSurface

private val TabBarHeight = 56.dp

/**
 * The bottom bar: one item per visible PC page, then Settings. Items share the width while each
 * stays at least 48 dp. Otherwise the pages scroll and keep the selected item in view, and
 * Settings stays pinned at the end.
 */
@Composable
internal fun DeckTabBar(
    tabs: List<PageConfig>,
    selectedId: String?,
    settingsOpen: Boolean,
    updateAvailable: Boolean = false,
    indicator: ConnectionIndicator,
    onSelect: (PageConfig) -> Unit,
    onOpenSettings: () -> Unit,
) {
    val density = LocalDensity.current
    val scrollState = rememberScrollState()
    val reduceMotion = rememberMacroReduceMotion()
    val slots = rememberTabSlots(tabs, reduceMotion)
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
            val sizing = tabBarSizing(slots.size + 1, maxWidth.value.toInt())
            val pageViewportPx = with(density) { (maxWidth - sizing.settingsWidthDp.dp).roundToPx() }
            val itemPx = with(density) { sizing.itemWidthDp.dp.roundToPx() }
            val selectedIndex = if (settingsOpen) -1 else slots.indexOfFirst { it.page.id == selectedId }
            LaunchedEffect(selectedIndex, sizing.scrolls, pageViewportPx) {
                if (sizing.scrolls && selectedIndex >= 0) {
                    scrollState.scrollTo(
                        tabScrollTarget(
                            tabStartPx = selectedIndex * itemPx,
                            tabWidthPx = itemPx,
                            viewportPx = pageViewportPx,
                            contentPx = slots.size * itemPx,
                        ),
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(TabBarHeight),
            ) {
                if (sizing.scrolls) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .horizontalScroll(scrollState),
                    ) {
                        slots.forEach { slot ->
                            DeckTabSlot(
                                slot = slot,
                                selected = slot.page.id == selectedId && !settingsOpen,
                                onSelect = onSelect,
                                scrolls = true,
                                widthDp = sizing.itemWidthDp,
                                reduceMotion = reduceMotion,
                            )
                        }
                    }
                    SettingsNavItem(
                        indicator = indicator,
                        updateAvailable = updateAvailable,
                        selected = settingsOpen,
                        edge = IndicatorEdge.TOP,
                        onClick = onOpenSettings,
                        modifier = Modifier.width(sizing.settingsWidthDp.dp).fillMaxHeight(),
                    )
                } else {
                    slots.forEach { slot ->
                        DeckTabSlot(
                            slot = slot,
                            selected = slot.page.id == selectedId && !settingsOpen,
                            onSelect = onSelect,
                            scrolls = false,
                            widthDp = sizing.itemWidthDp,
                            reduceMotion = reduceMotion,
                        )
                    }
                    SettingsNavItem(
                        indicator = indicator,
                        updateAvailable = updateAvailable,
                        selected = settingsOpen,
                        edge = IndicatorEdge.TOP,
                        onClick = onOpenSettings,
                        modifier = Modifier.weight(1f).fillMaxHeight(),
                    )
                }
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
        enter = if (reduceMotion) EnterTransition.None else fadeIn(DeckMotion.fade.toFiniteSpec()) + expandHorizontally(),
        exit = if (reduceMotion) ExitTransition.None else fadeOut(DeckMotion.fade.toFiniteSpec()) + shrinkHorizontally(),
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
