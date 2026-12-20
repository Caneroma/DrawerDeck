package com.rijhan.deck.ui.pages.media

import kotlin.math.max
import kotlin.math.min

/**
 * Sizes for the Media page in dp. The composable reads every height and width from here, so the
 * drawn page and the plan agree. Pure: no Compose types, so [MediaLayoutTest] can check that the
 * page never needs a scroll at the phone and tablet sizes the page is built for.
 */
data class MediaLayoutPlan(
    val isLandscape: Boolean,
    /** Square artwork edge. */
    val artworkDp: Float,
    /** Vertical gap between stacked rows (portrait) or the right column rows (landscape). */
    val gapDp: Float,
    /**
     * Space under the volume row before the tab bar. Portrait keeps the volume row clear of the
     * tab bar and gives any height the gaps cannot take to this margin. Landscape keeps the gutter.
     */
    val bottomPadDp: Float,
    /** Horizontal gap between the artwork column and the controls column (landscape only). */
    val columnGapDp: Float,
    /** Player pill height, or the plain player name when there is one player. */
    val playerRowDp: Float,
    val showAlbum: Boolean,
    /** Title, artist and, when shown, album. */
    val infoDp: Float,
    /** Seek bar touch target with the elapsed and total times under it. */
    val scrubberDp: Float,
    val playButtonDp: Float,
    /** Previous, next, back 10 s, forward 10 s, shuffle and repeat touch size. */
    val sideButtonDp: Float,
    /** Gap between the transport cluster and the shuffle and repeat edge slots. */
    val transportGapDp: Float,
    /** Back 10 s and forward 10 s are shown: the player can seek and the page has room. */
    val showSkipButtons: Boolean,
    /** Volume shares the row with the skip buttons because the column has no room for two rows. */
    val volumeInline: Boolean,
    val volumeRowDp: Float,
    /** Height the stacked content takes, including the vertical padding. */
    val usedHeightDp: Float,
    /** Height left over. Never negative when the page fits. */
    val spareHeightDp: Float,
)

object MediaLayout {
    const val GUTTER_DP = 20f
    const val VERTICAL_PAD_DP = 8f
    const val TABLET_WIDTH_DP = 600f

    const val ARTWORK_MIN_DP = 120f
    const val ARTWORK_MAX_HEIGHT_SHARE = 0.44f
    const val ARTWORK_WIDTH_RESERVE_DP = 48f
    const val LANDSCAPE_ARTWORK_SHARE = 0.42f
    const val LANDSCAPE_COLUMN_GAP_DP = 24f

    const val PLAYER_PILL_DP = 40f
    const val PLAYER_TEXT_DP = 24f
    const val TITLE_ARTIST_DP = 50f
    const val ALBUM_ROW_DP = 22f
    const val ALBUM_MIN_PORTRAIT_DP = 700f
    const val ALBUM_MIN_LANDSCAPE_DP = 400f

    const val SCRUBBER_DP = 68f
    const val TOUCH_DP = 48f
    const val PLAY_DP = 72f
    const val PLAY_TABLET_DP = 80f
    /** The volume thumbwheel is 56 dp tall, and its row is the same height. */
    const val VOLUME_ROW_DP = 56f
    /** Narrowest the volume wheel may be when it shares a row with the skip buttons. */
    const val WHEEL_MIN_DP = 120f
    /**
     * Width of an inline volume row without the wheel: the two skip buttons (48 dp each, 16 dp
     * apart), the gap to the mute button, the mute button (48 dp), two 12 dp gaps, and the 48 dp
     * percentage.
     */
    const val INLINE_VOLUME_FIXED_DP = 244f
    /** Previous, next, and the shuffle and repeat slots on each edge. Play is the extra item. */
    const val TRANSPORT_SLOTS = 4
    const val TRANSPORT_GAPS = 4
    const val TRANSPORT_GAP_MAX_DP = 16f

    const val COMPACT_HEIGHT_DP = 600f
    const val GAP_DP = 12f
    const val GAP_COMPACT_DP = 8f
    const val GAP_SPREAD_MAX_DP = 12f
    /** Air between the volume row and the bottom padding, kept before any spare height goes there. */
    const val VOLUME_AIR_DP = 16f

    fun plan(
        widthDp: Float,
        heightDp: Float,
        isLandscape: Boolean,
        hasSecondaryControls: Boolean,
        hasMultiplePlayers: Boolean,
    ): MediaLayoutPlan {
        val width = max(widthDp, 0f)
        val height = max(heightDp, 0f)
        val contentWidth = width - 2f * GUTTER_DP
        val contentHeight = height - 2f * VERTICAL_PAD_DP
        val tablet = min(width, height) >= TABLET_WIDTH_DP
        val play = if (tablet) PLAY_TABLET_DP else PLAY_DP
        val playerRow = if (hasMultiplePlayers) PLAYER_PILL_DP else PLAYER_TEXT_DP
        return if (isLandscape) {
            landscapePlan(height, contentWidth, contentHeight, play, playerRow, hasSecondaryControls)
        } else {
            portraitPlan(width, height, contentWidth, contentHeight, play, playerRow, hasSecondaryControls, tablet)
        }
    }

    private fun portraitPlan(
        width: Float,
        height: Float,
        contentWidth: Float,
        contentHeight: Float,
        play: Float,
        playerRow: Float,
        secondary: Boolean,
        tablet: Boolean,
    ): MediaLayoutPlan {
        val showSkip = secondary && tablet
        val showAlbum = contentHeight >= ALBUM_MIN_PORTRAIT_DP
        val info = infoHeight(showAlbum)
        val skipRow = if (showSkip) TOUCH_DP else 0f
        // Player, artwork, info, scrubber, transport, optional skip row, volume.
        val gaps = (if (showSkip) 7 else 6) - 1
        val baseGap = if (contentHeight < COMPACT_HEIGHT_DP) GAP_COMPACT_DP else GAP_DP
        val fixed = playerRow + info + SCRUBBER_DP + play + skipRow + VOLUME_ROW_DP
        // The air under the volume row is reserved first, then the artwork, then the gaps.
        val room = contentHeight - VOLUME_AIR_DP
        val remaining = room - fixed - gaps * baseGap
        val cap = min(height * ARTWORK_MAX_HEIGHT_SHARE, width - ARTWORK_WIDTH_RESERVE_DP)
        val artwork = min(remaining, cap).coerceAtLeast(ARTWORK_MIN_DP)
        val spare = room - fixed - artwork - gaps * baseGap
        val spread = (spare / gaps).coerceIn(0f, GAP_SPREAD_MAX_DP)
        val gap = baseGap + spread
        // Whatever the gaps cannot take stays under the volume row, not between the rows.
        val leftover = (spare - spread * gaps).coerceAtLeast(0f)
        val bottomPad = VERTICAL_PAD_DP + VOLUME_AIR_DP + leftover
        val used = 2f * VERTICAL_PAD_DP + VOLUME_AIR_DP + fixed + artwork + gaps * gap
        return MediaLayoutPlan(
            isLandscape = false,
            artworkDp = artwork,
            gapDp = gap,
            bottomPadDp = bottomPad,
            columnGapDp = 0f,
            playerRowDp = playerRow,
            showAlbum = showAlbum,
            infoDp = info,
            scrubberDp = SCRUBBER_DP,
            playButtonDp = play,
            sideButtonDp = TOUCH_DP,
            transportGapDp = transportGap(contentWidth, play),
            showSkipButtons = showSkip,
            volumeInline = false,
            volumeRowDp = VOLUME_ROW_DP,
            usedHeightDp = used,
            spareHeightDp = height - used,
        )
    }

    private fun landscapePlan(
        height: Float,
        contentWidth: Float,
        contentHeight: Float,
        play: Float,
        playerRow: Float,
        secondary: Boolean,
    ): MediaLayoutPlan {
        val gap = if (contentHeight < COMPACT_HEIGHT_DP) GAP_COMPACT_DP else GAP_DP
        val showAlbum = contentHeight >= ALBUM_MIN_LANDSCAPE_DP
        val info = infoHeight(showAlbum)
        // Info, scrubber, transport, skip row, volume: all in separate rows.
        val fullStack = info + SCRUBBER_DP + play + TOUCH_DP + VOLUME_ROW_DP + 4f * gap
        val fullStackFits = fullStack <= contentHeight
        // Skip buttons and the volume share one row only when the wheel keeps its minimum width.
        // The artwork gives up width to make room for that, so the wheel never shrinks below it.
        val wheelRoom = contentWidth - LANDSCAPE_COLUMN_GAP_DP - INLINE_VOLUME_FIXED_DP - WHEEL_MIN_DP
        val inline = secondary && !fullStackFits && wheelRoom >= ARTWORK_MIN_DP
        val artworkCap = if (inline) min(contentWidth * LANDSCAPE_ARTWORK_SHARE, wheelRoom) else contentWidth * LANDSCAPE_ARTWORK_SHARE
        // The player row sits above the artwork in the left column.
        val artwork = min(contentHeight - playerRow - gap, artworkCap).coerceAtLeast(ARTWORK_MIN_DP)
        val leftStack = playerRow + gap + artwork
        val columnWidth = contentWidth - artwork - LANDSCAPE_COLUMN_GAP_DP
        // Without room for the skip row, the skip buttons go before the volume row is squeezed.
        val showSkip = secondary && (inline || fullStackFits)
        val stack = when {
            inline -> info + SCRUBBER_DP + play + VOLUME_ROW_DP + 3f * gap
            showSkip -> fullStack
            else -> info + SCRUBBER_DP + play + VOLUME_ROW_DP + 3f * gap
        }
        val used = max(leftStack, stack) + 2f * VERTICAL_PAD_DP
        return MediaLayoutPlan(
            isLandscape = true,
            artworkDp = artwork,
            gapDp = gap,
            bottomPadDp = VERTICAL_PAD_DP,
            columnGapDp = LANDSCAPE_COLUMN_GAP_DP,
            playerRowDp = playerRow,
            showAlbum = showAlbum,
            infoDp = info,
            scrubberDp = SCRUBBER_DP,
            playButtonDp = play,
            sideButtonDp = TOUCH_DP,
            transportGapDp = transportGap(columnWidth, play),
            showSkipButtons = showSkip,
            volumeInline = inline,
            volumeRowDp = VOLUME_ROW_DP,
            usedHeightDp = used,
            spareHeightDp = height - used,
        )
    }

    private fun infoHeight(showAlbum: Boolean): Float =
        TITLE_ARTIST_DP + if (showAlbum) ALBUM_ROW_DP else 0f

    /**
     * Gap between the five transport items (two toggle slots, previous, play, next), so the row
     * fits [rowWidth]: four gaps share the width left after the four 48 dp slots and play.
     */
    private fun transportGap(rowWidth: Float, play: Float): Float {
        val free = rowWidth - TOUCH_DP * TRANSPORT_SLOTS - play
        return (free / TRANSPORT_GAPS).coerceIn(0f, TRANSPORT_GAP_MAX_DP)
    }
}
