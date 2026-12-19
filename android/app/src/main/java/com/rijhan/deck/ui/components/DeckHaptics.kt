package com.rijhan.deck.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback

/**
 * Returns a haptic emitter that does nothing when [enabled] is false, so call
 * sites can fire unconditionally and respect the haptics setting.
 */
@Composable
fun rememberHaptic(enabled: Boolean): (HapticFeedbackType) -> Unit {
    val haptic = LocalHapticFeedback.current
    return remember(haptic, enabled) {
        val perform: (HapticFeedbackType) -> Unit = { type ->
            if (enabled) haptic.performHapticFeedback(type)
        }
        perform
    }
}
