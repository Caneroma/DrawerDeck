package com.rijhan.deck.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.ui.components.ConnectionPill
import com.rijhan.deck.ui.pages.input.KeyboardPage
import com.rijhan.deck.ui.pages.input.TouchpadPage
import com.rijhan.deck.ui.pages.macros.MacrosPage
import com.rijhan.deck.ui.pages.system.SystemPage
import com.rijhan.deck.ui.pages.usage.UsagePage
import com.rijhan.deck.ui.theme.DeckBackground
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText

private enum class HomeTab(val label: String) {
    USAGE("Usage"),
    MACROS("Macros"),
    SYSTEM("System"),
    TOUCHPAD("Touchpad"),
    KEYBOARD("Keyboard"),
}

@Composable
fun DeckHomeScreen(
    controller: DeckController,
    state: DeckState,
    modifier: Modifier = Modifier,
) {
    val snackbarHostState = remember { SnackbarHostState() }
    var selectedTab by rememberSaveable { mutableStateOf(HomeTab.USAGE) }
    var showForgetDialog by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(controller) {
        controller.notices.collect { message ->
            snackbarHostState.showSnackbar(message)
        }
    }

    LaunchedEffect(selectedTab) {
        val streams = when (selectedTab) {
            HomeTab.USAGE -> setOf(Stream.STREAM_USAGE)
            HomeTab.MACROS -> setOf(Stream.STREAM_MACROS)
            HomeTab.SYSTEM -> setOf(Stream.STREAM_SYSTEM)
            HomeTab.TOUCHPAD, HomeTab.KEYBOARD -> emptySet()
        }
        controller.watch(streams)
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(DeckBackground)
            .safeDrawingPadding(),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            TopBar(
                state = state,
                onForget = { showForgetDialog = true },
            )
            HomeTabs(
                selected = selectedTab,
                onSelect = { selectedTab = it },
            )
            HorizontalDivider(color = DeckSurfaceRaised, thickness = 1.dp)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
            ) {
                when (selectedTab) {
                    HomeTab.USAGE -> UsagePage(
                        usage = state.usage,
                        connection = state.connection,
                        onRefresh = { providerId -> controller.refreshUsage(providerId) },
                        modifier = Modifier.fillMaxSize(),
                    )
                    HomeTab.MACROS -> MacrosPage(
                        macros = state.macros,
                        connection = state.connection,
                        onRun = { macro, confirmed -> controller.runMacro(macro.id, confirmed) },
                        modifier = Modifier.fillMaxSize(),
                    )
                    HomeTab.SYSTEM -> SystemPage(
                        system = state.system,
                        connection = state.connection,
                        modifier = Modifier.fillMaxSize(),
                    )
                    HomeTab.TOUCHPAD -> TouchpadPage(
                        connection = state.connection,
                        onInput = controller::sendInput,
                        modifier = Modifier.fillMaxSize(),
                    )
                    HomeTab.KEYBOARD -> KeyboardPage(
                        connection = state.connection,
                        onInput = controller::sendInput,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
        }
        SnackbarHost(
            hostState = snackbarHostState,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(12.dp),
        )
    }

    if (showForgetDialog) {
        AlertDialog(
            onDismissRequest = { showForgetDialog = false },
            title = { Text("Forget this PC?") },
            text = {
                Text("You will need to scan a new QR code on the PC to pair again.")
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showForgetDialog = false
                        controller.unpair()
                    },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Forget", color = DeckDanger)
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showForgetDialog = false },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Cancel")
                }
            },
        )
    }
}

@Composable
private fun TopBar(
    state: DeckState,
    onForget: () -> Unit,
) {
    val ready = state.connection is ConnectionState.Ready
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 6.dp, top = 8.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "Deck",
                style = MaterialTheme.typography.labelSmall,
                color = DeckMuted,
            )
            Text(
                text = state.pairedHost?.hostName?.takeIf { it.isNotBlank() } ?: "PC",
                style = MaterialTheme.typography.titleMedium,
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        ConnectionPill(state = state.connection)
        if (ready && state.rttMs != null) {
            Text(
                text = "${state.rttMs} ms",
                style = DeckMonoSmall,
                color = DeckMuted,
                maxLines = 1,
            )
        }
        TextButton(
            onClick = onForget,
            modifier = Modifier.heightIn(min = 48.dp),
            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
        ) {
            Text(
                text = "Forget",
                style = MaterialTheme.typography.labelLarge,
                color = DeckMuted,
            )
        }
    }
}

@Composable
private fun HomeTabs(
    selected: HomeTab,
    onSelect: (HomeTab) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        HomeTab.entries.forEach { tab ->
            val isSelected = tab == selected
            Column(
                modifier = Modifier
                    .selectable(
                        selected = isSelected,
                        onClick = { onSelect(tab) },
                        role = Role.Tab,
                    )
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = tab.label,
                    style = MaterialTheme.typography.titleMedium,
                    color = if (isSelected) DeckPrimary else DeckMuted,
                    maxLines = 1,
                )
                Spacer(modifier = Modifier.height(6.dp))
                Box(
                    modifier = Modifier
                        .width(28.dp)
                        .height(2.dp)
                        .background(
                            color = if (isSelected) DeckPrimary else Color.Transparent,
                            shape = RoundedCornerShape(1.dp),
                        ),
                )
            }
        }
    }
}
