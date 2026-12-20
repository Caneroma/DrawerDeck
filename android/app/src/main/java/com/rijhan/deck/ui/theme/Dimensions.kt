package com.rijhan.deck.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.unit.dp

/**
 * Spacing scale for Deck. Keep screen gutters at [screenGutter] (20dp) and
 * card-to-card rhythm at [cardGap] (14dp) unless a screen has a reason.
 */
object DeckSpacing {
    val xxs = 2.dp
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 20.dp
    val xxl = 24.dp

    val screenGutter = xl
    val cardGap = 12.dp
}

/**
 * Consistent corner-radius family. Outer containers sit around 22dp, nested
 * wells/controls around 14-16dp so radii stay visually related.
 */
object DeckShapes {
    val card = RoundedCornerShape(22.dp)
    val tile = RoundedCornerShape(22.dp)
    val sheet = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
    val trackpad = RoundedCornerShape(28.dp)
    val tray = RoundedCornerShape(20.dp)
    val dialog = RoundedCornerShape(24.dp)
    val control = RoundedCornerShape(16.dp)
    val field = RoundedCornerShape(16.dp)
    val segment = RoundedCornerShape(16.dp)
    val inset = RoundedCornerShape(16.dp)
    val banner = RoundedCornerShape(14.dp)
    val key = RoundedCornerShape(12.dp)
    val badge = RoundedCornerShape(8.dp)
}
