package com.rijhan.deck.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.ui.unit.Dp
import com.rijhan.deck.ui.layout.assignCardRows
import com.rijhan.deck.ui.layout.clampedSpan

/**
 * One card on an equal-height page. [span] is its width in columns. [content] receives the
 * modifier to apply to the card surface, which fills its cell so every card in a row is as tall
 * as the tallest one. The content inside stays top-aligned.
 */
class CardSlot(val span: Int, val content: @Composable (Modifier) -> Unit)

/**
 * A scrolling page of cards where each row is as tall as its tallest card. Rows come from
 * [assignCardRows], so a short row stretches to the full width. Cards keep their own content
 * at the top; only the surface grows. This replaces a lazy grid, which sized rows independently.
 */
@Composable
fun EqualHeightCardColumn(
    slots: List<CardSlot>,
    columns: Int,
    gap: Dp,
    contentPadding: PaddingValues,
    modifier: Modifier = Modifier,
) {
    val cols = columns.coerceAtLeast(1)
    val rows = remember(slots.map { it.span }, cols) {
        assignCardRows(slots.map { it.span }, cols)
    }
    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(contentPadding),
        verticalArrangement = Arrangement.spacedBy(gap),
    ) {
        rows.forEach { row ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(IntrinsicSize.Max),
                horizontalArrangement = Arrangement.spacedBy(gap),
            ) {
                row.forEach { index ->
                    val slot = slots[index]
                    Box(
                        modifier = Modifier
                            .weight(clampedSpan(slot.span, cols).toFloat())
                            .fillMaxHeight(),
                    ) {
                        slot.content(Modifier.fillMaxSize())
                    }
                }
            }
        }
    }
}
