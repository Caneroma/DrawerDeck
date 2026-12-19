package com.rijhan.deck.ui.pages.input

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.MouseButton
import com.rijhan.deck.proto.PointerButton
import com.rijhan.deck.proto.PointerMove
import com.rijhan.deck.proto.PointerScroll
import com.rijhan.deck.ui.theme.DeckBackground
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckWarning

private const val TAP_TIMEOUT_MS = 350L
private const val DRAG_LOCK_LABEL = "Drag on"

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
) {
    val ready = connection is ConnectionState.Ready
    val latestOnInput by rememberUpdatedState(onInput)
    val latestReady by rememberUpdatedState(ready)
    val accumulator = remember { PointerAccumulator() }
    var dragLock by remember { mutableStateOf(false) }
    val latestDragLock by rememberUpdatedState(dragLock)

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
            if (!dragLock) {
                dragLock = true
                latestOnInput(pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, true))
            } else {
                dragLock = false
                latestOnInput(pointerButtonEvent(MouseButton.MOUSE_BUTTON_LEFT, false))
            }
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "Drag to move · Tap to click",
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
        )
        Text(
            text = "Two fingers to scroll · Two-finger tap for right click",
            style = MaterialTheme.typography.bodySmall,
            color = DeckMuted,
        )

        if (!ready) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                color = DeckWarning.copy(alpha = 0.14f),
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(
                    1.dp,
                    DeckWarning.copy(alpha = 0.4f),
                ),
            ) {
                Text(
                    text = "Connect to use the touchpad",
                    style = MaterialTheme.typography.bodyMedium,
                    color = DeckWarning,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                )
            }
        }

        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .clip(RoundedCornerShape(20.dp))
                .background(DeckSurface)
                .border(
                    width = 1.dp,
                    color = if (dragLock) {
                        DeckPrimary
                    } else {
                        DeckSurfaceRaised
                    },
                    shape = RoundedCornerShape(20.dp),
                )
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
                                    val (moveX, moveY) = accumulator.addMove(delta.x, delta.y)
                                    if ((moveX != 0 || moveY != 0) && latestReady) {
                                        latestOnInput(pointerMoveEvent(moveX, moveY))
                                    }
                                } else {
                                    val (scrollX, scrollY) =
                                        accumulator.addScroll(delta.x, delta.y, notchPx)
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
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "Touch surface",
                    style = MaterialTheme.typography.labelMedium,
                    color = DeckMuted,
                )
                if (dragLock) {
                    Text(
                        text = "Drag lock active",
                        style = MaterialTheme.typography.labelMedium,
                        color = DeckPrimary,
                    )
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedButton(
                onClick = { click(MouseButton.MOUSE_BUTTON_LEFT) },
                enabled = ready,
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 56.dp),
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
            ) {
                Text("Left", maxLines = 1)
            }
            OutlinedButton(
                onClick = { click(MouseButton.MOUSE_BUTTON_RIGHT) },
                enabled = ready,
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 56.dp),
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
            ) {
                Text("Right", maxLines = 1)
            }
            if (dragLock) {
                Button(
                    onClick = toggleDrag,
                    enabled = ready,
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 56.dp),
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = DeckPrimary,
                        contentColor = DeckBackground,
                    ),
                ) {
                    Text(DRAG_LOCK_LABEL, maxLines = 1)
                }
            } else {
                OutlinedButton(
                    onClick = toggleDrag,
                    enabled = ready,
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 56.dp),
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
                ) {
                    Text("Drag", maxLines = 1)
                }
            }
        }
    }
}
