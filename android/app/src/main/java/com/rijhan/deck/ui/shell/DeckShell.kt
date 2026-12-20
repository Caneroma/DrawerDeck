package com.rijhan.deck.ui.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.layout.rememberDeckLayout
import com.rijhan.deck.ui.pages.macros.rememberMacroReduceMotion

/**
 * Adaptive chrome for the home screen. There is no header row: the page starts under the status
 * bar inset. Portrait stacks the page content over the bottom bar (pages plus Settings). Landscape
 * puts the rail of pages and Settings beside the content. The status dot and the offline banner
 * are part of the chrome, so pages get the full height.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DeckShell(
    title: String,
    hostName: String,
    connection: ConnectionState,
    tabs: List<PageConfig>,
    selectedId: String?,
    settingsOpen: Boolean,
    updateAvailable: Boolean = false,
    onSelect: (PageConfig) -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val layout = rememberDeckLayout()
    val imeVisible = WindowInsets.isImeVisible
    val indicator = connectionIndicator(connection)
    if (layout.isLandscape) {
        Row(modifier = modifier.fillMaxSize()) {
            DeckRail(
                tabs = tabs,
                selectedId = selectedId,
                settingsOpen = settingsOpen,
                updateAvailable = updateAvailable,
                indicator = indicator,
                onSelect = onSelect,
                onOpenSettings = onOpenSettings,
                modifier = Modifier.fillMaxHeight(),
            )
            ShellContent(
                title = title,
                hostName = hostName,
                connection = connection,
                indicator = indicator,
                onOpenSettings = onOpenSettings,
                modifier = Modifier.weight(1f).fillMaxHeight(),
                content = content,
            )
        }
    } else {
        Column(modifier = modifier.fillMaxSize()) {
            ShellContent(
                title = title,
                hostName = hostName,
                connection = connection,
                indicator = indicator,
                onOpenSettings = onOpenSettings,
                modifier = Modifier.weight(1f).fillMaxWidth(),
                content = content,
            )
            if (!imeVisible) {
                DeckTabBar(
                    tabs = tabs,
                    selectedId = selectedId,
                    settingsOpen = settingsOpen,
                updateAvailable = updateAvailable,
                    indicator = indicator,
                    onSelect = onSelect,
                    onOpenSettings = onOpenSettings,
                )
            }
        }
    }
}

/**
 * The page area. The page draws first, then the offline banner overlays its top edge. A 1 dp
 * element with the page name is the page heading for TalkBack. It is not drawn.
 */
@Composable
private fun ShellContent(
    title: String,
    hostName: String,
    connection: ConnectionState,
    indicator: ConnectionIndicator,
    onOpenSettings: () -> Unit,
    modifier: Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val reduceMotion = rememberMacroReduceMotion()
    Box(modifier = modifier) {
        content()
        ConnectionBanner(
            text = connectionBannerText(connection, hostName),
            level = indicator.level,
            reduceMotion = reduceMotion,
            onOpenSettings = onOpenSettings,
        )
        Box(
            modifier = Modifier
                .size(1.dp)
                .semantics {
                    heading()
                    contentDescription = title
                },
        )
    }
}
