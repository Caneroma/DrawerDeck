package com.rijhan.deck.ui.shell

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.pages.macros.rememberMacroReduceMotion
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckSurfaceWell
import com.rijhan.deck.ui.theme.DeckText

/**
 * Chrome shared by the home and the opened group pages. There is no tab bar and no rail. The home
 * passes its own header (PC name and connection dot); an opened group page shows a back chevron,
 * its title and, for two-page groups, a segment switcher. The offline banner lives in the page
 * area under the header so it never covers a control.
 */
@Composable
fun DeckShell(
    title: String,
    hostName: String,
    connection: ConnectionState,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
    header: (@Composable () -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    segments: List<PageConfig> = emptyList(),
    selectedPageId: String? = null,
    onSelectSegment: (PageConfig) -> Unit = {},
    wakeVisible: Boolean = false,
    onWake: () -> Unit = {},
    content: @Composable BoxScope.() -> Unit,
) {
    val indicator = connectionIndicator(connection)
    val reduceMotion = rememberMacroReduceMotion()
    Column(modifier = modifier.fillMaxSize()) {
        if (onBack != null) {
            GroupHeader(
                title = title,
                onBack = onBack,
                segments = segments,
                selectedPageId = selectedPageId,
                onSelectSegment = onSelectSegment,
            )
        } else {
            header?.invoke()
        }
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            content()
            ConnectionBanner(
                text = connectionBannerText(connection, hostName),
                level = indicator.level,
                reduceMotion = reduceMotion,
                onOpenSettings = onOpenSettings,
                wakeVisible = wakeVisible,
                onWake = onWake,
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
}

/** Back chevron and title, with a segment switcher under it when the group has two pages. */
@Composable
private fun GroupHeader(
    title: String,
    onBack: () -> Unit,
    segments: List<PageConfig>,
    selectedPageId: String?,
    onSelectSegment: (PageConfig) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.screenGutter,
                top = DeckSpacing.xs,
                bottom = DeckSpacing.sm,
            ),
        verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
        ) {
            BackButton(onBack)
            Text(
                text = title,
                style = MaterialTheme.typography.headlineSmall,
                color = DeckText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
        }
        if (segments.size > 1) {
            SegmentSwitcher(
                segments = segments,
                selectedPageId = selectedPageId,
                onSelectSegment = onSelectSegment,
            )
        }
    }
}

@Composable
private fun BackButton(onBack: () -> Unit) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .size(48.dp)
            .pressScale(interaction)
            .semantics { contentDescription = "Back" }
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onClick = onBack,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(20.dp)) {
            val stroke = 2.dp.toPx()
            val color = DeckText
            drawLine(
                color = color,
                start = Offset(size.width * 0.65f, size.height * 0.15f),
                end = Offset(size.width * 0.3f, size.height * 0.5f),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color = color,
                start = Offset(size.width * 0.3f, size.height * 0.5f),
                end = Offset(size.width * 0.65f, size.height * 0.85f),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
        }
    }
}

@Composable
private fun SegmentSwitcher(
    segments: List<PageConfig>,
    selectedPageId: String?,
    onSelectSegment: (PageConfig) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(DeckShapes.segment)
            .background(DeckSurfaceWell)
            .border(1.dp, DeckHairline, DeckShapes.segment)
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        segments.forEach { page ->
            val selected = page.id == selectedPageId
            val interaction = remember(page.id) { MutableInteractionSource() }
            Box(
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 48.dp)
                    .clip(DeckShapes.key)
                    .background(if (selected) DeckSurfaceRaised else Color.Transparent)
                    .selectable(
                        selected = selected,
                        interactionSource = interaction,
                        indication = LocalIndication.current,
                        role = Role.Tab,
                        onClick = { onSelectSegment(page) },
                    )
                    .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = page.title,
                    style = MaterialTheme.typography.labelLarge,
                    color = if (selected) DeckText else DeckMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
