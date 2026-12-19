package com.rijhan.deck.ui.pages.usage

import android.content.Context
import android.provider.Settings
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import com.rijhan.deck.R
import com.rijhan.deck.ui.components.DeckButtonTone
import com.rijhan.deck.ui.components.DeckIconButton

private const val RefreshSpinMs = 600

/**
 * Refresh icon for the usage page. It is disabled while [waitSeconds] is above zero, and its
 * accessible name says how long the wait is. Each tap turns the icon once, unless the system
 * animator duration scale is zero.
 */
@Composable
internal fun RefreshIconButton(
    label: String,
    waitSeconds: Int,
    available: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    compact: Boolean = false,
) {
    val context = LocalContext.current
    var turns by remember { mutableFloatStateOf(0f) }
    val angle by animateFloatAsState(
        targetValue = turns * 360f,
        animationSpec = tween(durationMillis = RefreshSpinMs, easing = FastOutSlowInEasing),
        label = "refreshSpin",
    )
    val locked = waitSeconds > 0
    DeckIconButton(
        icon = painterResource(R.drawable.ic_refresh),
        contentDescription = UsageFormat.refreshDescription(waitSeconds, action = label),
        onClick = {
            if (animatorsEnabled(context)) turns += 1f
            onClick()
        },
        modifier = modifier,
        enabled = available && !locked,
        tone = DeckButtonTone.Accent,
        compact = compact,
        stateDescription = if (locked) "Locked" else null,
        iconModifier = Modifier.rotate(angle),
    )
}

private fun animatorsEnabled(context: Context): Boolean =
    Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) != 0f
