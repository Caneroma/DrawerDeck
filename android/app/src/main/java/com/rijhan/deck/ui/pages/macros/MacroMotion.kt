package com.rijhan.deck.ui.pages.macros

import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.IntOffset
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.rememberDeckReduceMotion
import com.rijhan.deck.ui.theme.toFiniteSpec

/**
 * True when the system has animations turned off. Keys then appear and leave
 * without a fade, and move without a spring.
 */
@Composable
fun rememberMacroReduceMotion(): Boolean = rememberDeckReduceMotion()

/** Fades a key in and out when the catalog adds or removes it, and settles it into place. */
fun LazyGridItemScope.macroKeyMotion(reduceMotion: Boolean): Modifier {
    val fade = DeckMotion.resolve(DeckMotion.fade, reduceMotion).toFiniteSpec<Float>()
    val place = DeckMotion.resolve(DeckMotion.settle, reduceMotion).toFiniteSpec<IntOffset>()
    return Modifier.animateItem(fadeInSpec = fade, placementSpec = place, fadeOutSpec = fade)
}
