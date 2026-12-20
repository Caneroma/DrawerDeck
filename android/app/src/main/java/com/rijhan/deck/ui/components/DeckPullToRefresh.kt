package com.rijhan.deck.ui.components

import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshState
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.input.pointer.pointerInput
import com.rijhan.deck.core.control.RefreshDecision
import com.rijhan.deck.core.control.RefreshPage
import com.rijhan.deck.core.control.RefreshPolicy
import com.rijhan.deck.core.control.RefreshSkip
import com.rijhan.deck.ui.pages.macros.rememberMacroReduceMotion
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged

/**
 * Pull down from the top of a page to refresh it. Every page that takes it uses this wrapper, so
 * the indicator, the haptic ticks and the spinner timing match.
 *
 * A released pull asks [RefreshPolicy.decide]. A start calls [onRefresh] and shows the spinner
 * until [freshnessKey] changes or the timeout passes. A skip calls [onSkipped] and the gesture
 * finishes at once. [catchDrags] is for content that does not scroll: it adds a scrollable with
 * no range so a drag on the content still reaches the pull, while sliders block that drag with
 * [pullGestureBlocker].
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DeckPullToRefresh(
    page: RefreshPage,
    ready: Boolean,
    hasTargets: Boolean,
    cooldownUntilMs: Long,
    freshnessKey: Any?,
    haptics: Boolean,
    catchDrags: Boolean,
    onRefresh: () -> Unit,
    onSkipped: (RefreshDecision.Skip) -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val state = rememberPullToRefreshState()
    val reduceMotion = rememberMacroReduceMotion()
    val haptic = rememberHaptic(haptics)
    val currentHaptic by rememberUpdatedState(haptic)
    val currentOnRefresh by rememberUpdatedState(onRefresh)
    val currentOnSkipped by rememberUpdatedState(onSkipped)
    var refreshing by remember { mutableStateOf(false) }
    var lastStartMs by remember { mutableLongStateOf(0L) }
    var startedAtMs by remember { mutableLongStateOf(0L) }
    var startKey by remember { mutableStateOf<Any?>(null) }

    LaunchedEffect(refreshing, freshnessKey) {
        if (!refreshing) return@LaunchedEffect
        val remaining = RefreshPolicy.spinnerRemainingMs(
            startedAt = startedAtMs,
            now = System.currentTimeMillis(),
            startKey = startKey,
            currentKey = freshnessKey,
        )
        if (remaining > 0L) delay(remaining)
        refreshing = false
        currentHaptic(HapticFeedbackType.TextHandleMove)
    }

    LaunchedEffect(state) {
        snapshotFlow { state.distanceFraction >= 1f }
            .distinctUntilChanged()
            .collect { pastThreshold ->
                if (pastThreshold) currentHaptic(HapticFeedbackType.TextHandleMove)
            }
    }

    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = {
            val now = System.currentTimeMillis()
            when (
                val decision = RefreshPolicy.decide(
                    page = page,
                    lastRefreshAt = lastStartMs,
                    now = now,
                    cooldownUntil = cooldownUntilMs,
                    ready = ready,
                    hasTargets = hasTargets,
                )
            ) {
                is RefreshDecision.Start -> {
                    lastStartMs = now
                    startedAtMs = now
                    startKey = freshnessKey
                    refreshing = true
                    currentOnRefresh()
                }

                is RefreshDecision.Skip -> currentOnSkipped(decision)
            }
        },
        modifier = modifier,
        state = state,
        indicator = {
            PullToRefreshDefaults.Indicator(
                state = state,
                isRefreshing = refreshing,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .graphicsLayer {
                        alpha = if (reduceMotion && !refreshing) {
                            state.distanceFraction.coerceIn(0f, 1f)
                        } else {
                            1f
                        }
                    },
                containerColor = DeckSurfaceRaised,
                color = DeckPrimary,
            )
        },
    ) {
        val catch = if (catchDrags) {
            Modifier.scrollable(
                state = rememberScrollableState { 0f },
                orientation = Orientation.Vertical,
            )
        } else {
            Modifier
        }
        Box(modifier = Modifier.fillMaxSize().then(catch)) {
            content()
        }
    }
}

/**
 * Stops vertical drags in this area from reaching a pull to refresh above it. Put it on a parent
 * of a control that takes horizontal drags, such as a slider, so the control still gets its own
 * drag first and only the movement it did not use is absorbed.
 */
fun Modifier.pullGestureBlocker(): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false)
        do {
            val event = awaitPointerEvent()
            event.changes.forEach { change ->
                if (change.positionChanged()) change.consume()
            }
        } while (event.changes.any { it.pressed })
    }
}
