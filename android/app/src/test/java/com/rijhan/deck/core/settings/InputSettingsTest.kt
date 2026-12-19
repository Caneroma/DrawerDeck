package com.rijhan.deck.core.settings

import com.rijhan.deck.ui.pages.input.PointerAccumulator
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class InputSettingsTest {
    @Test
    fun defaultsAreIdentityAndKeepCurrentBehaviour() {
        val defaults = InputSettings()
        assertEquals(1.0f, defaults.pointerSpeed, 0f)
        assertTrue(defaults.naturalScroll)
        assertTrue(defaults.haptics)
        assertFalse(defaults.keepScreenOn)
        assertEquals(1.0f, DEFAULT_POINTER_SPEED, 0f)
    }

    @Test
    fun sanitizedClampsSpeedToSupportedRange() {
        assertEquals(0.5f, InputSettings(pointerSpeed = 0.1f).sanitized().pointerSpeed, 0f)
        assertEquals(0.5f, InputSettings(pointerSpeed = -4f).sanitized().pointerSpeed, 0f)
        assertEquals(2.5f, InputSettings(pointerSpeed = 9f).sanitized().pointerSpeed, 0f)
        assertEquals(0.5f, InputSettings(pointerSpeed = 0.5f).sanitized().pointerSpeed, 0f)
        assertEquals(2.5f, InputSettings(pointerSpeed = 2.5f).sanitized().pointerSpeed, 0f)
        assertEquals(1.7f, InputSettings(pointerSpeed = 1.7f).sanitized().pointerSpeed, 0f)
    }

    @Test
    fun sanitizedReplacesNonFiniteSpeedWithDefault() {
        assertEquals(1.0f, InputSettings(pointerSpeed = Float.NaN).sanitized().pointerSpeed, 0f)
        assertEquals(1.0f, InputSettings(pointerSpeed = Float.POSITIVE_INFINITY).sanitized().pointerSpeed, 0f)
        assertEquals(1.0f, InputSettings(pointerSpeed = Float.NEGATIVE_INFINITY).sanitized().pointerSpeed, 0f)
    }

    @Test
    fun sanitizedKeepsOtherFields() {
        val input = InputSettings(pointerSpeed = 3f, naturalScroll = true, haptics = false, keepScreenOn = true)
        assertEquals(
            InputSettings(pointerSpeed = 2.5f, naturalScroll = true, haptics = false, keepScreenOn = true),
            input.sanitized(),
        )
    }

    @Test
    fun snapRoundsToTenths() {
        assertEquals(1.0f, snapPointerSpeed(1.04f), 0.0001f)
        assertEquals(1.3f, snapPointerSpeed(1.26f), 0.0001f)
        assertEquals(0.5f, snapPointerSpeed(0.1f), 0.0001f)
        assertEquals(2.5f, snapPointerSpeed(3f), 0.0001f)
    }

    @Test
    fun formatShowsOneDecimalWithMultiplier() {
        assertEquals("1.0x", formatPointerSpeed(1f))
        assertEquals("0.5x", formatPointerSpeed(0.5f))
        assertEquals("2.5x", formatPointerSpeed(2.5f))
        assertEquals("1.0x", formatPointerSpeed(Float.NaN))
    }

    @Test
    fun pointerSpeedDoublesAndHalvesDeltas() {
        assertEquals(6f to -8f, applyPointerSpeed(3f, -4f, 2f))
        assertEquals(2f to -3f, applyPointerSpeed(4f, -6f, 0.5f))
    }

    @Test
    fun pointerSpeedOfOneIsIdentity() {
        assertEquals(3f to -4f, applyPointerSpeed(3f, -4f, 1f))
        assertEquals(3f to -4f, applyPointerSpeed(3f, -4f, DEFAULT_POINTER_SPEED))
    }

    @Test
    fun pointerSpeedClampsOutOfRangeAndNonFiniteValues() {
        assertEquals(5f to -5f, applyPointerSpeed(2f, -2f, 100f))
        assertEquals(1f to -1f, applyPointerSpeed(2f, -2f, 0.01f))
        assertEquals(2f to -2f, applyPointerSpeed(2f, -2f, Float.NaN))
    }

    @Test
    fun speedFeedsAccumulatorAsWholePixels() {
        val (sx, sy) = applyPointerSpeed(1.5f, -1.5f, 2f)
        assertEquals(3 to -3, PointerAccumulator().addMove(sx, sy))
    }

    @Test
    fun naturalScrollOnIsIdentity() {
        assertEquals(3f to -4f, applyScrollDirection(3f, -4f, natural = true))
    }

    @Test
    fun naturalScrollOffFlipsBothAxes() {
        assertEquals(-3f to 4f, applyScrollDirection(3f, -4f, natural = false))
    }

    @Test
    fun scrollDefaultIsIdentity() {
        assertEquals(3f to -4f, applyScrollDirection(3f, -4f, InputSettings().naturalScroll))
    }

    @Test
    fun scrollFlipIsZeroSafe() {
        assertEquals(0f to 0f, applyScrollDirection(0f, 0f, natural = false))
    }

    @Test
    fun themeDefaultsToDeck() {
        assertEquals("deck", InputSettings().themeId)
    }

    @Test
    fun sanitizedKeepsKnownThemeId() {
        assertEquals("nord", InputSettings(themeId = "nord").sanitized().themeId)
    }

    @Test
    fun sanitizedReplacesUnknownThemeIdWithDeck() {
        assertEquals("deck", InputSettings(themeId = "solarized-light").sanitized().themeId)
        assertEquals("deck", InputSettings(themeId = "").sanitized().themeId)
    }
}
