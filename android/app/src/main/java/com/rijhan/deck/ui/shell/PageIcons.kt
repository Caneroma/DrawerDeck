package com.rijhan.deck.ui.shell

import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import com.rijhan.deck.R
import com.rijhan.deck.core.pages.PageType

fun pageIconRes(type: PageType): Int = when (type) {
    PageType.USAGE -> R.drawable.ic_tab_usage
    PageType.MACROS -> R.drawable.ic_tab_macros
    PageType.SYSTEM -> R.drawable.ic_tab_system
    PageType.TOUCHPAD -> R.drawable.ic_tab_touchpad
    PageType.KEYBOARD -> R.drawable.ic_tab_keyboard
    PageType.MACRO_GROUP -> R.drawable.ic_tab_group
}

/** Tab icon drawn at 24 dp. The label next to it carries the meaning for assistive tech. */
@Composable
fun PageIcon(type: PageType, tint: Color, modifier: Modifier = Modifier) {
    Icon(
        painter = painterResource(pageIconRes(type)),
        contentDescription = null,
        tint = tint,
        modifier = modifier.size(24.dp),
    )
}
