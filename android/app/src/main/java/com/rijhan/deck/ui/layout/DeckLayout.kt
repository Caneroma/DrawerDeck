package com.rijhan.deck.ui.layout

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration

/** Window size in dp plus the shell rules derived from it. */
data class DeckLayout(val widthDp: Int, val heightDp: Int) {
    val isLandscape: Boolean
        get() = widthDp > heightDp

    val isCompactHeight: Boolean
        get() = heightDp < COMPACT_HEIGHT_DP

    private companion object {
        const val COMPACT_HEIGHT_DP = 480
    }
}

fun deckLayoutFor(widthDp: Int, heightDp: Int): DeckLayout = DeckLayout(widthDp, heightDp)

@Composable
fun rememberDeckLayout(): DeckLayout {
    val configuration = LocalConfiguration.current
    return remember(configuration.screenWidthDp, configuration.screenHeightDp) {
        deckLayoutFor(configuration.screenWidthDp, configuration.screenHeightDp)
    }
}
