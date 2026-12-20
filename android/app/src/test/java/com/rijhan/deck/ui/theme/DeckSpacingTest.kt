package com.rijhan.deck.ui.theme

import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Test

class DeckSpacingTest {
    @Test
    fun everyStepIsOnThe4dpGridExceptTheHairlineStep() {
        val steps = listOf(
            "xs" to DeckSpacing.xs,
            "sm" to DeckSpacing.sm,
            "md" to DeckSpacing.md,
            "lg" to DeckSpacing.lg,
            "xl" to DeckSpacing.xl,
            "xxl" to DeckSpacing.xxl,
            "cardGap" to DeckSpacing.cardGap,
            "screenGutter" to DeckSpacing.screenGutter,
        )
        steps.forEach { (name, value) ->
            assertEquals("$name is off the 4 dp grid", 0, value.value.toInt() % 4)
        }
    }

    @Test
    fun cardGapIsTheMediumStep() {
        assertEquals(DeckSpacing.md, DeckSpacing.cardGap)
    }

    @Test
    fun theTwoHairlineStepIsTheOnlyHalfStep() {
        assertEquals(2.dp, DeckSpacing.xxs)
    }
}
