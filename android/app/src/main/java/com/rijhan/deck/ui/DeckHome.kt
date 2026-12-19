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
import androidx.compose.material3.Button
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rijhan.deck.DeckApplication
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.ui.components.ConnectionPill
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.pages.input.KeyboardPage
import com.rijhan.deck.ui.pages.input.TouchpadPage
import com.rijhan.deck.ui.pages.macros.MacrosPage
import com.rijhan.deck.ui.pages.system.SystemPage
import com.rijhan.deck.ui.pages.usage.UsagePage
import com.rijhan.deck.ui.settings.PagesSheet
import com.rijhan.deck.ui.theme.DeckBackground
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import kotlinx.coroutines.launch

private fun streamsFor(type: PageType): Set<Stream> = when (type) {
    PageType.USAGE -> setOf(Stream.STREAM_USAGE)
    PageType.SYSTEM -> setOf(Stream.STREAM_SYSTEM)
    PageType.MACROS, PageType.MACRO_GROUP -> setOf(Stream.STREAM_MACROS)
    PageType.TOUCHPAD, PageType.KEYBOARD -> emptySet()
}

@Composable
fun DeckHomeScreen(
    controller: DeckController,
    state: DeckState,
    modifier: Modifier = Modifier,
) {
    val app = LocalContext.current.applicationContext as DeckApplication
    // Keep null until the page store emits its first real value so a restored
    // Pages sheet never initializes from default pages and overwrites a
    // persisted custom layout.
    val storedPages by app.pageStore.pages.collectAsStateWithLifecycle(
        initialValue = null,
    )
    val pages = storedPages ?: PageConfigOps.defaults()
    val scope = rememberCoroutineScope()
    val savePages: (List<PageConfig>) -> Unit = { updated ->
        scope.launch { app.pageStore.save(updated) }
    }

    val snackbarHostState = remember { SnackbarHostState() }
    var selectedPageId by rememberSaveable { mutableStateOf<String?>(null) }
    var showPagesSheet by rememberSaveable { mutableStateOf(false) }
    var showForgetDialog by rememberSaveable { mutableStateOf(false) }

    val visiblePages = PageConfigOps.visible(pages)
    val activePage = PageConfigOps.selectedOrDefault(pages, selectedPageId)
    val groups = remember(state.macros) {
        state.macros?.macrosList.orEmpty()
            .map { macro -> macro.group }
            .filter { group -> group.isNotBlank() }
            .distinct()
            .sorted()
    }

    LaunchedEffect(controller) {
        controller.notices.collect { message ->
            snackbarHostState.showSnackbar(message)
        }
    }

    LaunchedEffect(activePage?.id) {
        controller.watch(activePage?.let { streamsFor(it.type) } ?: emptySet())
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
                onOpenPages = { showPagesSheet = true },
            )
            HomeTabs(
                pages = visiblePages,
                selectedId = activePage?.id,
                onSelect = { page -> selectedPageId = page.id },
            )
            HorizontalDivider(color = DeckSurfaceRaised, thickness = 1.dp)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
            ) {
                when (val page = activePage) {
                    null -> {
                        Column(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(24.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            EmptyState(
                                title = "No pages visible",
                                body = "Open Pages to show a command page again.",
                            )
                            Button(
                                onClick = { showPagesSheet = true },
                                modifier = Modifier.heightIn(min = 48.dp),
                            ) {
                                Text("Open pages")
                            }
                        }
                    }

                    else -> when (page.type) {
                        PageType.USAGE -> UsagePage(
                            usage = state.usage,
                            connection = state.connection,
                            onRefresh = { providerId -> controller.refreshUsage(providerId) },
                            modifier = Modifier.fillMaxSize(),
                        )

                        PageType.MACROS -> MacrosPage(
                            macros = state.macros,
                            connection = state.connection,
                            onRun = { macro, confirmed -> controller.runMacro(macro.id, confirmed) },
                            groupFilter = null,
                            modifier = Modifier.fillMaxSize(),
                        )

                        PageType.MACRO_GROUP -> MacrosPage(
                            macros = state.macros,
                            connection = state.connection,
                            onRun = { macro, confirmed -> controller.runMacro(macro.id, confirmed) },
                            groupFilter = page.group,
                            modifier = Modifier.fillMaxSize(),
                        )

                        PageType.SYSTEM -> SystemPage(
                            system = state.system,
                            connection = state.connection,
                            modifier = Modifier.fillMaxSize(),
                        )

                        PageType.TOUCHPAD -> TouchpadPage(
                            connection = state.connection,
                            onInput = controller::sendInput,
                            modifier = Modifier.fillMaxSize(),
                        )

                        PageType.KEYBOARD -> KeyboardPage(
                            connection = state.connection,
                            onInput = controller::sendInput,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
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

    val persistedPages = storedPages
    if (showPagesSheet && persistedPages != null) {
        PagesSheet(
            pages = persistedPages,
            groups = groups,
            onPagesChange = savePages,
            onDismiss = { showPagesSheet = false },
            onForgetHost = {
                showPagesSheet = false
                showForgetDialog = true
            },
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
    onOpenPages: () -> Unit,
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
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "Deck",
                    style = MaterialTheme.typography.labelSmall,
                    color = DeckMuted,
                    maxLines = 1,
                )
                if (ready && state.rttMs != null) {
                    Text(
                        text = "${state.rttMs} ms",
                        style = DeckMonoSmall,
                        color = DeckMuted,
                        maxLines = 1,
                    )
                }
            }
            Text(
                text = state.pairedHost?.hostName?.takeIf { it.isNotBlank() } ?: "PC",
                style = MaterialTheme.typography.titleMedium,
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        ConnectionPill(state = state.connection)
        TextButton(
            onClick = onOpenPages,
            modifier = Modifier.heightIn(min = 48.dp),
            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
        ) {
            Text(
                text = "Pages",
                style = MaterialTheme.typography.labelLarge,
                color = DeckPrimary,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun HomeTabs(
    pages: List<PageConfig>,
    selectedId: String?,
    onSelect: (PageConfig) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        pages.forEach { page ->
            val isSelected = page.id == selectedId
            Column(
                modifier = Modifier
                    .selectable(
                        selected = isSelected,
                        onClick = { onSelect(page) },
                        role = Role.Tab,
                    )
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = page.title,
                    style = MaterialTheme.typography.titleMedium,
                    color = if (isSelected) DeckPrimary else DeckMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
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
