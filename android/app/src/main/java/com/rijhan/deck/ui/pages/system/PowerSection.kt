package com.rijhan.deck.ui.pages.system

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.hasScope
import com.rijhan.deck.proto.PowerAction
import com.rijhan.deck.proto.Scope
import com.rijhan.deck.ui.components.ConfirmCopy
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.StateCopy
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText

/**
 * What the Power group on the System page shows. Pure, so the rule has a JVM test:
 * the group only appears for a paired host, only works while the PC granted scope 6 and
 * the connection is ready, and shows the plain grant hint whenever the scope is missing.
 */
data class PowerSectionState(
    val visible: Boolean = false,
    val enabled: Boolean = false,
    val showGrantHint: Boolean = false,
)

internal fun powerSectionState(host: PairedHost?, ready: Boolean): PowerSectionState {
    val paired = host != null
    val granted = host?.hasScope(Scope.SCOPE_SYSTEM_POWER) == true
    return PowerSectionState(
        visible = paired,
        enabled = paired && granted && ready,
        showGrantHint = paired && !granted,
    )
}

/** The three power actions the phone can ask for, in display order. */
internal val powerActions: List<PowerAction> = listOf(
    PowerAction.POWER_ACTION_POWER_OFF,
    PowerAction.POWER_ACTION_SUSPEND,
    PowerAction.POWER_ACTION_RESTART,
)

internal fun powerLabel(action: PowerAction): String = when (action) {
    PowerAction.POWER_ACTION_POWER_OFF -> "Power off"
    PowerAction.POWER_ACTION_SUSPEND -> "Sleep"
    PowerAction.POWER_ACTION_RESTART -> "Restart"
    else -> ""
}

/** Confirm-sheet copy for [action], or null when no sheet may open for it. */
internal fun powerConfirmCopy(action: PowerAction): ConfirmCopy? = when (action) {
    PowerAction.POWER_ACTION_POWER_OFF -> StateCopy.powerOffConfirm
    PowerAction.POWER_ACTION_SUSPEND -> StateCopy.sleepConfirm
    PowerAction.POWER_ACTION_RESTART -> StateCopy.restartConfirm
    else -> null
}

/**
 * The confirm-sheet rule: tapping a row opens a sheet for that action and nothing is sent yet;
 * only [confirm] yields the action to send, and only while a sheet is open.
 */
internal data class PowerSheet(val pending: PowerAction? = null) {
    fun open(action: PowerAction): PowerSheet =
        if (powerConfirmCopy(action) == null) this else copy(pending = action)

    fun dismiss(): PowerSheet = copy(pending = null)

    fun confirm(): PowerAction? = pending
}

/**
 * The Power group: three rows (Power off, Sleep, Restart). Each row opens a confirm sheet, and
 * only the sheet's confirm button calls [onAction]. Disabled with the grant hint without scope 6.
 */
@Composable
internal fun PowerSection(
    state: PowerSectionState,
    onAction: (PowerAction) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!state.visible) return
    var sheet by remember { mutableStateOf(PowerSheet()) }
    LaunchedEffect(state.enabled) {
        if (!state.enabled) sheet = sheet.dismiss()
    }
    SectionCard(
        title = "Power",
        temperature = null,
        modifier = modifier,
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            powerActions.forEachIndexed { index, action ->
                if (index > 0) {
                    HorizontalDivider(color = DeckHairline, thickness = 1.dp)
                }
                PowerRow(
                    label = powerLabel(action),
                    enabled = state.enabled,
                    onClick = { sheet = sheet.open(action) },
                )
            }
        }
        if (state.showGrantHint) {
            Text(
                text = StateCopy.powerHint,
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                modifier = Modifier.padding(top = DeckSpacing.sm),
            )
        }
    }
    val pending = sheet.pending
    if (pending != null && state.enabled) {
        PowerConfirmDialog(
            action = pending,
            onConfirm = {
                sheet = sheet.dismiss()
                onAction(pending)
            },
            onDismiss = { sheet = sheet.dismiss() },
        )
    }
}

@Composable
private fun PowerRow(
    label: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .then(if (enabled) Modifier.pressScale(interaction) else Modifier)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            color = if (enabled) DeckText else DeckFaintMuted,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun PowerConfirmDialog(
    action: PowerAction,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val copy = powerConfirmCopy(action) ?: return
    var submitted by remember(action) { mutableStateOf(false) }
    AlertDialog(
        onDismissRequest = onDismiss,
        shape = DeckShapes.dialog,
        containerColor = DeckSurfaceRaised,
        tonalElevation = 0.dp,
        titleContentColor = DeckText,
        textContentColor = DeckMuted,
        title = {
            Text(
                text = copy.title,
                style = MaterialTheme.typography.titleLarge,
                color = DeckText,
            )
        },
        text = {
            Text(
                text = copy.body,
                style = MaterialTheme.typography.bodyMedium,
                color = DeckMuted,
            )
        },
        confirmButton = {
            DeckPrimaryButton(
                text = copy.confirm,
                onClick = {
                    if (!submitted) {
                        submitted = true
                        onConfirm()
                    }
                },
                enabled = !submitted,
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
