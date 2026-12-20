package com.rijhan.deck.ui.pages.input

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.settings.DEFAULT_POINTER_SPEED
import com.rijhan.deck.core.settings.applyPointerSpeed
import com.rijhan.deck.core.settings.applyScrollDirection
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.MouseButton
import com.rijhan.deck.proto.PointerButton
import com.rijhan.deck.proto.PointerMove
import com.rijhan.deck.proto.PointerScroll
import com.rijhan.deck.ui.components.DeckInfoBanner
import com.rijhan.deck.ui.components.DeckMicroLabel
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.theme.DeckFaintMuted
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckOnPrimary
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckSurfaceWell
import com.rijhan.deck.ui.theme.DeckText
import com.rijhan.deck.ui.theme.DeckWarning
import com.rijhan.deck.ui.theme.DeckAccentLabel
import kotlin.math.roundToInt

private const val TAP_TIMEOUT_MS = 350L
private const val DRAG_LOCK_LABEL = "Drag on"
private const val PAD_HINT = "Drag to move · Tap to click · Two-finger scroll"
private const val PAD_HINT_FADE_MS = 160
private val SideButtonsWidth = 112.dp

private fun pointerMoveEvent(dx: Int, dy: Int): InputEvent =
    InputEvent.newBuilder()
        .setPointerMove(PointerMove.newBuilder().setDx(dx).setDy(dy))
        .build()

private fun pointerScrollEvent(dx: Int, dy: Int): InputEvent =
    InputEvent.newBuilder()
        .setPointerScroll(PointerScroll.newBuilder().setDx(dx).setDy(dy))
        .build()

private fun pointerButtonEvent(button: MouseButton, pressed: Boolean): InputEvent =
    InputEvent.newBuilder()
        .setPointerButton(
            PointerButton.newBuilder()
                .setButton(button)
                .setPressed(pressed),
        )
        .build()

@Composable
fun TouchpadPage(
    connection: ConnectionState,
    onInput: (InputEvent) -> Unit,
    modifier: Modifier = Modifier,
    pointerSpeed: Float = DEFAULT_POINTER_SPEED,
    naturalScroll: Boolean = true,
    haptics: Boolean = true,
) {
    val ready = connection is ConnectionState.Ready
    val latestOnInput by rememberUpdatedState(onInput)
    val latestReady by rememberUpdatedState(ready)
    val latestSpeed by rememberUpdatedState(pointerSpeed)
    val latestNaturalScroll by rememberUpdatedState(naturalScroll)
    val haptic = rememberHaptic(haptics)
    val accumulator = remember { PointerAccumulator() }
    var dragLock by remember { mutableStateOf(false) }
    val latestDragLock by rememberUpdatedState(dragLock)
    var padTouched by remember { mutableStateOf(false) }

    LaunchedEffect(ready) {
        if (!ready) {
            accumulator.reset()
            if (dragLock) {
                dragLock = false
                latestOnInput(pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, false))
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            if (latestDragLock && latestReady) {
                latestOnInput(pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, false))
            }
        }
    }

    val click: (MouseButton) -> Unit = { button ->
        if (latestReady) {
            latestOnInput(pointerButtonEvent(button, true))
            latestOnInput(pointerButtonEvent(button, false))
        }
    }

    val toggleDrag: () -> Unit = {
        if (latestReady) {
            haptic(HapticFeedbackType.LongPress)
            if (!dragLock) {
                dragLock = true
                latestOnInput(pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, true))
            } else {
                dragLock = false
                latestOnInput(pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, false))
            }
        }
    }

    val surfaceShape = DeckShapes.trackpad
    val washColor by animateColorAsState(
        targetValue = if (dragLock) DeckPrimary.copy(alpha = 0.07f) else Color.Transparent,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "dragLockWash",
    )
    val borderColor by animateColorAsState(
        targetValue = if (dragLock) DeckPrimary else DeckHairline,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "dragLockBorder",
    )
    val hintAlpha by animateFloatAsState(
        targetValue = if (padTouched) 0f else 1f,
        animationSpec = tween(durationMillis = PAD_HINT_FADE_MS, easing = FastOutSlowInEasing),
        label = "padHintAlpha",
    )

    val pad: @Composable (Modifier) -> Unit = { padModifier ->
        Box(
            modifier = padModifier
                .clip(surfaceShape)
                .background(Brush.verticalGradient(listOf(DeckSurfaceRaised, DeckSurface)))
                .background(washColor)
                .border(
                    width = if (dragLock) 1.5.dp else 1.dp,
                    color = borderColor,
                    shape = surfaceShape,
                )
                .pointerInput(Unit) {
                    awaitPointerEventScope {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            if (event.type == PointerEventType.Press) padTouched = true
                        }
                    }
                }
                .pointerInput(ready, dragLock) {
                    if (!ready) return@pointerInput
                    val notchPx = 40.dp.toPx()
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        down.consume()
                        val downTime = down.uptimeMillis
                        var lastEventTime = downTime
                        var previousCentroid = down.position
                        var referenceCentroid = down.position
                        var previousCount = 1
                        var previousIds = setOf(down.id)
                        var maxPointers = 1
                        var maxDistance = 0f

                        while (true) {
                            val event = awaitPointerEvent()
                            val pressedChanges = event.changes.filter { it.pressed }
                            if (pressedChanges.isEmpty()) {
                                lastEventTime = event.changes.maxOfOrNull { it.uptimeMillis }
                                    ?: lastEventTime
                                event.changes.forEach { it.consume() }
                                break
                            }

                            val count = pressedChanges.size
                            if (count > maxPointers) maxPointers = count
                            val ids = pressedChanges.mapTo(HashSet()) { it.id }
                            val centroid = pressedChanges.fold(Offset.Zero) { acc, change ->
                                acc + change.position
                            } / count.toFloat()

                            if (count == previousCount && ids == previousIds) {
                                val delta = centroid - previousCentroid
                                val distance = (centroid - referenceCentroid).getDistance()
                                if (distance > maxDistance) maxDistance = distance

                                if (count == 1) {
                                    val (speedX, speedY) =
                                        applyPointerSpeed(delta.x, delta.y, latestSpeed)
                                    val (moveX, moveY) = accumulator.addMove(speedX, speedY)
                                    if ((moveX != 0 || moveY != 0) && latestReady) {
                                        latestOnInput(pointerMoveEvent(moveX, moveY))
                                    }
                                } else {
                                    val (directedX, directedY) =
                                        applyScrollDirection(delta.x, delta.y, latestNaturalScroll)
                                    val (scrollX, scrollY) =
                                        accumulator.addScroll(directedX, directedY, notchPx)
                                    if ((scrollX != 0 || scrollY != 0) && latestReady) {
                                        latestOnInput(pointerScrollEvent(scrollX, scrollY))
                                    }
                                }
                            } else {
                                // Pointer count changed: rebase to avoid a centroid jump
                                // and to measure movement from the new configuration.
                                referenceCentroid = centroid
                            }

                            previousCentroid = centroid
                            previousCount = count
                            previousIds = ids
                            pressedChanges.forEach { it.consume() }
                            lastEventTime = pressedChanges.maxOf { it.uptimeMillis }
                        }

                        val duration = lastEventTime - downTime
                        val isTap = duration <= TAP_TIMEOUT_MS &&
                            maxDistance <= viewConfiguration.touchSlop
                        if (isTap && latestReady && !latestDragLock && maxPointers <= 2) {
                            when (maxPointers) {
                                1 -> {
                                    latestOnInput(
                                        pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, true),
                                    )
                                    latestOnInput(
                                        pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, false),
                                    )
                                }
                                2 -> {
                                    latestOnInput(
                                        pointerButtonEvent(MouseButton.MOUSE_BUTTON_RIGHT, true),
                                    )
                                    latestOnInput(
                                        pointerButtonEvent(MouseButton.MOUSE_BUTTON_RIGHT, false),
                                    )
                                }
                            }
                        }
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
            ) {
                DeckMicroLabel(
                    text = "Touch surface",
                    color = DeckMuted,
                )
                if (dragLock) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(DeckPrimary),
                        )
                        Text(
                            text = "Drag lock active",
                            style = MaterialTheme.typography.labelMedium.copy(
                                fontWeight = FontWeight.Medium,
                                letterSpacing = 0.3.sp,
                            ),
                            color = DeckAccentLabel,
                        )
                    }
                }
            }
            Text(
                text = PAD_HINT,
                style = MaterialTheme.typography.labelSmall,
                color = DeckMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = DeckSpacing.sm)
                    .alpha(hintAlpha),
            )
        }
    }

    val offlineBanner: @Composable () -> Unit = {
        if (!ready) {
            DeckInfoBanner(
                text = "Connect to use the touchpad",
                color = DeckWarning,
            )
        }
    }

    val trayShape = DeckShapes.tray

    BoxWithConstraints(
        modifier = modifier
            .fillMaxSize()
            .padding(
                start = DeckSpacing.screenGutter,
                end = DeckSpacing.screenGutter,
                top = DeckSpacing.sm,
                bottom = DeckSpacing.lg,
            ),
    ) {
        when (touchpadArrangement(maxWidth.value.roundToInt(), maxHeight.value.roundToInt())) {
            TouchpadArrangement.PadAndSideButtons -> Row(
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.md),
            ) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
                ) {
                    offlineBanner()
                    pad(Modifier.weight(1f).fillMaxWidth())
                }
                Column(
                    modifier = Modifier
                        .width(SideButtonsWidth)
                        .fillMaxHeight()
                        .clip(trayShape)
                        .background(DeckSurfaceWell)
                        .border(1.dp, DeckHairline, trayShape)
                        .padding(DeckSpacing.xs),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.xs),
                ) {
                    TouchpadSegment(
                        label = "Left",
                        active = false,
                        enabled = ready,
                        onClick = { click(MouseButton.MOUSE_BUTTON_LEFT) },
                        modifier = Modifier.fillMaxWidth().weight(1f),
                    )
                    TouchpadSegment(
                        label = "Right",
                        active = false,
                        enabled = ready,
                        onClick = { click(MouseButton.MOUSE_BUTTON_RIGHT) },
                        modifier = Modifier.fillMaxWidth().weight(1f),
                    )
                    TouchpadSegment(
                        label = if (dragLock) DRAG_LOCK_LABEL else "Drag",
                        active = dragLock,
                        enabled = ready,
                        onClick = toggleDrag,
                        modifier = Modifier.fillMaxWidth().weight(1f),
                    )
                }
            }

            TouchpadArrangement.PadAboveButtons -> Column(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(DeckSpacing.md),
            ) {
                offlineBanner()
                pad(Modifier.weight(1f).fillMaxWidth())
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(trayShape)
                        .background(DeckSurfaceWell)
                        .border(1.dp, DeckHairline, trayShape)
                        .padding(DeckSpacing.xs),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TouchpadSegment(
                        label = "Left",
                        active = false,
                        enabled = ready,
                        onClick = { click(MouseButton.MOUSE_BUTTON_LEFT) },
                        modifier = Modifier.weight(1f),
                    )
                    SegmentSeparator()
                    TouchpadSegment(
                        label = "Right",
                        active = false,
                        enabled = ready,
                        onClick = { click(MouseButton.MOUSE_BUTTON_RIGHT) },
                        modifier = Modifier.weight(1f),
                    )
                    SegmentSeparator()
                    TouchpadSegment(
                        label = if (dragLock) DRAG_LOCK_LABEL else "Drag",
                        active = dragLock,
                        enabled = ready,
                        onClick = toggleDrag,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }
}

@Composable
private fun TouchpadSegment(
    label: String,
    active: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val backgroundColor by animateColorAsState(
        targetValue = when {
            active -> DeckPrimary
            enabled && pressed -> DeckSurfaceRaised
            else -> Color.Transparent
        },
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "segmentBackground",
    )
    val contentColor by animateColorAsState(
        targetValue = when {
            active -> DeckOnPrimary
            enabled -> DeckText
            else -> DeckFaintMuted
        },
        animationSpec = tween(durationMillis = 120, easing = FastOutSlowInEasing),
        label = "segmentContent",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = 56.dp)
            .pressScale(interaction, enabled)
            .clip(DeckShapes.segment)
            .background(backgroundColor)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge.copy(
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            ),
            color = contentColor,
            maxLines = 1,
        )
    }
}

@Composable
private fun SegmentSeparator() {
    Box(
        modifier = Modifier
            .width(1.dp)
            .height(24.dp)
            .background(DeckHairline),
    )
}
