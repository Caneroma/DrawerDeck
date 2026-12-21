package com.rijhan.deck.ui

import androidx.activity.compose.BackHandler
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
import com.rijhan.deck.core.control.Notice
import com.rijhan.deck.core.control.NoticeClock
import com.rijhan.deck.core.control.NoticeKind
import com.rijhan.deck.core.control.NoticePolicy
import com.rijhan.deck.core.control.RefreshDecision
import com.rijhan.deck.core.control.RefreshPage
import com.rijhan.deck.core.control.RefreshPolicy
import com.rijhan.deck.core.control.RefreshSkip
import com.rijhan.deck.core.control.pullCooldownUntil
import com.rijhan.deck.core.control.rateLimitedNotice
import com.rijhan.deck.core.control.refreshUnlockedTargets
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.control.pairedFailureMessage
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.core.pages.PageLayout
import com.rijhan.deck.core.pages.PageType
import com.rijhan.deck.core.settings.InputSettings
import com.rijhan.deck.core.update.UpdateUiState
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckPullToRefresh
import com.rijhan.deck.ui.components.DeckInfoBanner
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.NoticeVisuals
import com.rijhan.deck.ui.components.StateCopy
import com.rijhan.deck.ui.pages.input.KeyboardPage
import com.rijhan.deck.ui.pages.input.TouchpadPage
import com.rijhan.deck.ui.pages.macros.MacrosPage
import com.rijhan.deck.ui.pages.media.MediaPage
import com.rijhan.deck.ui.pages.system.SystemPage
import com.rijhan.deck.ui.pages.usage.UsageFormat
import com.rijhan.deck.ui.pages.usage.UsagePage
import com.rijhan.deck.ui.settings.SettingsSheet
import com.rijhan.deck.ui.home.HomeDestination
import com.rijhan.deck.ui.home.HomeHeader
import com.rijhan.deck.ui.home.HomeScreen
import com.rijhan.deck.ui.home.back
import com.rijhan.deck.ui.home.decodeDestination
import com.rijhan.deck.ui.home.encodeDestination
import com.rijhan.deck.ui.home.groupHeaderTitle
import com.rijhan.deck.ui.home.homeGroups
import com.rijhan.deck.ui.home.homeStreams
import com.rijhan.deck.ui.home.isTwoPageGroup
import com.rijhan.deck.ui.home.openGroup
import com.rijhan.deck.ui.home.resolveDestination
import com.rijhan.deck.ui.home.switchSegment
import com.rijhan.deck.ui.settings.openReleasePage
import com.rijhan.deck.ui.shell.DeckShell
import com.rijhan.deck.ui.shell.wakeButtonVisible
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
import kotlinx.coroutines.delay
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
    // The PC decides the pages. Until a layout is known, the cached one or the defaults are shown.
    val pages = PageLayout.resolve(state.hostConfig, state.cachedHostConfig, PageConfigOps.defaults())
    val settings by app.settingsStore.settings.collectAsStateWithLifecycle(
        initialValue = InputSettings(),
    )
    val scope = rememberCoroutineScope()
    val updateState by app.updateRepository.state.collectAsStateWithLifecycle(
        initialValue = UpdateUiState(),
    )
    val context = LocalContext.current
    val saveSettings: (InputSettings) -> Unit = { updated ->
        scope.launch { app.settingsStore.save(updated) }
    }
    val view = LocalView.current
    DisposableEffect(settings.keepScreenOn) {
        view.keepScreenOn = settings.keepScreenOn
        onDispose { view.keepScreenOn = false }
    }

    val snackbarHostState = remember { SnackbarHostState() }
    // Lives with this screen, not with the Macros page, so a run notice does not restart when the page is reopened.
    val runNoticeClock = remember { NoticeClock() }
    var destinationKey by rememberSaveable { mutableStateOf(encodeDestination(HomeDestination.Home)) }
    var showSettingsSheet by rememberSaveable { mutableStateOf(false) }
    var showForgetDialog by rememberSaveable { mutableStateOf(false) }

    val groups = remember(pages) { homeGroups(pages) }
    val destination = resolveDestination(decodeDestination(destinationKey), groups)
    val groupDestination = destination as? HomeDestination.Group
    val activeGroup = groupDestination?.let { open -> groups.firstOrNull { it.id == open.groupId } }
    val activePage = groupDestination?.let { open ->
        activeGroup?.pages?.firstOrNull { it.id == open.pageId }
    }
    val onHome = groupDestination == null || activeGroup == null || activePage == null
    val ready = state.connection is ConnectionState.Ready
    val hostName = state.pairedHost?.hostName?.takeIf { it.isNotBlank() } ?: "PC"
    val wakeVisible = wakeButtonVisible(state.pairedHost, state.connection)
    val pairedFailure = pairedFailureMessage(state.connection, state.pairedHost)
    val usageTargets = UsageFormat.refreshTargets(state.usage?.providersList.orEmpty())
    val usageCooldownUntil = pullCooldownUntil(usageTargets, state.usageRefreshLocks, System.currentTimeMillis())
    val onPullSkipped: (RefreshDecision.Skip) -> Unit = { skip ->
        if (skip.reason == RefreshSkip.COOLDOWN) {
            scope.launch {
                snackbarHostState.showSnackbar(
                    NoticeVisuals(
                        Notice(rateLimitedNotice(RefreshPolicy.cooldownSeconds(skip.waitMs)), NoticeKind.INFO),
                    ),
                )
            }
        }
    }

    LaunchedEffect(controller) {
        controller.notices.collect { notice ->
            snackbarHostState.showSnackbar(NoticeVisuals(notice))
        }
    }

    LaunchedEffect(destination, activePage?.type) {
        val streams = if (onHome) {
            homeStreams()
        } else {
            activePage?.let { streamsFor(it.type) } ?: emptySet()
        }
        controller.watch(streams)
    }

    LaunchedEffect(destination, destinationKey) {
        val normalized = encodeDestination(destination)
        if (normalized != destinationKey) destinationKey = normalized
    }

    BackHandler(enabled = !onHome) {
        destinationKey = encodeDestination(back(destination))
    }

    val shellTitle = if (onHome) hostName else groupHeaderTitle(activeGroup, activePage)
    val shellSegments = if (!onHome && isTwoPageGroup(activeGroup)) activeGroup.pages else emptyList()

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(DeckBackground)
            .safeDrawingPadding(),
    ) {
        DeckShell(
            title = shellTitle,
            hostName = hostName,
            connection = state.connection,
            onOpenSettings = { showSettingsSheet = true },
            modifier = Modifier.fillMaxSize(),
            header = if (onHome) {
                {
                    HomeHeader(
                        hostName = hostName,
                        connection = state.connection,
                    )
                }
            } else {
                null
            },
            onBack = if (onHome) {
                null
            } else {
                { destinationKey = encodeDestination(back(destination)) }
            },
            segments = shellSegments,
            selectedPageId = activePage?.id,
            onSelectSegment = { page ->
                destinationKey = encodeDestination(switchSegment(destination, page.id))
            },
            wakeVisible = wakeVisible && pairedFailure == null,
            onWake = controller::wakePairedHost,
        ) {
            if (onHome) {
                HomeScreen(
                    groups = groups,
                    connection = state.connection,
                    system = state.system,
                    macros = state.macros,
                    media = state.media,
                    haptics = settings.haptics,
                    onOpenGroup = { groupId, pageId ->
                        destinationKey = encodeDestination(openGroup(groups, groupId, pageId))
                    },
                    onOpenSettings = { showSettingsSheet = true },
                    onRunMacro = { macro, confirmed -> controller.runMacro(macro.id, confirmed) },
                    onMediaControl = controller::mediaControl,
                    loadMacroIcon = { macroId -> controller.macroIcon(macroId) },
                    modifier = Modifier.fillMaxSize(),
                )
            } else activePage?.let { page ->
                when (page.type) {
                    PageType.USAGE -> DeckPullToRefresh(
                        page = RefreshPage.USAGE,
                        ready = ready,
                        hasTargets = usageTargets.isNotEmpty(),
                        cooldownUntilMs = usageCooldownUntil,
                        freshnessKey = state.usage?.fetchedAtMs,
                        haptics = settings.haptics,
                        catchDrags = false,
                        onRefresh = {
                            controller.refreshUsageProviders(
                                refreshUnlockedTargets(usageTargets, state.usageRefreshLocks, System.currentTimeMillis()),
                            )
                        },
                        onSkipped = onPullSkipped,
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        UsagePage(
                            usage = state.usage,
                            connection = state.connection,
                            refreshLocks = state.usageRefreshLocks,
                            onRefresh = { providerId -> controller.refreshUsage(providerId) },
                            modifier = Modifier.fillMaxSize(),
                        )
                    }

                    PageType.MACROS -> DeckPullToRefresh(
                        page = RefreshPage.MACROS,
                        ready = ready,
                        hasTargets = true,
                        cooldownUntilMs = 0L,
                        freshnessKey = state.macros,
                        haptics = settings.haptics,
                        catchDrags = false,
                        onRefresh = { controller.refreshStreams(streamsFor(page.type)) },
                        onSkipped = {},
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        MacrosPage(
                            macros = state.macros,
                            connection = state.connection,
                            onRun = { macro, confirmed -> controller.runMacro(macro.id, confirmed) },
                            groupFilter = null,
                            noticeClock = runNoticeClock,
                            loadIcon = { macroId -> controller.macroIcon(macroId) },
                            haptics = settings.haptics,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }

                    PageType.MEDIA -> DeckPullToRefresh(
                        page = RefreshPage.MEDIA,
                        ready = ready,
                        hasTargets = true,
                        cooldownUntilMs = 0L,
                        freshnessKey = state.mediaReceivedAtMs,
                        haptics = settings.haptics,
                        catchDrags = true,
                        onRefresh = { controller.refreshStreams(streamsFor(page.type)) },
                        onSkipped = {},
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        MediaPage(
                            media = state.media,
                            receivedAtMs = state.mediaReceivedAtMs,
                            connection = state.connection,
                            haptics = settings.haptics,
                            onControl = controller::mediaControl,
                            onInput = controller::sendInput,
                            loadArtwork = { artworkId -> controller.mediaArtwork(artworkId) },
                            modifier = Modifier.fillMaxSize(),
                        )
                    }

                    PageType.SYSTEM -> DeckPullToRefresh(
                        page = RefreshPage.SYSTEM,
                        ready = ready,
                        hasTargets = true,
                        cooldownUntilMs = 0L,
                        freshnessKey = state.system?.timestampMs,
                        haptics = settings.haptics,
                        catchDrags = false,
                        onRefresh = { controller.refreshStreams(streamsFor(page.type)) },
                        onSkipped = {},
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        SystemPage(
                            system = state.system,
                            connection = state.connection,
                            pairedHost = state.pairedHost,
                            onPower = controller::sendSystemPower,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }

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
                    if (wakeVisible) {
                        DeckSecondaryButton(
                            text = StateCopy.wakeButton,
                            onClick = controller::wakePairedHost,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
            SnackbarHost(
                hostState = snackbarHostState,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(DeckSpacing.md),
            ) { data ->
                // Every notice leaves on its own clock, even if the snackbar never reports a timeout.
                val kind = (data.visuals as? NoticeVisuals)?.notice?.kind ?: NoticeKind.INFO
                LaunchedEffect(data) {
                    delay(NoticePolicy.lifetimeMs(kind))
                    data.dismiss()
                }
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

    if (showSettingsSheet) {
        SettingsSheet(
            pages = pages,
            hostName = hostName,
            connection = state.connection,
            rttMs = state.rttMs,
            onDismiss = { showSettingsSheet = false },
            onForgetHost = {
                showSettingsSheet = false
                showForgetDialog = true
            },
            settings = settings,
            onSettingsChange = saveSettings,
            update = updateState,
            onCheckUpdates = { scope.launch { app.updateRepository.checkNow() } },
            onOpenRelease = { url -> openReleasePage(context, url) },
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
