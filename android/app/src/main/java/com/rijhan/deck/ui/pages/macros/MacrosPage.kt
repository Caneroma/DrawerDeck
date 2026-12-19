package com.rijhan.deck.ui.pages.macros

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MacroRunState
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.DeckInset
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.DeckSpinner
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.StatusBadge
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMicroLabel
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning
import java.util.Locale

private const val DUPLICATE_TAP_WINDOW_MS = 600L

@Composable
fun MacrosPage(
    macros: MacroList?,
    connection: ConnectionState,
    onRun: (Macro, Boolean) -> Unit,
    groupFilter: String? = null,
    modifier: Modifier = Modifier,
) {
    val ready = connection is ConnectionState.Ready
    val runs = macros?.runsList.orEmpty()
    val catalog = macros?.macrosList.orEmpty()
    val visibleMacros = if (groupFilter == null) {
        catalog
    } else {
        catalog.filter { macro -> macro.group == groupFilter }
    }
    var pendingConfirm by remember { mutableStateOf<Macro?>(null) }
    val lastTapAt = remember { mutableMapOf<String, Long>() }

    LaunchedEffect(macros) {
        val pending = pendingConfirm ?: return@LaunchedEffect
        if (macros == null || macros.macrosList.none { it.id == pending.id }) {
            pendingConfirm = null
        }
    }

    when {
        macros == null -> EmptyBox(
            title = "Loading macros",
            body = "Macro buttons appear after the host sends its catalog.",
            modifier = modifier,
        )

        catalog.isEmpty() -> EmptyBox(
            title = "No macros on this PC yet",
            body = "Add [[macros]] entries to macros.toml on the host, then reopen this page.",
            modifier = modifier,
        )

        visibleMacros.isEmpty() -> EmptyBox(
            title = "No macros in this group",
            body = "Use the Pages sheet to pick another group or edit macros.toml on the PC.",
            modifier = modifier,
        )

        else -> {
            Column(modifier = modifier.fillMaxSize()) {
                LazyVerticalGrid(
                    columns = GridCells.Adaptive(minSize = 148.dp),
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    contentPadding = PaddingValues(
                        start = DeckSpacing.screenGutter,
                        end = DeckSpacing.screenGutter,
                        top = DeckSpacing.md,
                        bottom = DeckSpacing.md,
                    ),
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                ) {
                    items(
                        items = visibleMacros,
                        key = { macro -> macro.id },
                    ) { macro ->
                        val running = MacrosFormat.isRunning(runs, macro.id)
                        MacroTile(
                            macro = macro,
                            ready = ready,
                            running = running,
                            onClick = {
                                val running = MacrosFormat.isRunning(runs, macro.id)
                                if (ready && !running) {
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
                        )
                    }
                }
                val latest = MacrosFormat.latestRun(runs)
                if (latest != null) {
                    LatestRunCard(
                        run = latest,
                        modifier = Modifier.padding(
                            start = DeckSpacing.screenGutter,
                            end = DeckSpacing.screenGutter,
                            top = DeckSpacing.xxs,
                            bottom = DeckSpacing.md,
                        ),
                    )
                }
            }
        }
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
private fun MacroTile(
    macro: Macro,
    ready: Boolean,
    running: Boolean,
    onClick: () -> Unit,
) {
    val accent = MacrosFormat.parseHexColor(macro.color) ?: DeckPrimary
    val enabled = ready && !running
    val shape = DeckShapes.tile
    val interaction = remember(macro.id) { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val baseBg = if (ready) lerp(DeckSurface, accent, 0.045f) else DeckSurface
    val pressedBg = lerp(DeckSurface, accent, 0.14f)
    val backgroundColor by animateColorAsState(
        targetValue = when {
            enabled && pressed -> pressedBg
            else -> baseBg
        },
        animationSpec = tween(durationMillis = 110, easing = FastOutSlowInEasing),
        label = "macroTileBackground",
    )
    val borderColor by animateColorAsState(
        targetValue = when {
            ready && pressed -> accent
            ready -> accent.copy(alpha = 0.32f)
            else -> DeckHairline
        },
        animationSpec = tween(durationMillis = 110, easing = FastOutSlowInEasing),
        label = "macroTileBorder",
    )
    val contentAlpha by animateFloatAsState(
        targetValue = if (ready) 1f else 0.58f,
        animationSpec = tween(durationMillis = 140, easing = FastOutSlowInEasing),
        label = "macroTileAlpha",
    )
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 118.dp)
            .pressScale(interaction, enabled)
            .clip(shape)
            .background(backgroundColor)
            .border(1.dp, borderColor, shape)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(DeckSpacing.lg)
                .alpha(contentAlpha),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
            ) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(DeckShapes.key)
                        .background(accent.copy(alpha = if (ready) 0.16f else 0.10f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = macro.icon.ifBlank { macro.label.take(1).uppercase(Locale.US) },
                        style = MaterialTheme.typography.titleMedium.copy(
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Medium,
                        ),
                        color = accent,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Text(
                    text = macro.group.ifBlank { " " }.uppercase(Locale.US),
                    style = DeckMicroLabel,
                    color = DeckMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.End,
                    modifier = Modifier.weight(1f),
                )
            }
            Text(
                text = macro.label,
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = DeckText,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (macro.description.isNotBlank()) {
                Text(
                    text = macro.description,
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (running) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    DeckSpinner(color = accent, size = 14.dp)
                    Text(
                        text = "Running...",
                        style = MaterialTheme.typography.labelSmall,
                        color = accent,
                        maxLines = 1,
                    )
                }
            } else {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Run",
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckMuted,
                        maxLines = 1,
                    )
                    if (macro.confirm) {
                        Text(
                            text = "Confirm",
                            style = MaterialTheme.typography.labelSmall,
                            color = DeckWarning,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun LatestRunCard(
    run: MacroRun,
    modifier: Modifier = Modifier,
) {
    val statusColor = when (run.state) {
        MacroRunState.MACRO_RUN_STATE_RUNNING -> DeckPrimary
        MacroRunState.MACRO_RUN_STATE_SUCCEEDED -> DeckSuccess
        MacroRunState.MACRO_RUN_STATE_FAILED,
        MacroRunState.MACRO_RUN_STATE_TIMED_OUT,
        -> DeckDanger
        MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
        MacroRunState.UNRECOGNIZED,
        -> DeckMuted
    }
    DeckCard(
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(DeckSpacing.lg),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "LATEST RUN",
                style = DeckMicroLabel,
                color = DeckMuted,
                modifier = Modifier.weight(1f),
                maxLines = 1,
            )
            StatusBadge(
                text = MacrosFormat.statusLabel(run.state),
                color = statusColor,
            )
        }
        Text(
            text = run.macroLabel.ifBlank { run.macroId },
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = MacrosFormat.runSummary(run),
            style = DeckMonoSmall,
            color = DeckMuted,
        )
        if (run.error.isNotBlank()) {
            Text(
                text = run.error,
                style = MaterialTheme.typography.bodySmall,
                color = DeckDanger,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        when {
            run.state == MacroRunState.MACRO_RUN_STATE_RUNNING -> {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    DeckSpinner(color = DeckPrimary, size = 14.dp)
                    Text(
                        text = "Running...",
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckPrimary,
                        maxLines = 1,
                    )
                }
            }

            run.outputTail.isBlank() -> {
                Text(
                    text = "No output.",
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                )
            }

            else -> {
                DeckInset(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 84.dp),
                    shape = DeckShapes.key,
                    contentPadding = PaddingValues(0.dp),
                ) {
                    Text(
                        text = run.outputTail,
                        style = DeckMonoSmall,
                        color = DeckText,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 84.dp)
                            .verticalScroll(rememberScrollState())
                            .padding(DeckSpacing.md),
                    )
                }
            }
        }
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
