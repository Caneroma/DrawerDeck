package com.rijhan.deck.ui.settings

import android.provider.Settings
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.rijhan.deck.R
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import com.rijhan.deck.ui.components.rememberHaptic
import com.rijhan.deck.ui.shell.PageIcon
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSurface
import com.rijhan.deck.ui.theme.DeckSurfaceHighest
import com.rijhan.deck.ui.theme.DeckText

/** Fixed row height. Exact maths for the drag needs a known height in px. */
val PageRowHeight: Dp = 52.dp

private const val HIDDEN_ALPHA = 0.6f
private const val LIFT_SCALE = 1.03f
private const val SPRING_STIFFNESS = 400f
private val LiftShape = RoundedCornerShape(12.dp)

/**
 * Reorderable page list for the settings sheet. Rows are positioned by absolute
 * translation inside a box of fixed height, so the drag can compute each slot
 * exactly. The new order is reported once, when the drag is released.
 */
@Composable
fun PageRows(
    pages: List<PageConfig>,
    haptics: Boolean,
    onOrderChange: (List<PageConfig>) -> Unit,
    onVisibleChange: (id: String, visible: Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val rowHeightPx = with(density) { PageRowHeight.toPx() }
    val drag = remember(rowHeightPx) { PageDragState(rowHeightPx) }
    val reduceMotion = rememberReducedMotion()
    val visibleCount = PageConfigOps.visible(pages).size

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(PageRowHeight * pages.size)
            .background(DeckSurface, DeckShapes.inset)
            .border(1.dp, DeckHairline, DeckShapes.inset),
    ) {
        pages.forEachIndexed { index, page ->
            key(page.id) {
                PageRow(
                    page = page,
                    index = index,
                    count = pages.size,
                    rowHeightPx = rowHeightPx,
                    drag = drag,
                    reduceMotion = reduceMotion,
                    haptics = haptics,
                    isLastVisible = page.visible && visibleCount <= 1,
                    onMove = { delta -> onOrderChange(PageConfigOps.move(pages, page.id, delta)) },
                    onDragEnd = { from, to -> onOrderChange(moveItem(pages, from, to)) },
                    onVisibleChange = { visible -> onVisibleChange(page.id, visible) },
                    modifier = Modifier.align(Alignment.TopStart),
                )
            }
        }
    }
}

@Composable
private fun PageRow(
    page: PageConfig,
    index: Int,
    count: Int,
    rowHeightPx: Float,
    drag: PageDragState,
    reduceMotion: Boolean,
    haptics: Boolean,
    isLastVisible: Boolean,
    onMove: (Int) -> Unit,
    onDragEnd: (from: Int, to: Int) -> Unit,
    onVisibleChange: (Boolean) -> Unit,
    modifier: Modifier,
) {
    val isDragged = drag.isDragging && drag.startIndex == index
    val lifted = isDragged && !reduceMotion
    val haptic = rememberHaptic(enabled = haptics)

    val currentIndex by rememberUpdatedState(index)
    val currentCount by rememberUpdatedState(count)
    val currentHaptic by rememberUpdatedState(haptic)
    val currentOnDragEnd by rememberUpdatedState(onDragEnd)

    val slotTarget = index * rowHeightPx
    val target = when {
        isDragged -> slotTarget + drag.displayOffsetPx()
        drag.isDragging -> slotTarget + drag.slotOffsetFor(index)
        else -> slotTarget
    }
    val position = remember { Animatable(slotTarget) }
    LaunchedEffect(target, reduceMotion, isDragged) {
        if (isDragged || reduceMotion) {
            position.snapTo(target)
        } else {
            position.animateTo(
                targetValue = target,
                animationSpec = spring(dampingRatio = 1f, stiffness = SPRING_STIFFNESS),
            )
        }
    }

    val title = page.title
    val alpha = if (page.visible) 1f else HIDDEN_ALPHA
    val rowLabel = "Position ${index + 1} of $count"
    val moveActions = buildList {
        if (index > 0) add(CustomAccessibilityAction("Move up") { onMove(-1); true })
        if (index < count - 1) add(CustomAccessibilityAction("Move down") { onMove(1); true })
    }

    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(PageRowHeight)
            .zIndex(if (isDragged) 1f else 0f)
            .graphicsLayer {
                translationY = position.value
                scaleX = if (lifted) LIFT_SCALE else 1f
                scaleY = if (lifted) LIFT_SCALE else 1f
                shadowElevation = if (lifted) 8.dp.toPx() else 0f
                shape = LiftShape
                clip = false
            }
            .background(if (isDragged) DeckSurfaceHighest else Color.Transparent, LiftShape)
            .drawRowDivider(show = index < count - 1)
            .semantics {
                stateDescription = rowLabel
                customActions = moveActions
            },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(48.dp)
                .fillMaxHeight()
                .pointerInput(page.id) {
                    detectDragGestures(
                        onDragStart = {
                            drag.start(currentIndex, currentCount)
                        },
                        onDrag = { change, amount ->
                            change.consume()
                            if (drag.drag(amount.y)) currentHaptic(HapticFeedbackType.TextHandleMove)
                        },
                        onDragEnd = { finishDrag(drag, currentOnDragEnd) },
                        onDragCancel = { drag.cancel() },
                    )
                }
                .semantics { contentDescription = "Reorder $title" },
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_drag_handle),
                contentDescription = null,
                tint = DeckMuted.copy(alpha = alpha),
                modifier = Modifier.size(24.dp),
            )
        }
        PageIcon(type = page.type, tint = DeckMuted.copy(alpha = alpha))
        Spacer(modifier = Modifier.width(12.dp))
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .pointerInput(page.id) {
                    detectDragGesturesAfterLongPress(
                        onDragStart = {
                            drag.start(currentIndex, currentCount)
                        },
                        onDrag = { change, amount ->
                            change.consume()
                            if (drag.drag(amount.y)) currentHaptic(HapticFeedbackType.TextHandleMove)
                        },
                        onDragEnd = { finishDrag(drag, currentOnDragEnd) },
                        onDragCancel = { drag.cancel() },
                    )
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyLarge,
                color = DeckText.copy(alpha = alpha),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Switch(
            checked = page.visible,
            onCheckedChange = onVisibleChange,
            enabled = !isLastVisible,
            colors = deckSwitchColors(),
            modifier = Modifier
                .padding(end = 8.dp)
                .semantics { contentDescription = "Show $title" },
        )
    }
}

/** Ends a drag and reports the new order only when the slot changed. */
private fun finishDrag(drag: PageDragState, onDragEnd: (Int, Int) -> Unit) {
    val move = drag.end() ?: return
    onDragEnd(move.first, move.second)
}

/** Hairline along the bottom edge of a row, drawn except under the last row. */
private fun Modifier.drawRowDivider(show: Boolean): Modifier =
    if (!show) this else drawBehind {
        drawLine(
            color = DeckHairline,
            start = Offset(0f, size.height),
            end = Offset(size.width, size.height),
            strokeWidth = 1.dp.toPx(),
        )
    }

@Composable
private fun rememberReducedMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        Settings.Global.getFloat(
            context.contentResolver,
            Settings.Global.ANIMATOR_DURATION_SCALE,
            1f,
        ) == 0f
    }
}
