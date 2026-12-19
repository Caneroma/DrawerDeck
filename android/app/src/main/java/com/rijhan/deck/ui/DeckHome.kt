package com.rijhan.deck.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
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
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.components.EmptyState
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.pages.input.KeyboardPage
import com.rijhan.deck.ui.pages.input.TouchpadPage
import com.rijhan.deck.ui.pages.macros.MacrosPage
import com.rijhan.deck.ui.pages.system.SystemPage
import com.rijhan.deck.ui.pages.usage.UsagePage
import com.rijhan.deck.ui.settings.PagesSheet
import com.rijhan.deck.ui.theme.DeckBackground
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckHairlineStrong
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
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
                                .padding(DeckSpacing.xxl),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            EmptyState(
                                title = "No pages visible",
                                body = "Open Pages to show a command page again.",
                            )
                            DeckPrimaryButton(
                                text = "Open pages",
                                onClick = { showPagesSheet = true },
                            )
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
                .padding(DeckSpacing.md),
        ) { data ->
            Snackbar(
                snackbarData = data,
                shape = DeckShapes.inset,
                containerColor = DeckSurfaceHighest,
                contentColor = DeckText,
                actionContentColor = DeckPrimary,
                dismissActionContentColor = DeckMuted,
                modifier = Modifier.padding(horizontal = DeckSpacing.xs),
            )
        }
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
                    contentColor = DeckDanger,
                )
            },
            dismissButton = {
                DeckQuietButton(
                    text = "Cancel",
                    onClick = { showForgetDialog = false },
                    contentColor = DeckMuted,
                )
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
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val pagesBg by animateColorAsState(
        targetValue = if (pressed) DeckSurfaceHighest else DeckSurfaceRaised,
        animationSpec = tween(durationMillis = 110, easing = FastOutSlowInEasing),
        label = "pagesButtonBackground",
    )
    val pagesShape = DeckShapes.banner
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.md,
                top = DeckSpacing.md,
                bottom = DeckSpacing.xs,
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
    ) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
        ) {
            DeckMicroLabel(text = "Deck", color = DeckPrimary)
            Text(
                text = state.pairedHost?.hostName?.takeIf { it.isNotBlank() } ?: "PC",
                style = MaterialTheme.typography.titleLarge,
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ConnectionPill(
                    state = state.connection,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (ready && state.rttMs != null) {
                    Text(
                        text = "·",
                        style = MaterialTheme.typography.labelSmall,
                        color = DeckFaintMuted,
                    )
                    Text(
                        text = "${state.rttMs} ms",
                        style = DeckMonoSmall,
                        color = DeckMuted,
                        maxLines = 1,
                    )
                }
            }
        }
        Box(
            modifier = Modifier
                .defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
                .pressScale(interaction)
                .clip(pagesShape)
                .background(pagesBg)
                .border(1.dp, DeckHairlineStrong, pagesShape)
                .clickable(
                    interactionSource = interaction,
                    indication = LocalIndication.current,
                    role = Role.Button,
                    onClick = onOpenPages,
                )
                .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = "Pages",
                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
                color = DeckText,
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
            .padding(horizontal = DeckSpacing.lg, vertical = DeckSpacing.xxs),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        pages.forEach { page ->
            val isSelected = page.id == selectedId
            val interaction = remember(page.id) { MutableInteractionSource() }
            val tabBg by animateColorAsState(
                targetValue = if (isSelected) DeckSurfaceRaised else Color.Transparent,
                animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
                label = "tabBackground",
            )
            val textColor by animateColorAsState(
                targetValue = if (isSelected) DeckPrimary else DeckMuted,
                animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
                label = "tabText",
            )
            val tabShape = DeckShapes.banner
            Box(
                modifier = Modifier
                    .defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
                    .pressScale(interaction)
                    .clip(tabShape)
                    .background(tabBg)
                    .then(
                        if (isSelected) {
                            Modifier.border(1.dp, DeckHairline, tabShape)
                        } else {
                            Modifier
                        },
                    )
                    .selectable(
                        selected = isSelected,
                        interactionSource = interaction,
                        indication = LocalIndication.current,
                        role = Role.Tab,
                        onClick = { onSelect(page) },
                    )
                    .padding(horizontal = DeckSpacing.lg, vertical = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = page.title,
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.Medium),
                    color = textColor,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
