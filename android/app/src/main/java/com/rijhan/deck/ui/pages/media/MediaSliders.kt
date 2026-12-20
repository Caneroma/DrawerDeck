package com.rijhan.deck.ui.pages.media

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.ui.components.pullGestureBlocker
import com.rijhan.deck.ui.theme.DeckMonoSmall
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import kotlin.math.roundToInt

private val SliderTouchHeight = 48.dp
private val TrackHeight = 4.dp
private val ThumbRest = 5.dp
private val ThumbDragging = 9.dp
private val BubbleWidth = 72.dp
private val BubbleLift = 40.dp

/** Fraction of the track at horizontal position [x] in a track [widthPx] wide, clamped to 0..1. */
fun sliderFractionAt(x: Float, widthPx: Int): Float {
    if (widthPx <= 0 || x.isNaN()) return 0f
    return (x / widthPx).coerceIn(0f, 1f)
}

/**
 * Thin custom slider for the seek bar and the volume. Stateless about the value: the caller
 * owns it and gets every move through [onChange] (live, while dragging or on a tap) and
 * [onChangeFinished] when the finger lifts. The lime fill shows the value. The cream thumb grows
 * while the finger is down, and [valueLabel] draws a bubble above it with the value at the finger.
 * The touch target is 48 dp tall. TalkBack can move the value by its progress action.
 */
@Composable
fun MediaSlider(
    fraction: Float,
    enabled: Boolean,
    label: String,
    onChange: (Float) -> Unit,
    onChangeFinished: () -> Unit,
    modifier: Modifier = Modifier,
    valueLabel: ((Float) -> String)? = null,
    disabledReason: String? = null,
) {
    var dragging by remember { mutableStateOf(false) }
    var trackWidthPx by remember { mutableIntStateOf(0) }
    val currentOnChange by rememberUpdatedState(onChange)
    val currentOnFinished by rememberUpdatedState(onChangeFinished)
    val shown = if (fraction.isNaN()) 0f else fraction.coerceIn(0f, 1f)
    val reduceMotion = rememberMediaReduceMotion()
    val thumbRadius by animateDpAsState(
        targetValue = if (dragging) ThumbDragging else ThumbRest,
        animationSpec = tween(durationMillis = if (reduceMotion) 0 else 140, easing = FastOutSlowInEasing),
        label = "sliderThumb",
    )
    val reason = disabledReason ?: "Unavailable"
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(SliderTouchHeight)
            .pullGestureBlocker(),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .onSizeChanged { trackWidthPx = it.width }
                .semantics {
                    contentDescription = label
                    progressBarRangeInfo = ProgressBarRangeInfo(shown, 0f..1f)
                    if (enabled) {
                        setProgress { target ->
                            currentOnChange(target.coerceIn(0f, 1f))
                            currentOnFinished()
                            true
                        }
                    } else {
                        disabled()
                        stateDescription = reason
                    }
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
                drawCircle(
                    color = if (enabled) DeckText else DeckSurfaceHighest,
                    radius = thumbRadius.toPx(),
                    center = Offset(fillWidth, centreY),
                )
            }
            val bubble = valueLabel
            if (dragging && bubble != null) {
                Text(
                    text = bubble(shown),
                    style = DeckMonoSmall.copy(fontSize = 12.sp),
                    color = DeckText,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .offset {
                            IntOffset(
                                x = sliderBubbleStart(shown, trackWidthPx.toFloat(), BubbleWidth.toPx()).roundToInt(),
                                y = -BubbleLift.roundToPx(),
                            )
                        }
                        .width(BubbleWidth)
                        .background(DeckSurfaceRaised, RoundedCornerShape(10.dp))
                        .padding(vertical = 4.dp),
                )
            }
        }
    }
}
