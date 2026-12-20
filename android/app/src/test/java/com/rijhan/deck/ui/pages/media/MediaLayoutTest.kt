package com.rijhan.deck.ui.pages.media

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaLayoutTest {
    private val portraitSizes = listOf(320f to 568f, 360f to 640f, 411f to 891f, 360f to 792f, 600f to 960f)
    private val landscapeSizes = listOf(568f to 320f, 640f to 360f, 891f to 411f, 792f to 360f, 960f to 600f)

    private fun allCases(): List<Pair<Pair<Float, Float>, Boolean>> =
        portraitSizes.map { it to false } + landscapeSizes.map { it to true }

    private fun plan(
        size: Pair<Float, Float>,
        landscape: Boolean,
        secondary: Boolean = false,
        multiplePlayers: Boolean = false,
    ) = MediaLayout.plan(size.first, size.second, landscape, secondary, multiplePlayers)

    // ---- Fit: the page never scrolls ----

    @Test
    fun everyListedSizeFitsWithoutScrolling() {
        for ((size, landscape) in allCases()) {
            for (secondary in listOf(false, true)) {
                for (multiple in listOf(false, true)) {
                    val p = plan(size, landscape, secondary, multiple)
                    assertTrue(
                        "${size.first}x${size.second} landscape=$landscape secondary=$secondary multiple=$multiple used=${p.usedHeightDp}",
                        p.usedHeightDp <= size.second + 0.01f,
                    )
                    assertTrue("spare must not be negative", p.spareHeightDp >= -0.01f)
                }
            }
        }
    }

    @Test
    fun portraitPlanUsesThePillAndNoLandscapeRows() {
        val p = plan(360f to 792f, landscape = false, multiplePlayers = true)
        assertFalse(p.isLandscape)
        assertEquals(40f, p.playerRowDp, 0.01f)
        assertFalse(p.showSkipButtons)
        assertFalse(p.volumeInline)
    }

    // ---- Artwork ----

    @Test
    fun portraitArtworkIsAtMost44PercentOfHeightAndWidthMinus48() {
        for (size in portraitSizes) {
            for (multiple in listOf(false, true)) {
                val p = plan(size, landscape = false, multiplePlayers = multiple)
                assertTrue("height cap at ${size.second}", p.artworkDp <= size.second * 0.44f + 0.01f)
                assertTrue("width cap at ${size.first}", p.artworkDp <= size.first - 48f + 0.01f)
                assertTrue("minimum at ${size.first}x${size.second}", p.artworkDp >= 120f - 0.01f)
            }
        }
    }

    @Test
    fun portraitArtworkFillsTheRemainingHeightWhenNoCapApplies() {
        // 320x568 has the least room: the artwork is whatever height the stack leaves.
        val p = plan(320f to 568f, landscape = false, multiplePlayers = true)
        assertEquals(210f, p.artworkDp, 0.5f)
        assertEquals(0f, p.spareHeightDp, 0.5f)
    }

    @Test
    fun landscapeArtworkFitsTheHeightAndTheLeftColumn() {
        for (size in landscapeSizes) {
            val p = plan(size, landscape = true)
            assertTrue(p.isLandscape)
            assertTrue("artwork height at ${size.first}x${size.second}", p.artworkDp <= size.second - 16f + 0.01f)
            assertTrue("artwork share at ${size.first}x${size.second}", p.artworkDp <= size.first * 0.42f + 0.01f)
        }
    }

    // ---- Transport and touch targets ----

    @Test
    fun playButtonIsAtLeast72DpAndGrowsOnTablets() {
        assertEquals(72f, plan(360f to 792f, landscape = false).playButtonDp, 0.01f)
        assertEquals(80f, plan(600f to 960f, landscape = false).playButtonDp, 0.01f)
        assertEquals(72f, plan(640f to 360f, landscape = true).playButtonDp, 0.01f)
    }

    @Test
    fun sideButtonsAreAtLeast48Dp() {
        for ((size, landscape) in allCases()) {
            assertTrue(plan(size, landscape).sideButtonDp >= 48f)
        }
    }

    @Test
    fun transportRowFitsWithToggleSlotsOnBothEdges() {
        for ((size, landscape) in allCases()) {
            val p = plan(size, landscape)
            val rowWidth = if (landscape) size.first - 40f - p.artworkDp - 24f else size.first - 40f
            // Two toggle slots, previous, next (48 each), play, and four gaps between the five items.
            val needed = 48f * 4 + p.playButtonDp + 4f * p.transportGapDp
            assertTrue("transport at ${size.first}x${size.second}", needed <= rowWidth + 0.01f)
        }
    }

    // ---- Seek skip buttons: seek support plus room (landscape or tablet) ----

    @Test
    fun skipButtonsNeedSeekSupportAndRoom() {
        assertFalse(plan(360f to 792f, landscape = false, secondary = true).showSkipButtons)
        assertTrue(plan(600f to 960f, landscape = false, secondary = true).showSkipButtons)
        assertTrue(plan(640f to 360f, landscape = true, secondary = true).showSkipButtons)
        assertFalse(plan(640f to 360f, landscape = true, secondary = false).showSkipButtons)
    }

    // ---- Volume row: inline only when the landscape column has no room ----

    @Test
    fun volumeGoesInlineOnlyWhenTheLandscapeColumnOverflows() {
        assertTrue(plan(568f to 320f, landscape = true, secondary = true).volumeInline)
        assertFalse(plan(640f to 360f, landscape = true, secondary = true).volumeInline)
        assertFalse(plan(568f to 320f, landscape = true, secondary = false).volumeInline)
        assertFalse(plan(360f to 792f, landscape = false, secondary = true).volumeInline)
    }

    // ---- Volume wheel: 56 dp row, inline only with room for a 120 dp wheel ----

    @Test
    fun volumeRowIsFiftySixDpInEveryLayout() {
        for ((size, landscape) in allCases()) {
            for (secondary in listOf(false, true)) {
                assertEquals(56f, plan(size, landscape, secondary).volumeRowDp, 0.01f)
            }
        }
    }

    @Test
    fun inlineVolumeKeepsTheWheelAtLeastOneHundredTwentyDpWide() {
        for ((size, landscape) in allCases()) {
            val p = plan(size, landscape, secondary = true)
            if (!p.volumeInline) continue
            val contentWidth = size.first - 2f * MediaLayout.GUTTER_DP
            val columnWidth = contentWidth - p.artworkDp - MediaLayout.LANDSCAPE_COLUMN_GAP_DP
            val wheel = columnWidth - MediaLayout.INLINE_VOLUME_FIXED_DP
            assertTrue("wheel $wheel at ${size.first}x${size.second}", wheel >= 120f - 0.01f)
        }
    }

    @Test
    fun smallLandscapeWithSkipButtonsStillFitsWithTheWheelInline() {
        // 568x320 has too little height for a separate skip row, so the wheel shares the row.
        val p = plan(568f to 320f, landscape = true, secondary = true)
        assertTrue(p.volumeInline)
        assertTrue(p.showSkipButtons)
        assertEquals(140f, p.artworkDp, 0.01f)
        assertTrue(p.usedHeightDp <= 320f + 0.01f)
    }

    @Test
    fun skipButtonsAreDroppedBeforeThePageWouldScroll() {
        // A landscape column too narrow for an inline wheel and too short for a skip row.
        val p = plan(500f to 300f, landscape = true, secondary = true)
        assertFalse(p.volumeInline)
        assertFalse(p.showSkipButtons)
        assertTrue(p.usedHeightDp <= 300f + 0.01f)
    }

    // ---- Player row and album ----

    @Test
    fun playerRowIsAPillOnlyWithSeveralPlayers() {
        assertEquals(40f, plan(360f to 640f, landscape = false, multiplePlayers = true).playerRowDp, 0.01f)
        assertEquals(24f, plan(360f to 640f, landscape = false, multiplePlayers = false).playerRowDp, 0.01f)
    }

    @Test
    fun albumLineOnlyWhenTheHeightHasRoom() {
        assertFalse(plan(360f to 640f, landscape = false).showAlbum)
        assertTrue(plan(360f to 792f, landscape = false).showAlbum)
        assertFalse(plan(640f to 360f, landscape = true).showAlbum)
        assertTrue(plan(960f to 600f, landscape = true).showAlbum)
    }

    // ---- Gaps ----

    @Test
    fun gapsSpreadLeftoverHeightButStayBounded() {
        val p = plan(411f to 891f, landscape = false, multiplePlayers = true)
        assertTrue(p.gapDp >= 12f)
        assertTrue(p.gapDp <= 12f + 12f + 0.01f)
    }

    @Test
    fun portraitKeepsAirUnderTheVolumeRowBeforeAnySpareGoesThere() {
        for (size in portraitSizes) {
            for (multiple in listOf(false, true)) {
                val p = plan(size, landscape = false, multiplePlayers = multiple)
                assertTrue(
                    "bottom padding at ${size.first}x${size.second}",
                    p.bottomPadDp >= 8f + 16f - 0.01f,
                )
            }
        }
    }

    @Test
    fun portraitSpareGoesToGapsBeforeTheBottomMargin() {
        // 411x891 has spare height. The gaps take their share first, so the bottom margin is only
        // the air plus what the gaps cannot take.
        val p = plan(411f to 891f, landscape = false, multiplePlayers = true)
        assertEquals(12f + 12f, p.gapDp, 0.01f)
        assertTrue(p.bottomPadDp > 8f + 16f)
        assertTrue(p.spareHeightDp >= 0f)
    }

    // ---- Top bar removed: the page gets the full height under the status bar and above the tab bar ----

    @Test
    fun phonePortraitPageFitsTheHeightLeftWithoutATopBar() {
        // 640 dp screen, 24 dp status bar, 56 dp tab bar. There is no header row any more.
        val height = 640f - 24f - 56f
        for (multiple in listOf(false, true)) {
            for (secondary in listOf(false, true)) {
                val p = plan(360f to height, landscape = false, secondary = secondary, multiplePlayers = multiple)
                assertTrue("used=${p.usedHeightDp} at $height", p.usedHeightDp <= height + 0.01f)
                assertTrue(p.artworkDp >= 120f - 0.01f)
            }
        }
    }

    @Test
    fun removingTheHeaderGivesTheArtworkMoreHeight() {
        val withHeader = plan(360f to (640f - 24f - 56f - 56f), landscape = false, multiplePlayers = true)
        val withoutHeader = plan(360f to (640f - 24f - 56f), landscape = false, multiplePlayers = true)
        assertTrue(withoutHeader.artworkDp >= withHeader.artworkDp)
    }
}
