package com.rijhan.deck.ui.pages.macros

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.ui.components.DeckSpinner
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.toFiniteSpec
import com.rijhan.deck.ui.theme.DeckMono
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckAccentLabel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * One square macro key for the Stream Deck style grid. The grid gives it an
 * exact cell width; the key takes its height from that width.
 */
@Composable
fun MacroKey(
    macro: Macro,
    ready: Boolean,
    running: Boolean,
    keySizeDp: Int,
    onClick: () -> Unit,
    loadIcon: suspend (String) -> ByteArray?,
    modifier: Modifier = Modifier,
) {
    val accent = MacrosFormat.parseHexColor(macro.color) ?: DeckAccentLabel
    val enabled = ready && !running
    val shape = DeckShapes.tile
    val interaction = remember(macro.id) { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val background by animateColorAsState(
        targetValue = if (enabled && pressed) DeckSurfaceHighest else DeckSurfaceRaised,
        animationSpec = DeckMotion.press.toFiniteSpec(),
        label = "macroKeyBackground",
    )
    val keyAlpha by animateFloatAsState(
        targetValue = if (enabled) 1f else 0.5f,
        animationSpec = DeckMotion.fade.toFiniteSpec(),
        label = "macroKeyAlpha",
    )
    val iconText = macroIconText(macro.icon, macro.label, macro.id)
    val iconCache = MacroIcons.cacheFor(LocalContext.current)
    // Until the image arrives, or when there is none, the key shows its symbol.
    val iconImage by produceState<ImageBitmap?>(initialValue = null, key1 = macro.id, key2 = macro.iconHash) {
        value = null
        value = withContext(Dispatchers.IO) {
            iconCache.load(macro.iconHash) { loadIcon(macro.id) }
        }
    }
    val density = LocalDensity.current
    val iconStyle = with(density) {
        val size = macroIconSizeDp(iconText, keySizeDp).dp.toSp()
        TextStyle(
            fontFamily = DeckMono,
            fontWeight = FontWeight.Medium,
            fontSize = size,
            lineHeight = size,
        )
    }
    val label = macro.label.ifBlank { macro.id }
    val description = if (macro.confirm) "$label, asks for confirmation" else label

    Box(
        modifier = modifier
            .aspectRatio(1f)
            .pressScale(interaction, enabled)
            .alpha(keyAlpha)
            .clip(shape)
            .background(background)
            .border(1.dp, DeckHairline, shape)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(DeckSpacing.sm),
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(DeckSpacing.xxs),
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                val image = iconImage
                if (running) {
                    DeckSpinner(color = accent, size = 22.dp)
                } else if (image != null) {
                    Image(
                        bitmap = image,
                        contentDescription = null,
                        modifier = Modifier.size(macroIconImageDp(keySizeDp).dp),
                    )
                } else {
                    Text(
                        text = iconText,
                        style = iconStyle,
                        color = accent,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        textAlign = TextAlign.Center,
                    )
                }
            }
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = DeckText,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center,
            )
        }
        if (macro.confirm) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(DeckPrimary),
            )
        }
    }
}
