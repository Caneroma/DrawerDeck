package com.rijhan.deck.ui.layout

import com.rijhan.deck.ui.pages.system.HardwareSection
import com.rijhan.deck.ui.pages.system.primarySpans
import com.rijhan.deck.ui.theme.DeckSpacing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Column counts for the Usage and System grids at the phone sizes we check. Each size is tested in
 * portrait and swapped to landscape. Sizes are window dp and opened pages fill the width.
 */
class PageGridSpecTest {
    private val portrait = listOf(
        Triple(320, 568, 1),
        Triple(360, 640, 1),
        Triple(411, 891, 1),
        Triple(600, 960, 1),
        Triple(840, 1280, 2),
    )

    private val landscape = listOf(
        Triple(568, 320, 2),
        Triple(640, 360, 2),
        Triple(891, 411, 2),
        Triple(960, 600, 3),
        Triple(1280, 840, 3),
    )

    private fun usage(width: Int, height: Int) =
        cardGridColumns(DeckLayout(width, height), minCardDp = USAGE_CARD_MIN_DP)

    private fun system(width: Int, height: Int) =
        cardGridColumns(DeckLayout(width, height), minCardDp = SYSTEM_SECTION_MIN_DP)

    @Test
    fun usageColumnsAtEveryCheckedSize() {
        portrait.forEach { (w, h, columns) -> assertEquals("portrait ${w}x$h", columns, usage(w, h)) }
        landscape.forEach { (w, h, columns) -> assertEquals("landscape ${w}x$h", columns, usage(w, h)) }
    }

    @Test
    fun systemColumnsAtEveryCheckedSize() {
        portrait.forEach { (w, h, columns) -> assertEquals("portrait ${w}x$h", columns, system(w, h)) }
        landscape.forEach { (w, h, columns) -> assertEquals("landscape ${w}x$h", columns, system(w, h)) }
    }

    @Test
    fun portraitPhonesAlwaysHaveOneColumn() {
        portrait.take(4).forEach { (w, h, _) ->
            assertEquals("usage ${w}x$h", 1, usage(w, h))
            assertEquals("system ${w}x$h", 1, system(w, h))
        }
    }

    @Test
    fun everyLandscapeSizeHasAtLeastTwoColumnsSoCpuSitsBesideGpu() {
        landscape.forEach { (w, h, _) ->
            val columns = system(w, h)
            assertTrue("landscape ${w}x$h", columns >= 2)
            val spans = primarySpans(listOf(HardwareSection.CPU, HardwareSection.GPU), columns)
            assertEquals("CPU and GPU share a row at ${w}x$h", listOf(1, 1), spans)
        }
    }

    @Test
    fun aWideLandscapeWindowNeverExceedsThreeColumns() {
        for (width in 320..1600 step 8) {
            assertTrue("usage $width", usage(width, 400) in 1..3)
            assertTrue("system $width", system(width, 400) in 1..3)
        }
    }

    @Test
    fun theGridGutterMatchesTheScreenGutter() {
        assertEquals(DeckSpacing.screenGutter.value.toInt(), GRID_GUTTER_DP)
    }

    @Test
    fun aWideLandscapeWindowUsesTheFullWidthWithNoRail() {
        // 960 dp less the two gutters is 920 dp: three 300 dp cards fit without the old 88 dp rail.
        assertEquals(3, usage(960, 600))
        assertEquals(3, system(960, 600))
    }
}
