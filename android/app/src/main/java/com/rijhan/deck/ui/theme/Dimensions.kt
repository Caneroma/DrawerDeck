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
 * Consistent corner-radius family. Outer containers sit at 16dp, sheet and
 * trackpad at 20dp, nested wells/controls around 10-14dp so radii stay
 * visually related.
 */
object DeckShapes {
    val card = RoundedCornerShape(16.dp)
    val tile = RoundedCornerShape(16.dp)
    val sheet = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp)
    val trackpad = RoundedCornerShape(20.dp)
    val tray = RoundedCornerShape(14.dp)
    val dialog = RoundedCornerShape(18.dp)
    val control = RoundedCornerShape(12.dp)
    val field = RoundedCornerShape(12.dp)
    val segment = RoundedCornerShape(12.dp)
    val inset = RoundedCornerShape(12.dp)
    val banner = RoundedCornerShape(10.dp)
    val key = RoundedCornerShape(8.dp)
    val badge = RoundedCornerShape(6.dp)
}
