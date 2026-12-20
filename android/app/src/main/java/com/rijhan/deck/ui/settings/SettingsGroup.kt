package com.rijhan.deck.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised

/** Every settings row is at least this tall, so each one is an easy touch target. */
val SettingsRowMinHeight = 56.dp

/**
 * One settings group: a micro heading above an inset card. Every section of the sheet uses this
 * so headings, card fill and corner radius match. Rows inside the card are separated with
 * [SettingsDivider].
 */
@Composable
fun SettingsGroup(
    title: String,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        DeckMicroLabel(text = title)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(DeckShapes.inset)
                .background(DeckSurfaceRaised),
            content = content,
        )
    }
}

/** Hairline between two rows of one [SettingsGroup]. */
@Composable
fun SettingsDivider() {
    HorizontalDivider(color = DeckHairline, thickness = 1.dp)
}
