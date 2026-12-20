package com.rijhan.deck.ui.pages.macros

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MacroRunState
import com.rijhan.deck.ui.components.DeckActionPill
import com.rijhan.deck.ui.components.DeckInset
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckSpinner
import com.rijhan.deck.ui.components.StatusBadge
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSheetScrim
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceWell
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckAccentLabel
import com.rijhan.deck.ui.components.pressScale

/** Pinned 56dp strip showing the most recent run. Tapping it opens [RunDetailSheet]. */
@Composable
fun LatestRunStrip(
    run: MacroRun,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = DeckShapes.inset
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .height(56.dp)
            .pressScale(interaction)
            .clip(shape)
            .background(DeckSurface)
            .border(1.dp, DeckHairline, shape)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onClickLabel = "Show run details",
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.lg),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = run.macroLabel.ifBlank { run.macroId },
                style = MaterialTheme.typography.titleSmall,
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            StatusBadge(
                text = MacrosFormat.runSummary(run),
                color = statusColor(run.state),
            )
        }
        DeckActionPill(text = "Details")
    }
}

/**
 * Details for a single run. It reads the run passed in on every recomposition,
 * so a run that is still going never shows output from an earlier run.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RunDetailSheet(
    run: MacroRun,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val running = run.state == MacroRunState.MACRO_RUN_STATE_RUNNING
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        shape = DeckShapes.sheet,
        containerColor = DeckSurface,
        contentColor = DeckText,
        tonalElevation = 0.dp,
        scrimColor = DeckSheetScrim,
        dragHandle = {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = DeckSpacing.md, bottom = DeckSpacing.sm),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .width(36.dp)
                        .height(4.dp)
                        .clip(CircleShape)
                        .background(DeckHairlineStrong),
                )
            }
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = DeckSpacing.screenGutter)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
        ) {
            Text(
                text = run.macroLabel.ifBlank { run.macroId },
                style = MaterialTheme.typography.headlineSmall,
                color = DeckText,
            )
            StatusBadge(
                text = MacrosFormat.statusLabel(run.state),
                color = statusColor(run.state),
            )
            if (!running) {
                DetailRow(
                    label = "Duration",
                    value = MacrosFormat.formatDuration(
                        (run.finishedAtMs - run.startedAtMs).coerceAtLeast(0L),
                    ),
                )
            }
            if (run.hasExitCode()) {
                DetailRow(label = "Exit code", value = run.exitCode.toString())
            }
            if (run.error.isNotBlank()) {
                Text(
                    text = run.error,
                    style = MaterialTheme.typography.bodyMedium,
                    color = DeckDanger,
                )
            }
            DeckMicroLabel(text = "Output")
            when {
                running -> Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    DeckSpinner(color = DeckPrimary, size = 14.dp)
                    Text(
                        text = "Running. Output appears when it finishes.",
                        style = MaterialTheme.typography.bodySmall,
                        color = DeckMuted,
                    )
                }

                run.outputTail.isBlank() -> Text(
                    text = "No output.",
                    style = MaterialTheme.typography.bodySmall,
                    color = DeckMuted,
                )

                else -> DeckInset(
                    modifier = Modifier.fillMaxWidth(),
                    color = DeckSurfaceWell,
                    shape = DeckShapes.inset,
                    contentPadding = PaddingValues(DeckSpacing.md),
                ) {
                    Text(
                        text = run.outputTail,
                        style = DeckMonoSmall,
                        color = DeckText,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 240.dp)
                            .verticalScroll(rememberScrollState()),
                    )
                }
            }
            Spacer(modifier = Modifier.height(DeckSpacing.lg))
        }
    }
}

@Composable
private fun DetailRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            color = DeckMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private fun statusColor(state: MacroRunState) = when (state) {
    MacroRunState.MACRO_RUN_STATE_RUNNING -> DeckAccentLabel
    MacroRunState.MACRO_RUN_STATE_SUCCEEDED -> DeckSuccess
    MacroRunState.MACRO_RUN_STATE_FAILED,
    MacroRunState.MACRO_RUN_STATE_TIMED_OUT,
    -> DeckDanger
    MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
    MacroRunState.UNRECOGNIZED,
    -> DeckMuted
}
