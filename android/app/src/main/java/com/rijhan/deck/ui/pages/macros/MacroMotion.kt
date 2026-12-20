package com.rijhan.deck.ui.pages.macros

import android.provider.Settings
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntOffset

private const val FADE_MS = 160

/**
 * True when the system has animations turned off. Keys then appear and leave
 * without a fade, and move without a spring.
 */
@Composable
fun rememberMacroReduceMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        Settings.Global.getFloat(
            context.contentResolver,
            Settings.Global.ANIMATOR_DURATION_SCALE,
            1f,
        ) == 0f
    }
}

/** Fades a key in and out when the catalog adds or removes it. */
fun LazyGridItemScope.macroKeyMotion(reduceMotion: Boolean): Modifier = Modifier.animateItem(
    fadeInSpec = if (reduceMotion) null else tween<Float>(durationMillis = FADE_MS),
    placementSpec = if (reduceMotion) null else spring<IntOffset>(),
    fadeOutSpec = if (reduceMotion) null else tween<Float>(durationMillis = FADE_MS),
)
