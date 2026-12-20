package com.rijhan.deck.ui.shell

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckSurface

private val HintHeight = 28.dp
private val ChevronSize = 10.dp

/**
 * Shows that the page list of the rail scrolls: a fade with a small chevron at the bottom while
 * more pages are below, and a fade at the top once the list has moved. It draws only; touches pass
 * through to the items underneath.
 */
@Composable
internal fun BoxScope.RailScrollHint(scrollState: ScrollState) {
    val moreBelow = scrollState.canScrollForward
    val moreAbove = scrollState.canScrollBackward
    if (moreAbove) {
        Box(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .height(HintHeight)
                .background(Brush.verticalGradient(listOf(DeckSurface, Color.Transparent))),
        )
    }
    if (moreBelow) {
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height(HintHeight)
                .background(Brush.verticalGradient(listOf(Color.Transparent, DeckSurface))),
            contentAlignment = Alignment.Center,
        ) {
            Canvas(modifier = Modifier.size(ChevronSize)) {
                val w = size.width
                val h = size.height
                val stroke = 1.6.dp.toPx()
                drawLine(
                    color = DeckMuted,
                    start = Offset(0f, h * 0.35f),
                    end = Offset(w / 2f, h * 0.8f),
                    strokeWidth = stroke,
                    cap = StrokeCap.Round,
                )
                drawLine(
                    color = DeckMuted,
                    start = Offset(w / 2f, h * 0.8f),
                    end = Offset(w, h * 0.35f),
                    strokeWidth = stroke,
                    cap = StrokeCap.Round,
                )
            }
        }
    }
}
