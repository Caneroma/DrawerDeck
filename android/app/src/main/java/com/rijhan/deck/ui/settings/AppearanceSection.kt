package com.rijhan.deck.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckPalette
import com.rijhan.deck.ui.theme.DeckPaletteState
import com.rijhan.deck.ui.theme.DeckPalettes
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSpacing

private val ThemeCardHeight = 56.dp
private val ThemeCardShape = RoundedCornerShape(12.dp)
private val SwatchSize = 12.dp

/**
 * APPEARANCE section of the settings sheet: one card per colour theme, two per row.
 * Selecting a card applies the theme at once and reports the id through [onThemeSelect] to be saved.
 */
@Composable
fun AppearanceSection(
    themeId: String,
    onThemeSelect: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        DeckMicroLabel(text = "APPEARANCE")
        DeckPalettes.all.chunked(2).forEach { pair ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
            ) {
                pair.forEach { palette ->
                    ThemeCard(
                        palette = palette,
                        selected = palette.id == themeId,
                        onSelect = {
                            DeckPaletteState.current = palette
                            onThemeSelect(palette.id)
                        },
                        modifier = Modifier.weight(1f),
                    )
                }
                if (pair.size == 1) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}

/**
 * One theme card. It is painted with the theme's own colours, so each card shows
 * how its theme looks. The selected card gets a 2dp border in the current accent.
 */
@Composable
private fun ThemeCard(
    palette: DeckPalette,
    selected: Boolean,
    onSelect: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .height(ThemeCardHeight)
            .pressScale(interaction)
            .clip(ThemeCardShape)
            .background(palette.background, ThemeCardShape)
            .border(
                width = if (selected) 2.dp else 1.dp,
                color = if (selected) DeckPrimary else palette.outline,
                shape = ThemeCardShape,
            )
            .selectable(
                selected = selected,
                onClick = onSelect,
                role = Role.RadioButton,
                interactionSource = interaction,
                indication = LocalIndication.current,
            )
            .semantics { contentDescription = palette.name }
            .padding(horizontal = DeckSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Text(
            text = palette.name,
            style = MaterialTheme.typography.bodyMedium,
            color = palette.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(DeckSpacing.xs)) {
            Swatch(color = palette.primary, outline = palette.outline)
            Swatch(color = palette.surface, outline = palette.outline)
            Swatch(color = palette.text, outline = palette.outline)
        }
        Box(modifier = Modifier.size(16.dp), contentAlignment = Alignment.Center) {
            if (selected) {
                CheckMark(color = palette.primary)
            }
        }
    }
}

@Composable
private fun Swatch(color: Color, outline: Color) {
    Box(
        modifier = Modifier
            .size(SwatchSize)
            .clip(CircleShape)
            .background(color, CircleShape)
            .border(1.dp, outline, CircleShape),
    )
}

/** Check mark drawn with two stroked lines, so no icon dependency is needed. */
@Composable
private fun CheckMark(color: Color) {
    val density = LocalDensity.current
    Canvas(modifier = Modifier.size(12.dp)) {
        val stroke = with(density) { 2.dp.toPx() }
        val w = size.width
        val h = size.height
        drawLine(
            color = color,
            start = Offset(w * 0.12f, h * 0.52f),
            end = Offset(w * 0.40f, h * 0.80f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
        drawLine(
            color = color,
            start = Offset(w * 0.40f, h * 0.80f),
            end = Offset(w * 0.90f, h * 0.20f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
    }
}
