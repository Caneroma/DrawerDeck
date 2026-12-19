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
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText

private const val DUPLICATE_TAP_WINDOW_MS = 600L
private const val OTHER_GROUP = "Other"

@Composable
fun MacrosPage(
    macros: MacroList?,
    connection: ConnectionState,
    onRun: (Macro, Boolean) -> Unit,
    groupFilter: String? = null,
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

    when {
        macros == null -> EmptyBox(
            title = "Loading macros",
            body = "Keys appear once your PC sends its macro list.",
            modifier = modifier,
        )

        catalog.isEmpty() -> EmptyBox(
            title = "No macros on this PC yet",
            body = "Add a [[macros]] entry to macros.toml on the host, then reopen this page.",
            modifier = modifier,
        )

        visibleMacros.isEmpty() -> EmptyBox(
            title = "No macros in this group",
            body = "This page only shows macros whose group matches its name. Open Pages to pick another group, or change the group in macros.toml.",
            modifier = modifier,
        )

        else -> MacroKeyGrid(
            macros = visibleMacros,
            runs = runs,
            ready = ready,
            latest = latest,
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
    title: String,
    body: String,
    modifier: Modifier = Modifier,
) {
    Box(modifier = modifier.fillMaxSize()) {
        EmptyState(
            title = title,
            body = body,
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
    modifier: Modifier = Modifier,
) {
    val groups = macros.groupBy { macro -> macro.group.ifBlank { OTHER_GROUP } }
    val showHeaders = groups.size > 1
    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val spec = macroGridSpec(
            widthDp = maxWidth.value.toInt(),
            heightDp = maxHeight.value.toInt(),
            count = macros.size,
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
                contentPadding = PaddingValues(vertical = DeckSpacing.md),
                horizontalArrangement = Arrangement.spacedBy(gap),
                verticalArrangement = Arrangement.spacedBy(gap),
            ) {
                if (showHeaders) {
                    groups.forEach { (name, groupMacros) ->
                        item(
                            key = "header:$name",
                            span = { GridItemSpan(maxLineSpan) },
                        ) {
                            DeckMicroLabel(
                                text = name,
                                color = DeckMuted,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = DeckSpacing.xs),
                            )
                        }
                        keysFor(groupMacros, runs, ready, onTap)
                    }
                } else {
                    keysFor(macros, runs, ready, onTap)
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
            onClick = { onTap(macro) },
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun ConfirmRunDialog(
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
                contentColor = DeckMuted,
            )
        },
    )
}
