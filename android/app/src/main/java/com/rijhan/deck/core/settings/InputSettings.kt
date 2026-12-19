package com.rijhan.deck.core.settings

import com.rijhan.deck.ui.theme.DEFAULT_THEME_ID
import com.rijhan.deck.ui.theme.DeckPalettes
import java.util.Locale
import kotlin.math.roundToInt

const val MIN_POINTER_SPEED = 0.5f
const val MAX_POINTER_SPEED = 2.5f
const val DEFAULT_POINTER_SPEED = 1.0f

/** Phone-side input preferences. Pure values, free of Android imports. */
data class InputSettings(
    val pointerSpeed: Float = DEFAULT_POINTER_SPEED,
    val naturalScroll: Boolean = true,
    val haptics: Boolean = true,
    val keepScreenOn: Boolean = false,
    val themeId: String = DEFAULT_THEME_ID,
) {
    fun sanitized(): InputSettings = copy(
        pointerSpeed = clampPointerSpeed(pointerSpeed),
        themeId = sanitizeThemeId(themeId),
    )
}

/** Unknown or blank theme ids fall back to the default theme. */
fun sanitizeThemeId(id: String): String = if (DeckPalettes.isKnownId(id)) id else DEFAULT_THEME_ID

/** Clamps to the supported range. NaN and infinite values fall back to the default. */
fun clampPointerSpeed(speed: Float): Float =
    if (speed.isFinite()) speed.coerceIn(MIN_POINTER_SPEED, MAX_POINTER_SPEED) else DEFAULT_POINTER_SPEED

/** Rounds to one decimal place, the granularity the settings slider exposes. */
fun snapPointerSpeed(speed: Float): Float = clampPointerSpeed((speed * 10f).roundToInt() / 10f)

/** Formats a speed for display, for example `1.0x`. */
fun formatPointerSpeed(speed: Float): String =
    String.format(Locale.US, "%.1fx", clampPointerSpeed(speed))

/** Scales a pixel delta by the pointer speed. A speed of 1.0 returns the input unchanged. */
fun applyPointerSpeed(dx: Float, dy: Float, speed: Float): Pair<Float, Float> {
    val factor = clampPointerSpeed(speed)
    return dx * factor to dy * factor
}

/**
 * Natural scroll (on by default) keeps the existing mapping, where content
 * follows the fingers. Turning it off flips both axes.
 */
fun applyScrollDirection(dx: Float, dy: Float, natural: Boolean): Pair<Float, Float> =
    if (natural) dx to dy else 0f - dx to 0f - dy
