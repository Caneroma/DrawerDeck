package com.rijhan.deck.ui.pages.media

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckText

private val SliderTouchHeight = 48.dp
private val TrackHeight = 4.dp
private val ThumbRadius = 7.dp

/** Fraction of the track at horizontal position [x] in a track [widthPx] wide, clamped to 0..1. */
fun sliderFractionAt(x: Float, widthPx: Int): Float {
    if (widthPx <= 0 || x.isNaN()) return 0f
    return (x / widthPx).coerceIn(0f, 1f)
}

/**
 * Thin custom slider for the seek bar and the volume. Stateless about the value: the caller
 * owns it and gets every move through [onChange] (live, while dragging or on a tap) and
 * [onChangeFinished] when the finger lifts. The lime fill shows the value; the cream thumb
 * shows only while dragging. The touch target is 48 dp tall.
 */
@Composable
fun MediaSlider(
    fraction: Float,
    enabled: Boolean,
    label: String,
    onChange: (Float) -> Unit,
    onChangeFinished: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var dragging by remember { mutableStateOf(false) }
    val currentOnChange by rememberUpdatedState(onChange)
    val currentOnFinished by rememberUpdatedState(onChangeFinished)
    val shown = fraction.coerceIn(0f, 1f)
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(SliderTouchHeight)
            .semantics {
                contentDescription = label
                if (!enabled) disabled()
            }
            .pointerInput(enabled) {
                if (!enabled) return@pointerInput
                detectTapGestures { offset ->
                    currentOnChange(sliderFractionAt(offset.x, size.width))
                    currentOnFinished()
                }
            }
            .pointerInput(enabled) {
                if (!enabled) return@pointerInput
                detectHorizontalDragGestures(
                    onDragStart = { offset ->
                        dragging = true
                        currentOnChange(sliderFractionAt(offset.x, size.width))
                    },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        currentOnChange(sliderFractionAt(change.position.x, size.width))
                    },
                    onDragEnd = {
                        dragging = false
                        currentOnFinished()
                    },
                    onDragCancel = {
                        dragging = false
                        currentOnFinished()
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val trackPx = TrackHeight.toPx()
            val centreY = size.height / 2f
            val corner = CornerRadius(trackPx / 2f)
            val fillWidth = size.width * shown
            drawRoundRect(
                color = DeckSurfaceHighest,
                topLeft = Offset(0f, centreY - trackPx / 2f),
                size = Size(size.width, trackPx),
                cornerRadius = corner,
            )
            if (fillWidth > 0f) {
                drawRoundRect(
                    color = if (enabled) DeckPrimary else DeckSurfaceHighest,
                    topLeft = Offset(0f, centreY - trackPx / 2f),
                    size = Size(fillWidth, trackPx),
                    cornerRadius = corner,
                )
            }
            if (dragging) {
                drawCircle(
                    color = DeckText,
                    radius = ThumbRadius.toPx(),
                    center = Offset(fillWidth, centreY),
                )
            }
        }
    }
}
