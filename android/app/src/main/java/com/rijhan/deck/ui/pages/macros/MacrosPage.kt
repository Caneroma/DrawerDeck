package com.rijhan.deck.ui.pages.macros

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.control.NoticeClock
import com.rijhan.deck.core.control.RunNotice
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.StateCopy
import com.rijhan.deck.ui.components.StateText
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import kotlinx.coroutines.delay

private const val DUPLICATE_TAP_WINDOW_MS = 600L

@Composable
fun MacrosPage(
    macros: MacroList?,
    connection: ConnectionState,
    onRun: (Macro, Boolean) -> Unit,
    noticeClock: NoticeClock,
    groupFilter: String? = null,
    loadIcon: suspend (String) -> ByteArray? = { null },
    modifier: Modifier = Modifier,
    haptics: Boolean = true,
) {
    val ready = connection is ConnectionState.Ready
    val haptic = rememberHaptic(haptics)
    val runs = macros?.runsList.orEmpty()
    val catalog = macros?.macrosList.orEmpty()
    val visibleMacros = if (groupFilter == null) {
        catalog
    } else {
        catalog.filter { macro -> macro.group == groupFilter }
    }
    var pendingConfirm by remember { mutableStateOf<Macro?>(null) }
    var showRunDetails by remember { mutableStateOf(false) }
    val lastTapAt = remember { mutableMapOf<String, Long>() }

    LaunchedEffect(macros) {
        val pending = pendingConfirm ?: return@LaunchedEffect
        if (macros == null || macros.macrosList.none { it.id == pending.id }) {
            pendingConfirm = null
        }
    }

    val latest = MacrosFormat.latestRun(runs)
    LaunchedEffect(latest == null) {
        if (latest == null) showRunDetails = false
    }
    LaunchedEffect(runs) {
        noticeClock.keepOnly(runs.map(RunNotice::key).toSet())
    }

    // The run notice leaves at its deadline. The deadline comes from the phone's clock, so a
    // finished run never comes back when the page is reopened.
    val nowMs = System.currentTimeMillis()
    val noticeKey = latest?.let(RunNotice::key)
    val noticeDeadline = latest?.let { RunNotice.expiresAtMs(it, noticeClock, nowMs) }
    var expiredKey by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(noticeKey, noticeDeadline) {
        val deadline = noticeDeadline ?: return@LaunchedEffect
        delay((deadline - System.currentTimeMillis()).coerceAtLeast(0L))
        expiredKey = noticeKey
    }
    val noticeRun = latest?.takeIf {
        noticeDeadline != null && noticeDeadline > nowMs && noticeKey != expiredKey
    }

    when (macrosPageState(macros, groupFilter)) {
        MacrosPageState.LOADING -> EmptyBox(StateCopy.macrosLoading, modifier)

        MacrosPageState.EMPTY -> EmptyBox(StateCopy.macrosEmpty, modifier)

        MacrosPageState.GROUP_EMPTY -> EmptyBox(StateCopy.macrosGroupEmpty, modifier)

        MacrosPageState.GRID -> MacroKeyGrid(
            macros = visibleMacros,
            runs = runs,
            ready = ready,
            latest = noticeRun,
            loadIcon = loadIcon,
            onTap = { macro ->
                if (ready && !MacrosFormat.isRunning(runs, macro.id)) {
                    haptic(HapticFeedbackType.TextHandleMove)
                    if (macro.confirm) {
                        pendingConfirm = macro
                    } else {
                        val now = System.currentTimeMillis()
                        val last = lastTapAt[macro.id]
                        val duplicateTap = last != null &&
                            now - last in 0 until DUPLICATE_TAP_WINDOW_MS
                        if (!duplicateTap) {
                            lastTapAt[macro.id] = now
                            onRun(macro, false)
                        }
                    }
                }
            },
            onOpenRun = { showRunDetails = true },
            modifier = modifier,
        )
    }

    if (showRunDetails && latest != null) {
        RunDetailSheet(
            run = latest,
            onDismiss = { showRunDetails = false },
        )
    }

    val pending = pendingConfirm
    if (pending != null) {
        ConfirmRunDialog(
            macro = pending,
            ready = ready,
            onConfirm = {
                pendingConfirm = null
                onRun(pending, true)
            },
            onDismiss = { pendingConfirm = null },
        )
    }
}

@Composable
private fun EmptyBox(
    state: StateText,
    modifier: Modifier = Modifier,
) {
    Box(modifier = modifier.fillMaxSize()) {
        EmptyState(
            state = state,
            modifier = Modifier.align(Alignment.TopCenter),
        )
    }
}

@Composable
private fun MacroKeyGrid(
    macros: List<Macro>,
    runs: List<MacroRun>,
    ready: Boolean,
    latest: MacroRun?,
    onTap: (Macro) -> Unit,
    onOpenRun: () -> Unit,
    loadIcon: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
) {
    val sections = macroSections(macros)
    val reduceMotion = rememberMacroReduceMotion()
    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val spec = macroGridSpec(
            widthDp = maxWidth.value.toInt(),
            heightDp = maxHeight.value.toInt(),
            gutterDp = DeckSpacing.screenGutter.value.toInt(),
        )
        val gridWidth = (spec.columns * spec.keySizeDp + spec.gapDp * (spec.columns - 1)).dp
        val gap = spec.gapDp.dp

        Column(
            modifier = Modifier.fillMaxSize(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            LazyVerticalGrid(
                columns = GridCells.Fixed(spec.columns),
                modifier = Modifier
                    .weight(1f)
                    .width(gridWidth),
                contentPadding = PaddingValues(top = DeckSpacing.sm, bottom = DeckSpacing.md),
                horizontalArrangement = Arrangement.spacedBy(gap),
                verticalArrangement = Arrangement.spacedBy(gap),
            ) {
                sections.forEach { section ->
                    if (section.group.isNotEmpty()) {
                        item(
                            key = "header:${section.group}",
                            span = { GridItemSpan(maxLineSpan) },
                        ) {
                            DeckMicroLabel(
                                text = section.group,
                                color = DeckMuted,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = DeckSpacing.xs),
                            )
                        }
                    }
                    keysFor(section.macros, runs, ready, spec.keySizeDp, reduceMotion, loadIcon, onTap)
                }
            }
            latest?.let { run ->
                LatestRunStrip(
                    run = run,
                    onClick = onOpenRun,
                    modifier = Modifier
                        .width(gridWidth)
                        .padding(bottom = DeckSpacing.md),
                )
            }
        }
    }
}

private fun LazyGridScope.keysFor(
    macros: List<Macro>,
    runs: List<MacroRun>,
    ready: Boolean,
    keySizeDp: Int,
    reduceMotion: Boolean,
    loadIcon: suspend (String) -> ByteArray?,
    onTap: (Macro) -> Unit,
) {
    items(
        items = macros,
        key = { macro -> macro.id },
    ) { macro ->
        MacroKey(
            macro = macro,
            ready = ready,
            running = MacrosFormat.isRunning(runs, macro.id),
            keySizeDp = keySizeDp,
            onClick = { onTap(macro) },
            loadIcon = loadIcon,
            modifier = Modifier
                .fillMaxWidth()
                .then(macroKeyMotion(reduceMotion)),
        )
    }
}

@Composable
internal fun ConfirmRunDialog(
    macro: Macro,
    ready: Boolean,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    var submitted by remember(macro) { mutableStateOf(false) }
    val body = if (macro.description.isNotBlank()) {
        "${macro.description}\n\nThis will run on your PC."
    } else {
        "This will run on your PC."
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        shape = DeckShapes.dialog,
        containerColor = DeckSurfaceRaised,
        tonalElevation = 0.dp,
        titleContentColor = DeckText,
        textContentColor = DeckMuted,
        title = {
            Text(
                text = "Run ${macro.label}?",
                style = MaterialTheme.typography.titleLarge,
                color = DeckText,
            )
        },
        text = {
            Text(
                text = body,
                style = MaterialTheme.typography.bodyMedium,
                color = DeckMuted,
            )
        },
        confirmButton = {
            DeckPrimaryButton(
                text = "Run",
                onClick = {
                    if (ready && !submitted) {
                        submitted = true
                        onConfirm()
                    }
                },
                enabled = ready && !submitted,
                minHeight = 48.dp,
            )
        },
        dismissButton = {
            DeckQuietButton(
                text = "Cancel",
                onClick = onDismiss,
                compact = true,
            )
        },
    )
}
