package com.rijhan.deck.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.DeckQuietButton
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSpacing

/**
 * PAGES section of the settings sheet: the reorderable page list and the reset action.
 * [pages] is the sheet's draft. Changes are reported as whole lists or visibility edits.
 */
@Composable
fun PagesSection(
    pages: List<PageConfig>,
    haptics: Boolean,
    onOrderChange: (List<PageConfig>) -> Unit,
    onVisibleChange: (id: String, visible: Boolean) -> Unit,
    onResetLayout: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        DeckMicroLabel(text = "PAGES")
        Text(
            text = "Drag the handle to reorder. Hidden pages stay in the list.",
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
        )
        PageRows(
            pages = pages,
            haptics = haptics,
            onOrderChange = onOrderChange,
            onVisibleChange = onVisibleChange,
            modifier = Modifier.fillMaxWidth(),
        )
        DeckQuietButton(
            text = "Reset layout",
            onClick = onResetLayout,
            tone = DeckButtonTone.Neutral,
            compact = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
