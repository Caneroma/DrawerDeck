package com.rijhan.deck.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText

/**
 * PAGES section of the settings sheet. Read only: the PC decides which pages exist and in
 * what order. [pages] are the pages the phone shows, in the PC's order.
 */
private val PageRowHeight = 56.dp

@Composable
fun PagesSection(pages: List<PageConfig>) {
    Column(verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm)) {
        DeckMicroLabel(text = "PAGES")
        Text(
            text = "Pages are set in Open Deck on your PC.",
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
        )
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(DeckShapes.inset)
                .background(DeckSurfaceRaised),
        ) {
            pages.forEachIndexed { index, page ->
                if (index > 0) HorizontalDivider(color = DeckHairline, thickness = 1.dp)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = PageRowHeight)
                        .padding(horizontal = DeckSpacing.md),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = page.title,
                        style = MaterialTheme.typography.bodyLarge,
                        color = DeckText,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
