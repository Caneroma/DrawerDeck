package com.rijhan.deck.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.DropdownMenu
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckAccentLabel
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOutline
import com.rijhan.deck.ui.theme.DeckPaletteState
import com.rijhan.deck.ui.theme.DeckPalettes
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.swatchColors

private val SwatchSize = 12.dp

/**
 * APPEARANCE section of the settings sheet: one row showing the current colour theme. Tapping it
 * opens a dropdown anchored to the row that lists every theme with a four colour swatch. Picking
 * a theme applies it at once and reports the id through [onThemeSelect] to be saved.
 */
@Composable
fun AppearanceSection(
    themeId: String,
    onThemeSelect: (String) -> Unit,
) {
    val palettes = DeckPalettes.all
    val current = DeckPalettes.byId(themeId)
    var menuOpen by remember { mutableStateOf(false) }
    val options = themeOptions(palettes, selectedId = current.id)

    SettingsGroup(title = "APPEARANCE") {
        Box(modifier = Modifier.fillMaxWidth()) {
            ThemeRow(
                currentName = current.name,
                swatches = current.swatchColors(),
                onClick = { menuOpen = true },
            )
            DropdownMenu(
                expanded = menuOpen,
                onDismissRequest = { menuOpen = false },
                shape = DeckShapes.inset,
                containerColor = DeckSurfaceRaised,
                tonalElevation = 0.dp,
                shadowElevation = 0.dp,
            ) {
                options.forEach { option ->
                    ThemeMenuEntry(
                        option = option,
                        onSelect = {
                            menuOpen = false
                            themeToApply(themeId, option.id, palettes)?.let { id ->
                                DeckPaletteState.current = DeckPalettes.byId(id)
                                onThemeSelect(id)
                            }
                        },
                    )
                }
            }
        }
    }
}

/** The closed row: label, current theme name, swatch strip and a chevron. */
@Composable
private fun ThemeRow(
    currentName: String,
    swatches: List<Color>,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = SettingsRowMinHeight)
            .pressScale(interaction)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onClick = onClick,
            )
            .semantics { contentDescription = themeRowAccessibleName(currentName) }
            .padding(horizontal = DeckSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "Colour theme",
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = DeckText,
            )
            Text(
                text = currentName,
                style = MaterialTheme.typography.bodySmall,
                color = DeckMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        SwatchStrip(swatches = swatches)
        Box(modifier = Modifier.size(16.dp), contentAlignment = Alignment.Center) {
            Chevron(color = DeckMuted)
        }
    }
}

/** One dropdown entry: name, swatch strip and a check on the selected theme. */
@Composable
private fun ThemeMenuEntry(
    option: ThemeOption,
    onSelect: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = SettingsRowMinHeight)
            .pressScale(interaction)
            .selectable(
                selected = option.selected,
                onClick = onSelect,
                role = Role.RadioButton,
                interactionSource = interaction,
                indication = LocalIndication.current,
            )
            .padding(horizontal = DeckSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
    ) {
        Text(
            text = option.name,
            style = MaterialTheme.typography.bodyLarge,
            color = DeckText,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        SwatchStrip(swatches = option.swatches)
        Box(modifier = Modifier.size(16.dp), contentAlignment = Alignment.Center) {
            if (option.selected) {
                CheckMark(color = DeckAccentLabel)
            }
        }
    }
}

@Composable
private fun SwatchStrip(swatches: List<Color>) {
    Row(horizontalArrangement = Arrangement.spacedBy(DeckSpacing.xs)) {
        swatches.forEach { color ->
            Box(
                modifier = Modifier
                    .size(SwatchSize)
                    .clip(CircleShape)
                    .background(color, CircleShape)
                    .border(1.dp, DeckOutline, CircleShape),
            )
        }
    }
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

/** Down chevron for the closed dropdown row. */
@Composable
private fun Chevron(color: Color) {
    val density = LocalDensity.current
    Canvas(modifier = Modifier.size(12.dp)) {
        val stroke = with(density) { 2.dp.toPx() }
        val w = size.width
        val h = size.height
        drawLine(
            color = color,
            start = Offset(w * 0.15f, h * 0.35f),
            end = Offset(w * 0.50f, h * 0.70f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
        drawLine(
            color = color,
            start = Offset(w * 0.50f, h * 0.70f),
            end = Offset(w * 0.85f, h * 0.35f),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
    }
}
