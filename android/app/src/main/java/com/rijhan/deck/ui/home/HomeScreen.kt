package com.rijhan.deck.ui.home

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.R
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MediaAction
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.ui.components.CardSlot
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.DeckIconButton
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.EqualHeightCardColumn
import com.rijhan.deck.ui.components.Meter
import com.rijhan.deck.ui.components.StateCopy
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.pages.macros.ConfirmRunDialog
import com.rijhan.deck.ui.pages.macros.MacroKey
import com.rijhan.deck.ui.pages.macros.MacrosFormat
import com.rijhan.deck.ui.pages.media.MediaPlayButton
import com.rijhan.deck.ui.pages.media.NO_NEXT
import com.rijhan.deck.ui.pages.media.NO_PREVIOUS
import com.rijhan.deck.ui.pages.media.UNSUPPORTED_CONTROLS
import com.rijhan.deck.ui.pages.media.mediaActionRequest
import com.rijhan.deck.ui.pages.media.mediaUnavailableReason
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import kotlin.math.roundToInt

/**
 * The grouped remote home: live previews and quick actions for Monitor, Buttons, Media and Input
 * in the PC layout order, plus the quiet Settings row. The header is supplied by the shell.
 */
@Composable
fun HomeScreen(
    groups: List<HomeGroup>,
    connection: ConnectionState,
    system: SystemSnapshot?,
    macros: MacroList?,
    media: MediaSnapshot?,
    haptics: Boolean,
    onOpenGroup: (HomeGroupId, String?) -> Unit,
    onOpenSettings: () -> Unit,
    onRunMacro: (Macro, Boolean) -> Unit,
    onMediaControl: (MediaControlRequest) -> Unit,
    loadMacroIcon: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
) {
    val ready = connection is ConnectionState.Ready
    val haptic = rememberHaptic(haptics)
    val monitorCard = homeMonitor(system)
    val macroCard = homeMacroCard(macros)
    val mediaCard = homeMediaCard(media, ready)
    var pendingConfirm by remember { mutableStateOf<Macro?>(null) }
    val lastTapAt = remember { mutableMapOf<String, Long>() }

    LaunchedEffect(macros) {
        val pending = pendingConfirm ?: return@LaunchedEffect
        if (macros == null || macros.macrosList.none { it.id == pending.id }) {
            pendingConfirm = null
        }
    }

    val onTapMacro: (Macro) -> Unit = { macro ->
        val running = MacrosFormat.isRunning(macros?.runsList.orEmpty(), macro.id)
        if (ready && !running) {
            if (macro.confirm) {
                pendingConfirm = macro
            } else {
                val now = System.currentTimeMillis()
                val last = lastTapAt[macro.id]
                val duplicateTap = last != null && now - last in 0 until 600L
                if (!duplicateTap) {
                    lastTapAt[macro.id] = now
                    onRunMacro(macro, false)
                }
            }
        }
    }

    if (groups.isEmpty()) {
        Column(
            modifier = modifier
                .fillMaxSize()
                .padding(DeckSpacing.xxl),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            EmptyState(
                state = StateCopy.noPagesVisible,
                action = {
                    DeckPrimaryButton(
                        text = StateCopy.openSettings,
                        onClick = onOpenSettings,
                    )
                },
            )
        }
    } else {
        BoxWithConstraints(modifier = modifier.fillMaxSize()) {
            val columns = homeGridColumns(maxWidth.value.toInt())
            val slots = buildList {
                groups.forEach { group ->
                    add(
                        CardSlot(1) { cardModifier ->
                            HomeGroupCard(
                                group = group,
                                ready = ready,
                                monitorCard = monitorCard,
                                macroCard = macroCard,
                                macroRuns = macros?.runsList.orEmpty(),
                                mediaCard = mediaCard,
                                haptic = haptic,
                                onOpen = { onOpenGroup(group.id, null) },
                                onOpenSegment = { pageId -> onOpenGroup(group.id, pageId) },
                                onTapMacro = onTapMacro,
                                onMediaControl = onMediaControl,
                                loadMacroIcon = loadMacroIcon,
                                modifier = cardModifier,
                            )
                        },
                    )
                }
                add(
                    CardSlot(columns) { cardModifier ->
                        HomeSettingsRow(
                            onOpenSettings = onOpenSettings,
                            modifier = cardModifier,
                        )
                    },
                )
            }
            EqualHeightCardColumn(
                slots = slots,
                columns = columns,
                gap = DeckSpacing.cardGap,
                contentPadding = PaddingValues(
                    start = DeckSpacing.screenGutter,
                    end = DeckSpacing.screenGutter,
                    top = DeckSpacing.sm,
                    bottom = DeckSpacing.xxl,
                ),
                modifier = Modifier.fillMaxSize(),
            )
        }
    }

    val pending = pendingConfirm
    if (pending != null) {
        ConfirmRunDialog(
            macro = pending,
            ready = ready,
            onConfirm = {
                pendingConfirm = null
                onRunMacro(pending, true)
            },
            onDismiss = { pendingConfirm = null },
        )
    }
}

@Composable
private fun HomeGroupCard(
    group: HomeGroup,
    ready: Boolean,
    monitorCard: HomeMonitorCard,
    macroCard: HomeMacroCard,
    macroRuns: List<MacroRun>,
    mediaCard: HomeMediaCard,
    haptic: (HapticFeedbackType) -> Unit,
    onOpen: () -> Unit,
    onOpenSegment: (String) -> Unit,
    onTapMacro: (Macro) -> Unit,
    onMediaControl: (MediaControlRequest) -> Unit,
    loadMacroIcon: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
) {
    DeckCard(
        modifier = modifier,
        contentPadding = PaddingValues(DeckSpacing.lg),
    ) {
        CardHeader(
            title = group.title,
            caption = when (group.id) {
                HomeGroupId.BUTTONS -> macroCard.caption
                HomeGroupId.MEDIA -> mediaCard.caption
                else -> null
            },
            onClick = onOpen,
        )
        when (group.id) {
            HomeGroupId.MONITOR -> MonitorPreview(monitorCard)
            HomeGroupId.BUTTONS -> MacroKeysRow(
                keys = macroCard.keys,
                runs = macroRuns,
                ready = ready,
                onClick = onTapMacro,
                loadIcon = loadMacroIcon,
            )
            HomeGroupId.MEDIA -> MediaPreview(
                card = mediaCard,
                ready = ready,
                haptic = haptic,
                onControl = onMediaControl,
            )
            HomeGroupId.INPUT -> InputChips(
                pages = group.pages,
                onOpenSegment = onOpenSegment,
            )
        }
    }
}

@Composable
private fun CardHeader(
    title: String,
    caption: String?,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 48.dp)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onClick = onClick,
            )
            .semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.SemiBold),
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (caption != null) {
                Text(
                    text = caption,
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        ChevronRight()
    }
}

@Composable
private fun ChevronRight() {
    Canvas(modifier = Modifier.size(18.dp)) {
        val stroke = 1.8.dp.toPx()
        drawLine(
            color = DeckMuted,
            start = Offset(size.width * 0.35f, size.height * 0.2f),
            end = Offset(size.width * 0.68f, size.height * 0.5f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
        drawLine(
            color = DeckMuted,
            start = Offset(size.width * 0.68f, size.height * 0.5f),
            end = Offset(size.width * 0.35f, size.height * 0.8f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
    }
}

@Composable
private fun MonitorPreview(card: HomeMonitorCard) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
        ) {
            MonitorMetric(
                label = "CPU",
                value = card.cpuText,
                fraction = card.cpuFraction,
                modifier = Modifier.weight(1f),
            )
            MonitorMetric(
                label = "GPU",
                value = card.gpuText,
                fraction = card.gpuFraction,
                modifier = Modifier.weight(1f),
            )
        }
        card.fanText?.let { fan ->
            Text(
                text = "Fan $fan",
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun MonitorMetric(
    label: String,
    value: String,
    fraction: Float,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = DeckMuted,
            maxLines = 1,
        )
        Text(
            text = value,
            style = DeckMonoNumeric,
            color = DeckText,
            maxLines = 1,
        )
        Meter(
            usedPercent = fraction * 100.0,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun MacroKeysRow(
    keys: List<Macro>,
    runs: List<MacroRun>,
    ready: Boolean,
    onClick: (Macro) -> Unit,
    loadIcon: suspend (String) -> ByteArray?,
) {
    if (keys.isEmpty()) return
    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val gap = DeckSpacing.sm
        val slot = ((maxWidth - gap * 3) / 4).coerceAtMost(88.dp)
        val keySizeDp = slot.value.roundToInt().coerceAtLeast(1)
        Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
            keys.forEach { macro ->
                MacroKey(
                    macro = macro,
                    ready = ready,
                    running = MacrosFormat.isRunning(runs, macro.id),
                    keySizeDp = keySizeDp,
                    onClick = { onClick(macro) },
                    loadIcon = loadIcon,
                    modifier = Modifier.width(slot),
                )
            }
        }
    }
}

@Composable
private fun MediaPreview(
    card: HomeMediaCard,
    ready: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    onControl: (MediaControlRequest) -> Unit,
) {
    val nothing = "Nothing playing"
    val playReason = mediaUnavailableReason(
        ready,
        card.canPlayPause,
        if (card.hasTrack) UNSUPPORTED_CONTROLS else nothing,
    )
    val previousReason = mediaUnavailableReason(
        ready,
        card.canPrevious,
        if (card.hasTrack) NO_PREVIOUS else nothing,
    )
    val nextReason = mediaUnavailableReason(
        ready,
        card.canNext,
        if (card.hasTrack) NO_NEXT else nothing,
    )
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm, Alignment.CenterHorizontally),
    ) {
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_previous),
            contentDescription = "Previous",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onControl(mediaActionRequest(MediaAction.MEDIA_ACTION_PREVIOUS))
            },
            enabled = card.canPrevious,
            stateDescription = previousReason,
        )
        MediaPlayButton(
            playing = card.playing,
            enabled = card.canPlayPause,
            size = 48.dp,
            reason = playReason,
            onClick = {
                val target = !card.playing
                haptic(HapticFeedbackType.TextHandleMove)
                onControl(
                    mediaActionRequest(
                        if (target) MediaAction.MEDIA_ACTION_PLAY else MediaAction.MEDIA_ACTION_PAUSE,
                    ),
                )
            },
        )
        DeckIconButton(
            icon = painterResource(R.drawable.ic_media_next),
            contentDescription = "Next",
            onClick = {
                haptic(HapticFeedbackType.TextHandleMove)
                onControl(mediaActionRequest(MediaAction.MEDIA_ACTION_NEXT))
            },
            enabled = card.canNext,
            stateDescription = nextReason,
        )
    }
}

@Composable
private fun InputChips(
    pages: List<PageConfig>,
    onOpenSegment: (String) -> Unit,
) {
    if (pages.isEmpty()) return
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        pages.forEach { page ->
            DeckQuietButton(
                text = page.title,
                onClick = { onOpenSegment(page.id) },
                compact = true,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun HomeSettingsRow(
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    DeckCard(
        modifier = modifier,
        contentPadding = PaddingValues(0.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 48.dp)
                .clickable(
                    interactionSource = interaction,
                    indication = LocalIndication.current,
                    role = Role.Button,
                    onClick = onOpenSettings,
                )
                .semantics(mergeDescendants = true) {}
                .padding(horizontal = DeckSpacing.lg, vertical = DeckSpacing.md),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
            ) {
                Text(
                    text = "Settings",
                    style = MaterialTheme.typography.titleMedium,
                    color = DeckText,
                    maxLines = 1,
                )
                Text(
                    text = "theme, haptics, updates",
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            ChevronRight()
        }
    }
}
