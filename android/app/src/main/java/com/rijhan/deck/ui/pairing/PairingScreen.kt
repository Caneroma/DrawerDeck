package com.rijhan.deck.ui.pairing

import androidx.compose.foundation.background
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.R
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.parsePairingUri
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckCard
import com.rijhan.deck.ui.components.DeckInset
import com.rijhan.deck.ui.components.DeckInfoBanner
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.DeckSpinner
import com.rijhan.deck.ui.components.deckTextFieldColors
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckPrimaryDim
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckAccentLabel

private const val INVALID_LINK_MESSAGE = "That is not a valid Open Deck pairing link."

@Composable
fun PairingScreen(
    controller: DeckController,
    state: DeckState,
    onScanQr: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var showPaste by rememberSaveable { mutableStateOf(false) }
    var linkText by rememberSaveable { mutableStateOf("") }
    var pasteError by rememberSaveable { mutableStateOf<String?>(null) }

    val busy = state.pairedHost == null && pairingStatusText(state.connection) != null
    val failure = state.pairingError ?: (state.connection as? ConnectionState.Failed)?.reason

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .safeDrawingPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = DeckSpacing.xxl, vertical = DeckSpacing.xxl),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxl),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.lg)) {
            Image(
                painter = painterResource(R.drawable.open_deck_lockup),
                contentDescription = "Open Deck",
                modifier = Modifier.width(220.dp),
            )
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                DeckMicroLabel(
                    text = "PAIR YOUR PHONE",
                    color = DeckAccentLabel,
                )
                Text(
                    text = "Your PC's usage, system, and macros, controlled from your phone.",
                    style = MaterialTheme.typography.bodyLarge,
                    color = DeckMuted,
                    modifier = Modifier.padding(top = DeckSpacing.xs),
                )
            }
        }

        if (busy) {
            val status = pairingStatusText(state.connection) ?: ""
            DeckCard(
                modifier = Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(DeckSpacing.xl),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                ) {
                    DeckSpinner(size = 20.dp)
                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
                    ) {
                        Text(
                            text = status,
                            style = MaterialTheme.typography.titleMedium.copy(
                                fontWeight = FontWeight.SemiBold,
                            ),
                            color = DeckText,
                        )
                        if (state.connection is ConnectionState.AwaitingApproval) {
                            Text(
                                text = "Approve this phone in the deck-host terminal or window on your PC.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = DeckMuted,
                            )
                        }
                    }
                }
                DeckSecondaryButton(
                    text = "Cancel",
                    onClick = { controller.cancelPairing() },
                    modifier = Modifier.fillMaxWidth(),
                    minHeight = 48.dp,
                )
            }
        }

        if (failure != null) {
            DeckInfoBanner(
                text = failure,
                color = DeckDanger,
                title = "Pairing failed",
                supporting = "Check that deck-host --dev is running on your PC, then try again.",
            )
        }

        Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
            DeckPrimaryButton(
                text = "Scan QR on PC",
                onClick = onScanQr,
                enabled = !busy,
                modifier = Modifier.fillMaxWidth(),
                minHeight = 56.dp,
            )
            DeckQuietButton(
                text = if (showPaste) "Hide pairing link" else "Paste pairing link",
                onClick = {
                    showPaste = !showPaste
                    pasteError = null
                },
                enabled = !busy,
                tone = DeckButtonTone.Accent,
                modifier = Modifier.fillMaxWidth(),
            )
        }

        if (showPaste) {
            Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
                OutlinedTextField(
                    value = linkText,
                    onValueChange = { value ->
                        linkText = value
                        if (pasteError != null) pasteError = null
                    },
                    label = { Text("Pairing link") },
                    placeholder = { Text("deck://pair?…") },
                    singleLine = true,
                    enabled = !busy,
                    isError = pasteError != null,
                    shape = DeckShapes.field,
                    colors = deckTextFieldColors(),
                    textStyle = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (pasteError != null) {
                    Text(
                        text = pasteError ?: "",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
                DeckPrimaryButton(
                    text = "Pair",
                    onClick = {
                        val payload = parsePairingUri(linkText.trim())
                        if (payload == null) {
                            pasteError = INVALID_LINK_MESSAGE
                        } else {
                            pasteError = null
                            controller.pair(payload)
                        }
                    },
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        DeckInset(
            modifier = Modifier.fillMaxWidth(),
            contentPadding = PaddingValues(DeckSpacing.lg),
        ) {
            DeckMicroLabel(text = "ON YOUR PC")
            Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
                PcStep(
                    number = "01",
                    text = "Run deck-host --dev",
                    monospaceCommand = true,
                )
                PcStep(
                    number = "02",
                    text = "Scan the QR it shows, then approve this phone on the PC.",
                    monospaceCommand = false,
                )
            }
        }

        Text(
            text = "Pairing uses a one-time link over your local network.",
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(DeckSpacing.sm))
    }
}

@Composable
private fun PcStep(
    number: String,
    text: String,
    monospaceCommand: Boolean,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = number,
            style = DeckMonoSmall,
            color = DeckPrimaryDim,
            modifier = Modifier.width(20.dp),
        )
        Text(
            text = text,
            style = if (monospaceCommand) {
                DeckMonoSmall.copy(
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    fontWeight = FontWeight.Medium,
                    color = DeckAccentLabel,
                )
            } else {
                MaterialTheme.typography.bodyMedium.copy(color = DeckMuted)
            },
            modifier = Modifier.weight(1f),
        )
    }
}

private fun pairingStatusText(connection: ConnectionState): String? = when (connection) {
    ConnectionState.Connecting -> "Connecting to host..."
    ConnectionState.Pairing -> "Securing the pairing..."
    ConnectionState.AwaitingApproval -> "Waiting for approval on your PC..."
    ConnectionState.Authenticating -> "Signing in..."
    else -> null
}
