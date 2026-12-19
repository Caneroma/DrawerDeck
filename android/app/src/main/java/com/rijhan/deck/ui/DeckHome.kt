package com.rijhan.deck.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rijhan.deck.DeckApplication
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.core.control.pairedFailureMessage
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.core.settings.InputSettings
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckInfoBanner
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.pages.input.KeyboardPage
import com.rijhan.deck.ui.pages.input.TouchpadPage
import com.rijhan.deck.ui.pages.macros.MacrosPage
import com.rijhan.deck.ui.pages.media.MediaPage
import com.rijhan.deck.ui.pages.system.SystemPage
import com.rijhan.deck.ui.pages.usage.UsageHeaderAction
import com.rijhan.deck.ui.pages.usage.UsagePage
import com.rijhan.deck.ui.settings.SettingsSheet
import com.rijhan.deck.ui.shell.DeckShell
import com.rijhan.deck.ui.shell.headerTitle
import com.rijhan.deck.ui.theme.DeckBackground
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckAccentLabel
import kotlinx.coroutines.launch

internal fun streamsFor(type: PageType): Set<Stream> = when (type) {
    PageType.USAGE -> setOf(Stream.STREAM_USAGE)
    PageType.SYSTEM -> setOf(Stream.STREAM_SYSTEM)
    PageType.MACROS -> setOf(Stream.STREAM_MACROS)
    PageType.MEDIA -> setOf(Stream.STREAM_MEDIA)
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
    // settings sheet never initializes from default pages and overwrites the
    // persisted layout.
    val storedPages by app.pageStore.pages.collectAsStateWithLifecycle(
        initialValue = null,
    )
    val pages = storedPages ?: PageConfigOps.defaults()
    val settings by app.settingsStore.settings.collectAsStateWithLifecycle(
        initialValue = InputSettings(),
    )
    val scope = rememberCoroutineScope()
    val savePages: (List<PageConfig>) -> Unit = { updated ->
        scope.launch { app.pageStore.save(updated) }
    }
    val saveSettings: (InputSettings) -> Unit = { updated ->
        scope.launch { app.settingsStore.save(updated) }
    }
    val view = LocalView.current
    DisposableEffect(settings.keepScreenOn) {
        view.keepScreenOn = settings.keepScreenOn
        onDispose { view.keepScreenOn = false }
    }

    val snackbarHostState = remember { SnackbarHostState() }
    var selectedPageId by rememberSaveable { mutableStateOf<String?>(null) }
    var showSettingsSheet by rememberSaveable { mutableStateOf(false) }
    var showForgetDialog by rememberSaveable { mutableStateOf(false) }

    val visiblePages = PageConfigOps.visible(pages)
    val activePage = PageConfigOps.selectedOrDefault(pages, selectedPageId)
    val pageAction: (@Composable () -> Unit)? = when (activePage?.type) {
        PageType.USAGE -> {
            {
                UsageHeaderAction(
                    usage = state.usage,
                    connection = state.connection,
                    refreshLocks = state.usageRefreshLocks,
                    onRefreshAll = { providerIds -> controller.refreshUsageProviders(providerIds) },
                )
            }
        }

        else -> null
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
        DeckShell(
            title = headerTitle(activePage),
            connection = state.connection,
            rttMs = state.rttMs,
            tabs = visiblePages,
            selectedId = activePage?.id,
            onSelect = { page -> selectedPageId = page.id },
            onOpenSettings = { showSettingsSheet = true },
            pageAction = pageAction,
        ) {
            when (val page = activePage) {
                null -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(DeckSpacing.xxl),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        EmptyState(
                            title = "No pages visible",
                            body = "Open Settings to show a page again.",
                        )
                        DeckPrimaryButton(
                            text = "Open settings",
                            onClick = { showSettingsSheet = true },
                        )
                    }
                }

                else -> when (page.type) {
                    PageType.USAGE -> UsagePage(
                        usage = state.usage,
                        connection = state.connection,
                        refreshLocks = state.usageRefreshLocks,
                        onRefresh = { providerId -> controller.refreshUsage(providerId) },
                        modifier = Modifier.fillMaxSize(),
                    )

                    PageType.MACROS -> MacrosPage(
                        macros = state.macros,
                        connection = state.connection,
                        onRun = { macro, confirmed -> controller.runMacro(macro.id, confirmed) },
                        groupFilter = null,
                        haptics = settings.haptics,
                        modifier = Modifier.fillMaxSize(),
                    )

                    PageType.MEDIA -> MediaPage(
                        media = state.media,
                        receivedAtMs = state.mediaReceivedAtMs,
                        connection = state.connection,
                        haptics = settings.haptics,
                        onControl = controller::mediaControl,
                        onInput = controller::sendInput,
                        loadArtwork = { artworkId -> controller.mediaArtwork(artworkId) },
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
                        pointerSpeed = settings.pointerSpeed,
                        naturalScroll = settings.naturalScroll,
                        haptics = settings.haptics,
                        modifier = Modifier.fillMaxSize(),
                    )

                    PageType.KEYBOARD -> KeyboardPage(
                        connection = state.connection,
                        onInput = controller::sendInput,
                        haptics = settings.haptics,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
            val pairedFailure = pairedFailureMessage(state.connection, state.pairedHost)
            if (pairedFailure != null) {
                Column(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .fillMaxWidth()
                        .padding(DeckSpacing.md),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    DeckInfoBanner(
                        text = pairedFailure,
                        color = DeckDanger,
                        title = "Sign-in refused",
                    )
                    DeckSecondaryButton(
                        text = "Forget this PC",
                        onClick = { showForgetDialog = true },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            SnackbarHost(
                hostState = snackbarHostState,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(DeckSpacing.md),
            ) { data ->
                Snackbar(
                    snackbarData = data,
                    shape = DeckShapes.inset,
                    containerColor = DeckSurfaceHighest,
                    contentColor = DeckText,
                    actionContentColor = DeckAccentLabel,
                    dismissActionContentColor = DeckMuted,
                    modifier = Modifier.padding(horizontal = DeckSpacing.xs),
                )
            }
        }
    }

    val persistedPages = storedPages
    if (showSettingsSheet && persistedPages != null) {
        SettingsSheet(
            pages = persistedPages,
            hostName = state.pairedHost?.hostName?.takeIf { it.isNotBlank() } ?: "PC",
            connection = state.connection,
            onPagesChange = savePages,
            onDismiss = { showSettingsSheet = false },
            onForgetHost = {
                showSettingsSheet = false
                showForgetDialog = true
            },
            settings = settings,
            onSettingsChange = saveSettings,
        )
    }

    if (showForgetDialog) {
        AlertDialog(
            onDismissRequest = { showForgetDialog = false },
            shape = DeckShapes.dialog,
            containerColor = DeckSurfaceRaised,
            tonalElevation = 0.dp,
            titleContentColor = DeckText,
            textContentColor = DeckMuted,
            title = {
                Text(
                    text = "Forget this PC?",
                    style = MaterialTheme.typography.titleLarge,
                    color = DeckText,
                )
            },
            text = {
                Text(
                    text = "You will need to scan a new QR code on the PC to pair again.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = DeckMuted,
                )
            },
            confirmButton = {
                DeckQuietButton(
                    text = "Forget",
                    onClick = {
                        showForgetDialog = false
                        controller.unpair()
                    },
                    tone = DeckButtonTone.Danger,
                )
            },
            dismissButton = {
                DeckQuietButton(
                    text = "Cancel",
                    onClick = { showForgetDialog = false },
                    compact = true,
                )
            },
        )
    }
}
