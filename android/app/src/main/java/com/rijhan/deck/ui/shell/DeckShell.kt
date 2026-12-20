package com.rijhan.deck.ui.shell

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.R
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.components.ConnectionPill
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.layout.rememberDeckLayout
import com.rijhan.deck.ui.layout.tabScrollTarget
import com.rijhan.deck.ui.layout.TAB_SCROLL_WIDTH_DP
import com.rijhan.deck.ui.layout.tabsFitEqualWeight
import com.rijhan.deck.ui.pages.macros.rememberMacroReduceMotion
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMono
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOutline
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckAccentLabel
import java.util.Locale

private val HeaderHeight = 56.dp
private val StatusStripHeight = 36.dp
private val StatusStripCompactHeight = 28.dp
private val TabBarHeight = 56.dp
private val RailWidth = 88.dp
private val RailTabHeight = 48.dp
private val IndicatorThickness = 2.dp
private val TabLabelSlotHeight = 12.dp
private val RailInnerPadding = DeckSpacing.md
private val GearSize = 48.dp
private val GearSizeCompact = 36.dp

private val TabLabelStyle = TextStyle(
    fontFamily = DeckMono,
    fontWeight = FontWeight.Medium,
    fontSize = 10.sp,
    lineHeight = 12.sp,
    letterSpacing = 0.3.sp,
)

/**
 * Adaptive chrome for the home screen. Portrait stacks a slim header (page
 * title, connection status, optional page action, settings gear), the content
 * and a bottom tab bar.
 * Landscape puts a left rail of page icons beside a status strip with the same
 * items and the content. The content receives a plain Box that fills the space
 * left after the chrome.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DeckShell(
    title: String,
    connection: ConnectionState,
    rttMs: Long?,
    tabs: List<PageConfig>,
    selectedId: String?,
    onSelect: (PageConfig) -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
    pageAction: (@Composable () -> Unit)? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    val layout = rememberDeckLayout()
    val imeVisible = WindowInsets.isImeVisible
    if (layout.isLandscape) {
        Row(modifier = modifier.fillMaxSize()) {
            DeckRail(
                tabs = tabs,
                selectedId = selectedId,
                onSelect = onSelect,
                modifier = Modifier.fillMaxHeight(),
            )
            val stripWidthDp = layout.widthDp - RailWidth.value.toInt()
            Column(modifier = Modifier.weight(1f).fillMaxHeight()) {
                DeckStatusStrip(
                    title = title,
                    connection = connection,
                    rttMs = rttMs.takeIf { showRtt(stripWidthDp, pageAction != null) },
                    pageAction = pageAction,
                    onOpenSettings = onOpenSettings,
                    height = if (layout.isCompactHeight) {
                        StatusStripCompactHeight
                    } else {
                        StatusStripHeight
                    },
                )
                Box(modifier = Modifier.weight(1f).fillMaxWidth(), content = content)
            }
        }
    } else {
        Column(modifier = modifier.fillMaxSize()) {
            DeckHeader(
                title = title,
                connection = connection,
                rttMs = rttMs.takeIf { showRtt(layout.widthDp, pageAction != null) },
                pageAction = pageAction,
                onOpenSettings = onOpenSettings,
            )
            Box(modifier = Modifier.weight(1f).fillMaxWidth(), content = content)
            if (!imeVisible) {
                DeckTabBar(
                    tabs = tabs,
                    selectedId = selectedId,
                    onSelect = onSelect,
                )
            }
        }
    }
}

/**
 * Title, then status, the optional page action, and the gear. The title takes the leftover
 * width and ellipsises only when the header is out of room. Status and action wrap their content.
 */
@Composable
private fun DeckHeader(
    title: String,
    connection: ConnectionState,
    rttMs: Long?,
    pageAction: (@Composable () -> Unit)?,
    onOpenSettings: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(HeaderHeight)
            .padding(start = DeckSpacing.screenGutter, end = DeckSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        ConnectionStatus(connection = connection, rttMs = rttMs)
        pageAction?.invoke()
        SettingsGear(onClick = onOpenSettings, size = GearSize)
    }
}

@Composable
private fun DeckStatusStrip(
    title: String,
    connection: ConnectionState,
    rttMs: Long?,
    pageAction: (@Composable () -> Unit)?,
    onOpenSettings: () -> Unit,
    height: Dp,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(height)
            .padding(start = DeckSpacing.screenGutter, end = DeckSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        ConnectionStatus(connection = connection, rttMs = rttMs)
        pageAction?.invoke()
        SettingsGear(onClick = onOpenSettings, size = GearSizeCompact)
    }
}

@Composable
private fun ConnectionStatus(
    connection: ConnectionState,
    rttMs: Long?,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        ConnectionPill(state = connection, shortLabel = shortStatusLabel(connection))
        if (connection is ConnectionState.Ready && rttMs != null) {
            Text(
                text = "$rttMs ms",
                style = DeckMonoSmall,
                color = DeckMuted,
                maxLines = 1,
            )
        }
    }
}

/** Outlined circular settings button in the quiet button style. [size] is the full touch target. */
@Composable
private fun SettingsGear(
    onClick: () -> Unit,
    size: Dp,
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .size(size)
            .pressScale(interaction)
            .clip(CircleShape)
            .background(DeckSurfaceRaised, CircleShape)
            .border(1.dp, DeckOutline, CircleShape)
            .semantics { contentDescription = "Settings" }
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(R.drawable.ic_settings),
            contentDescription = null,
            tint = DeckText,
            modifier = Modifier.size(if (size >= GearSize) 24.dp else 20.dp),
        )
    }
}

@Composable
private fun DeckTabBar(
    tabs: List<PageConfig>,
    selectedId: String?,
    onSelect: (PageConfig) -> Unit,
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
            val availableDp = maxWidth.value.toInt()
            val fits = tabsFitEqualWeight(slots.size, availableDp)
            val availablePx = with(density) { maxWidth.roundToPx() }
            val scrollTabPx = with(density) { TAB_SCROLL_WIDTH_DP.dp.roundToPx() }
            val selectedIndex = slots.indexOfFirst { it.page.id == selectedId }
            LaunchedEffect(selectedIndex, fits, availablePx) {
                if (!fits && selectedIndex >= 0) {
                    scrollState.scrollTo(
                        tabScrollTarget(
                            tabStartPx = selectedIndex * scrollTabPx,
                            tabWidthPx = scrollTabPx,
                            viewportPx = availablePx,
                            contentPx = slots.size * scrollTabPx,
                        ),
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(TabBarHeight)
                    .then(if (fits) Modifier else Modifier.horizontalScroll(scrollState)),
            ) {
                slots.forEach { slot ->
                    DeckTabSlot(
                        slot = slot,
                        selected = slot.page.id == selectedId,
                        onSelect = onSelect,
                        fits = fits,
                        reduceMotion = reduceMotion,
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
    fits: Boolean,
    reduceMotion: Boolean,
) {
    AnimatedVisibility(
        visible = slot.present,
        modifier = if (fits) Modifier.weight(1f) else Modifier.width(TAB_SCROLL_WIDTH_DP.dp),
        enter = if (reduceMotion) EnterTransition.None else fadeIn(tween(TAB_EXIT_MS)) + expandHorizontally(),
        exit = if (reduceMotion) ExitTransition.None else fadeOut(tween(TAB_EXIT_MS)) + shrinkHorizontally(),
        label = "tabPresence",
    ) {
        DeckTab(
            page = slot.page,
            selected = selected,
            onSelect = onSelect,
            modifier = Modifier.fillMaxSize(),
        )
    }
}

@Composable
private fun DeckTab(
    page: PageConfig,
    selected: Boolean,
    onSelect: (PageConfig) -> Unit,
    modifier: Modifier,
) {
    val interaction = remember(page.id) { MutableInteractionSource() }
    val tint by animateColorAsState(
        targetValue = if (selected) DeckAccentLabel else DeckMuted,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "tabIcon",
    )
    Box(
        modifier = modifier
            .fillMaxHeight()
            .drawBehind {
                if (selected) {
                    drawRect(DeckPrimary, size = Size(size.width, IndicatorThickness.toPx()))
                }
            }
            .pressScale(interaction)
            .semantics(mergeDescendants = true) { contentDescription = page.title }
            .selectable(
                selected = selected,
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Tab,
                onClick = { onSelect(page) },
            ),
        contentAlignment = Alignment.Center,
    ) {
        PageIconStack(page = page, selected = selected, tint = tint)
    }
}

/**
 * Icon with the page title under it. The title slot has a fixed height so the
 * icon stays put when the selection moves. Only the selected page draws a title.
 */
@Composable
private fun PageIconStack(
    page: PageConfig,
    selected: Boolean,
    tint: Color,
) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        PageIcon(type = page.type, tint = tint)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(TabLabelSlotHeight),
            contentAlignment = Alignment.Center,
        ) {
            if (selected) {
                Text(
                    text = page.title.uppercase(Locale.US),
                    style = TabLabelStyle,
                    color = DeckAccentLabel,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun DeckRail(
    tabs: List<PageConfig>,
    selectedId: String?,
    onSelect: (PageConfig) -> Unit,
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
                    RailTab(
                        page = page,
                        selected = page.id == selectedId,
                        onSelect = onSelect,
                    )
                }
            }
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

@Composable
private fun RailTab(
    page: PageConfig,
    selected: Boolean,
    onSelect: (PageConfig) -> Unit,
) {
    val interaction = remember(page.id) { MutableInteractionSource() }
    val tint by animateColorAsState(
        targetValue = if (selected) DeckAccentLabel else DeckMuted,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "railTabIcon",
    )
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(RailTabHeight)
            .drawBehind {
                if (selected) {
                    drawRect(DeckPrimary, size = Size(IndicatorThickness.toPx(), size.height))
                }
            }
            .pressScale(interaction)
            .semantics(mergeDescendants = true) { contentDescription = page.title }
            .selectable(
                selected = selected,
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Tab,
                onClick = { onSelect(page) },
            )
            .padding(horizontal = RailInnerPadding),
        contentAlignment = Alignment.Center,
    ) {
        PageIconStack(page = page, selected = selected, tint = tint)
    }
}
