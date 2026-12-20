package com.rijhan.deck.ui.theme

import android.provider.Settings
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import kotlin.math.PI

/** One motion the app uses. Plain data, so the values can be unit tested. */
sealed interface DeckMotionSpec {
    /** A spring. [stiffness] is derived from the response time in [DeckMotion]. */
    data class Spring(val dampingRatio: Float, val stiffness: Float) : DeckMotionSpec

    data class Tween(val durationMs: Int) : DeckMotionSpec

    /** The end state appears at once. */
    data object Snap : DeckMotionSpec
}

/**
 * The one motion set. Springs are the default for things that move. A flick or throw may use the
 * lightly bouncy spring. Fades and presses use short tweens.
 */
object DeckMotion {
    const val SPRING_RESPONSE_S = 0.35f
    const val CRITICAL_DAMPING = 1f
    const val FLICK_DAMPING = 0.6f
    const val FADE_MS = 160
    const val PRESS_MS = 90

    /** Stiffness of a spring that takes [responseSeconds] for one full period. */
    fun stiffnessForResponse(responseSeconds: Float): Float {
        require(responseSeconds > 0f) { "response must be positive" }
        val omega = 2 * PI / responseSeconds
        return (omega * omega).toFloat()
    }

    /** Default spring for things that move: critically damped, so it never overshoots. */
    val settle: DeckMotionSpec = DeckMotionSpec.Spring(
        dampingRatio = CRITICAL_DAMPING,
        stiffness = stiffnessForResponse(SPRING_RESPONSE_S),
    )

    /** For a flick or throw: the same response, with a little overshoot. */
    val flick: DeckMotionSpec = DeckMotionSpec.Spring(
        dampingRatio = FLICK_DAMPING,
        stiffness = stiffnessForResponse(SPRING_RESPONSE_S),
    )

    val fade: DeckMotionSpec = DeckMotionSpec.Tween(FADE_MS)

    val press: DeckMotionSpec = DeckMotionSpec.Tween(PRESS_MS)

    /** Under reduced motion every motion becomes the end state at once. */
    fun resolve(spec: DeckMotionSpec, reduceMotion: Boolean): DeckMotionSpec =
        if (reduceMotion) DeckMotionSpec.Snap else spec
}

/** The system turns animations off when the animator duration scale is zero. */
fun isReduceMotionScale(animatorDurationScale: Float): Boolean = animatorDurationScale == 0f

/** Compose animation spec for this motion. [DeckMotionSpec.Snap] becomes an instant snap. */
fun <T> DeckMotionSpec.toFiniteSpec(): FiniteAnimationSpec<T> = when (this) {
    is DeckMotionSpec.Spring -> spring(dampingRatio = dampingRatio, stiffness = stiffness)
    is DeckMotionSpec.Tween -> tween(durationMillis = durationMs, easing = FastOutSlowInEasing)
    DeckMotionSpec.Snap -> snap()
}

/** True when the system has animations turned off. */
@Composable
fun rememberDeckReduceMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        isReduceMotionScale(
            Settings.Global.getFloat(
                context.contentResolver,
                Settings.Global.ANIMATOR_DURATION_SCALE,
                1f,
            ),
        )
    }
}
