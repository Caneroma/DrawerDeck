package com.rijhan.deck.ui.components

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StateCopyTest {
    private val blame = listOf("you did", "you forgot", "your fault", "invalid", "wrong", "please", "you must")

    @Test
    fun everyStateHasANonBlankTitleAndBody() {
        StateCopy.all.forEach { state ->
            assertTrue("blank title", state.title.isNotBlank())
            assertTrue("blank body for ${state.title}", state.body.isNotBlank())
        }
    }

    @Test
    fun noStateUsesAnExclamationMarkOrAnEmDash() {
        StateCopy.all.forEach { state ->
            for (text in listOf(state.title, state.body)) {
                assertFalse("exclamation in '$text'", text.contains('!'))
                assertFalse("em dash in '$text'", text.contains('\u2014'))
                assertFalse("en dash in '$text'", text.contains('\u2013'))
            }
        }
    }

    @Test
    fun bodiesAreOneSentenceEndingWithAPeriod() {
        StateCopy.all.forEach { state ->
            assertTrue("body must end with a period: '${state.body}'", state.body.endsWith("."))
            val inside = state.body.dropLast(1)
            assertFalse("more than one sentence: '${state.body}'", inside.contains(". "))
        }
    }

    @Test
    fun titlesAreShortAndHaveNoTrailingPunctuation() {
        StateCopy.all.forEach { state ->
            assertTrue("title too long: '${state.title}'", state.title.length <= 40)
            assertFalse("title ends with punctuation: '${state.title}'", state.title.endsWith("."))
        }
    }

    @Test
    fun inlineLinesAreNonBlankAndFreeOfExclamationMarksAndDashes() {
        StateCopy.lines.forEach { line ->
            assertTrue("blank line", line.isNotBlank())
            assertFalse("exclamation in '$line'", line.contains('!'))
            assertFalse("em dash in '$line'", line.contains('\u2014'))
            assertFalse("en dash in '$line'", line.contains('\u2013'))
        }
    }

    @Test
    fun copyNeverBlamesTheUser() {
        StateCopy.all.forEach { state ->
            val text = "${state.title} ${state.body}".lowercase()
            blame.forEach { word ->
                assertFalse("blame word '$word' in '$text'", text.contains(word))
            }
        }
        StateCopy.lines.forEach { line ->
            blame.forEach { word ->
                assertFalse("blame word '$word' in '$line'", line.lowercase().contains(word))
            }
        }
    }
}
