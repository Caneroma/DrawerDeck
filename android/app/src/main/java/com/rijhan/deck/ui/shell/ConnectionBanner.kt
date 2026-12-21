package com.rijhan.deck.ui.shell

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.StateCopy
import com.rijhan.deck.ui.theme.DeckOutline
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.components.pressScale
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.interaction.MutableInteractionSource

private const val BANNER_MS = 180

/**
 * Slim status banner laid over the top of the page. It does not move the page content. It slides
 * in while [text] is set or the Wake this PC button is visible, and slides out after they clear,
 * which keeps the last text for the exit. Tapping the status opens Settings.
 */
@Composable
internal fun BoxScope.ConnectionBanner(
    text: String?,
    level: LinkLevel,
    reduceMotion: Boolean,
    onOpenSettings: () -> Unit,
    wakeVisible: Boolean = false,
    onWake: () -> Unit = {},
) {
    var shown by remember { mutableStateOf(text) }
    if (text != null && text != shown) shown = text
    AnimatedVisibility(
        visible = text != null || wakeVisible,
        modifier = Modifier
            .align(Alignment.TopCenter)
            .padding(horizontal = DeckSpacing.screenGutter, vertical = DeckSpacing.sm),
        enter = if (reduceMotion) {
            EnterTransition.None
        } else {
            slideInVertically(animationSpec = tween(BANNER_MS), initialOffsetY = { -it }) +
                fadeIn(tween(BANNER_MS))
        },
        exit = if (reduceMotion) {
            ExitTransition.None
        } else {
            slideOutVertically(animationSpec = tween(BANNER_MS), targetOffsetY = { -it }) +
                fadeOut(tween(BANNER_MS))
        },
        label = "connectionBanner",
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(DeckShapes.banner)
                .background(DeckSurfaceRaised.copy(alpha = 0.94f), DeckShapes.banner)
                .border(1.dp, DeckOutline, DeckShapes.banner)
                .semantics { liveRegion = LiveRegionMode.Polite }
                .padding(horizontal = DeckSpacing.md, vertical = DeckSpacing.sm),
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
        ) {
            val displayText = text ?: shown
            if (displayText != null && (text != null || !wakeVisible)) {
                val interaction = remember { MutableInteractionSource() }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .pressScale(interaction)
                        .defaultMinSize(minHeight = 48.dp)
                        .clickable(
                            interactionSource = interaction,
                            indication = LocalIndication.current,
                            role = Role.Button,
                            onClick = onOpenSettings,
                        ),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(linkLevelColor(level), CircleShape),
                    )
                    Text(
                        text = displayText,
                        style = MaterialTheme.typography.bodyMedium,
                        color = DeckText,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            if (wakeVisible) {
                DeckSecondaryButton(
                    text = StateCopy.wakeButton,
                    onClick = onWake,
                    modifier = Modifier.fillMaxWidth(),
                    minHeight = 48.dp,
                )
            }
        }
    }
}
