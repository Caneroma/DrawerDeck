package com.rijhan.deck.ui.pages.media

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.toFiniteSpec
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor

private val WheelHeight = 56.dp
private val WheelShape = RoundedCornerShape(20.dp)
private val RidgeInset = 12.dp
private val RidgeMinWidth = 1f.dp
private val RidgeMaxWidth = 2.5f.dp
private val MarkerWidth = 2.dp

private const val PRESSED_SCALE = 1.02f
private const val MUTED_ALPHA = 0.4f
private const val DISABLED_ALPHA = 0.45f
private const val RIDGE_MAX_ALPHA = 0.32f
private const val RIDGE_FADE_END = 0.22f
private const val KEY_STEP_PERCENT = 5f
private const val TICK_INTERVAL_MS = 40L
private const val STILL_RELEASE_MS = 80L
private const val NANOS_PER_MS = 1_000_000L
private const val NANOS_PER_SECOND = 1_000_000_000f

/**
 * A horizontal thumbwheel for the volume, like the wheel on a headphone cable. A drag anywhere on
 * it moves the volume, with no thumb to find. A release with speed carries on with momentum, and
 * a touch while it coasts takes over at once. A tap does nothing.
 *
 * [fraction] is the volume from 0 to 1. [onChange] gets each new value from 0 to 1, and
 * [onChangeFinished] comes when the finger lifts or the momentum stops. A gesture that moves the
 * wheel while [muted] calls [onUnmute] once, before its first volume change. The ridges follow the
 * value, so they move with the finger and with the PC's own changes.
 */
@Composable
fun VolumeWheel(
    fraction: Float,
    muted: Boolean,
    enabled: Boolean,
    haptic: (HapticFeedbackType) -> Unit,
    onChange: (Float) -> Unit,
    onChangeFinished: () -> Unit,
    onUnmute: () -> Unit,
    modifier: Modifier = Modifier,
    disabledReason: String? = null,
) {
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    val reduceMotion = rememberMediaReduceMotion()
    val externalPercent = if (fraction.isNaN()) 0f else WheelMath.clampPercent(fraction * 100f)
    val currentExternal by rememberUpdatedState(externalPercent)
    val currentOnChange by rememberUpdatedState(onChange)
    val currentOnFinished by rememberUpdatedState(onChangeFinished)
    val currentHaptic by rememberUpdatedState(haptic)
    val currentMuted by rememberUpdatedState(muted)
    val currentOnUnmute by rememberUpdatedState(onUnmute)
    val gesture = remember { WheelGesture() }

    var livePercent by remember { mutableFloatStateOf(externalPercent) }
    var interacting by remember { mutableStateOf(false) }
    var pressed by remember { mutableStateOf(false) }
    val coast = remember { CoastSlot() }
    val tickGate = remember { RateGate(TICK_INTERVAL_MS) }
    val rubber = remember { Animatable(0f) }
    val shownPercent = if (interacting) livePercent else externalPercent
    val currentShown by rememberUpdatedState(shownPercent)

    val motion = DeckMotion.resolve(DeckMotion.settle, reduceMotion).toFiniteSpec<Float>()
    val pressScale by animateFloatAsState(
        targetValue = if (enabled && pressed) PRESSED_SCALE else 1f,
        animationSpec = motion,
        label = "wheelPress",
    )

    // Muted, the ridges hold where they were until the wheel moves again.
    val liveRidgeDp = WheelMath.ridgeOffsetDp(shownPercent)
    val heldRidgeDp = remember(muted) { liveRidgeDp }
    val ridgeBaseDp = if (muted && !interacting) heldRidgeDp else liveRidgeDp

    fun setPercent(next: Float, nowMs: Long) {
        val previous = livePercent
        livePercent = next
        when (WheelMath.tickFor(previous, next)) {
            WheelTick.Firm -> currentHaptic(HapticFeedbackType.LongPress)
            WheelTick.Light -> if (tickGate.tryPass(nowMs)) currentHaptic(HapticFeedbackType.TextHandleMove)
            WheelTick.None -> Unit
        }
        currentOnChange(next / 100f)
    }

    fun endInteraction() {
        interacting = false
        gesture.onEnd()
        currentOnFinished()
    }

    fun rubberBackAfter(excessDp: Float) {
        if (excessDp == 0f) return
        scope.launch {
            rubber.snapTo(WheelMath.rubberBandTravelDp(excessDp))
            rubber.animateTo(0f, motion)
        }
    }

    fun coastFrom(startPercent: Float, velocityDp: Float) {
        coast.job = scope.launch {
            val startNanos = withFrameNanos { it }
            while (true) {
                val nanos = withFrameNanos { it }
                val elapsed = (nanos - startNanos) / NANOS_PER_SECOND
                val raw = WheelMath.momentumPercentAt(startPercent, velocityDp, elapsed)
                if (raw < 0f || raw > 100f) {
                    setPercent(WheelMath.clampPercent(raw), nanos / NANOS_PER_MS)
                    rubberBackAfter(WheelMath.momentumExcessDp(startPercent, velocityDp))
                    break
                }
                if (WheelMath.momentumSettled(velocityDp, elapsed)) break
                setPercent(raw, nanos / NANOS_PER_MS)
            }
            coast.job = null
            endInteraction()
        }
    }

    fun release(velocityDp: Float) {
        if (reduceMotion || abs(velocityDp) < WheelMath.MIN_MOMENTUM_DP_PER_S) {
            endInteraction()
        } else {
            coastFrom(livePercent, velocityDp)
        }
    }

    fun stepBy(delta: Float) {
        currentOnChange(WheelMath.clampPercent(currentShown + delta) / 100f)
        currentOnFinished()
    }

    val dimAlpha = when {
        !enabled -> DISABLED_ALPHA
        muted -> MUTED_ALPHA
        else -> 1f
    }
    val reason = disabledReason ?: "Unavailable"

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(WheelHeight)
            .graphicsLayer {
                scaleX = pressScale
                scaleY = pressScale
                alpha = dimAlpha
            }
            .clip(WheelShape)
            .background(DeckSurfaceRaised, WheelShape)
            .semantics {
                contentDescription = WheelMath.describeVolume(shownPercent)
                progressBarRangeInfo = ProgressBarRangeInfo(shownPercent, 0f..100f)
                stateDescription = listOfNotNull(
                    if (muted) "Muted" else "Sound on",
                    if (enabled) null else reason,
                ).joinToString(", ")
                if (enabled) {
                    setProgress { target ->
                        currentOnChange((target / 100f).coerceIn(0f, 1f))
                        currentOnFinished()
                        true
                    }
                    customActions = listOf(
                        CustomAccessibilityAction("Increase by 5") {
                            stepBy(KEY_STEP_PERCENT)
                            true
                        },
                        CustomAccessibilityAction("Decrease by 5") {
                            stepBy(-KEY_STEP_PERCENT)
                            true
                        },
                    )
                } else {
                    disabled()
                }
            }
            .pointerInput(enabled) {
                if (!enabled) return@pointerInput
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    // A touch during momentum takes over, so a tap then still ends with a send.
                    val wasCoasting = coast.job != null
                    coast.job?.cancel()
                    coast.job = null
                    gesture.onEnd()
                    if (!interacting) livePercent = currentExternal
                    interacting = true
                    pressed = true
                    val tracker = VelocityTracker()
                    tracker.addPosition(down.uptimeMillis, down.position)
                    var moved = wasCoasting
                    var lastMoveMs = down.uptimeMillis
                    var lastEventMs = down.uptimeMillis
                    var stillDown: Boolean
                    do {
                        val event = awaitPointerEvent()
                        event.changes.forEach { change ->
                            lastEventMs = change.uptimeMillis
                            if (change.positionChanged()) {
                                change.consume()
                                val dragDp = (change.position.x - change.previousPosition.x) / density.density
                                if (dragDp != 0f) {
                                    moved = true
                                    lastMoveMs = change.uptimeMillis
                                    tracker.addPosition(change.uptimeMillis, change.position)
                                    if (gesture.onMove(currentMuted).isNotEmpty()) currentOnUnmute()
                                    setPercent(WheelMath.dragTo(livePercent, dragDp), change.uptimeMillis)
                                }
                            }
                        }
                        stillDown = event.changes.any { it.pressed }
                    } while (stillDown)
                    pressed = false
                    if (moved) {
                        // A finger that stopped before it lifted does not fling.
                        val still = lastEventMs - lastMoveMs > STILL_RELEASE_MS
                        val velocityDp = if (still) 0f else tracker.calculateVelocity().x / density.density
                        release(velocityDp)
                    } else {
                        interacting = false
                    }
                }
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val spacing = WheelMath.RIDGE_SPACING_DP.dp.toPx()
            val inset = RidgeInset.toPx()
            val centre = size.width / 2f
            val offset = (ridgeBaseDp + rubber.value).dp.toPx()
            val ridgeTop = inset
            val ridgeBottom = size.height - inset
            val firstIndex = ceil((-centre - offset) / spacing).toInt()
            val lastIndex = floor((size.width - centre - offset) / spacing).toInt()
            for (index in firstIndex..lastIndex) {
                val x = centre + offset + index * spacing
                val strength = WheelMath.ridgeEmphasis(x - centre, centre)
                drawLine(
                    color = DeckText.copy(alpha = RIDGE_MAX_ALPHA * strength),
                    start = Offset(x, ridgeTop),
                    end = Offset(x, ridgeBottom),
                    strokeWidth = (RidgeMinWidth + (RidgeMaxWidth - RidgeMinWidth) * strength).toPx(),
                    cap = StrokeCap.Round,
                )
            }
            // Soft ends: the raised fill fades in from both edges for the cylinder look.
            val fill = DeckSurfaceRaised
            drawRect(
                brush = Brush.horizontalGradient(
                    colorStops = arrayOf(
                        0f to fill,
                        RIDGE_FADE_END to fill.copy(alpha = 0f),
                        1f - RIDGE_FADE_END to fill.copy(alpha = 0f),
                        1f to fill,
                    ),
                ),
                size = Size(size.width, size.height),
            )
            drawLine(
                color = DeckPrimary,
                start = Offset(centre, ridgeTop),
                end = Offset(centre, ridgeBottom),
                strokeWidth = MarkerWidth.toPx(),
                cap = StrokeCap.Round,
            )
        }
    }
}

/** Holds the running momentum so a touch can cancel it. */
private class CoastSlot {
    var job: Job? = null
}
