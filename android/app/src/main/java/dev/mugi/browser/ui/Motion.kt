package dev.mugi.browser.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.max
import kotlin.math.min

/** Physical spring parameters matching prototype motion.ts (m = 1, k = w^2, c = 2*z*w). */
@Immutable
data class SpringDef(val w: Float, val z: Float) {
    fun spec(quiet: Boolean, threshold: Float = 0.001f): SpringSpec<Float> = spring(
        dampingRatio = if (quiet) 1f else z,
        stiffness = w * w,
        visibilityThreshold = threshold,
    )
}

object Motion {
    val Open = SpringDef(15f, 0.78f)
    val Close = SpringDef(19f, 1f)
    val Move = SpringDef(22f, 0.82f)
    val EdgeOut = SpringDef(24f, 1f)
    val Pop = SpringDef(25f, 0.42f)
    val Tail = SpringDef(11f, 1f)

    val EaseOut = CubicBezierEasing(0f, 0f, 0.58f, 1f)
    val EaseInOut = CubicBezierEasing(0.42f, 0f, 0.58f, 1f)
    val ThrowEase = CubicBezierEasing(0.15f, 0.7f, 0.3f, 1f)
    val InflateEase = CubicBezierEasing(0.3f, 0f, 0.8f, 0.7f)
    val FlyEase = CubicBezierEasing(0.45f, 0f, 0.9f, 0.55f)

    fun fadeSpec(to: Float, from: Float, ms: Int? = null): TweenSpec<Float> {
        val dur = ms ?: if (to > from) 150 else 80
        return tween(durationMillis = dur, easing = EaseOut)
    }
}

val LocalQuietMotion = compositionLocalOf { false }

suspend fun Animatable<Float, *>.goTo(
    target: Float,
    def: SpringDef,
    quiet: Boolean,
    threshold: Float = 0.001f,
) {
    animateTo(target, def.spec(quiet, threshold))
}

suspend fun Animatable<Float, *>.fadeTo(target: Float, ms: Int? = null) {
    animateTo(target, Motion.fadeSpec(target, value, ms))
}

fun mix(a: Float, b: Float, t: Float): Float = a + (b - a) * t

fun clamp(v: Float, lo: Float, hi: Float): Float = min(hi, max(lo, v))

/** Retargetable spring/tween animated float matching Framer Motion's MotionValue semantics. */
@Stable
class SpringFloat(initial: Float, private val scope: CoroutineScope) {
    private val anim = Animatable(initial)
    private var job: Job? = null

    val value: Float get() = anim.value
    val velocity: Float get() = anim.velocity

    fun snap(target: Float) {
        job?.cancel()
        job = scope.launch(start = CoroutineStart.UNDISPATCHED) {
            anim.snapTo(target)
        }
    }

    fun go(
        target: Float,
        def: SpringDef,
        quiet: Boolean,
        delayMs: Long = 0L,
        threshold: Float = 0.001f,
    ) {
        val v = anim.velocity
        job?.cancel()
        job = scope.launch {
            if (delayMs > 0L) delay(delayMs)
            anim.animateTo(target, def.spec(quiet, threshold), initialVelocity = v)
        }
    }

    fun fade(target: Float, ms: Int? = null) {
        job?.cancel()
        job = scope.launch {
            anim.animateTo(target, Motion.fadeSpec(target, anim.value, ms))
        }
    }

    fun tween(
        target: Float,
        durationMs: Int,
        easing: Easing,
        onDone: (() -> Unit)? = null,
    ) {
        job?.cancel()
        job = scope.launch {
            anim.animateTo(target, tween(durationMillis = durationMs, easing = easing))
            onDone?.invoke()
        }
    }

    fun stop() {
        job?.cancel()
        job = null
    }
}

@Composable
fun rememberSpringFloat(initial: Float): SpringFloat {
    val scope = rememberCoroutineScope()
    return remember(scope) { SpringFloat(initial, scope) }
}

@Composable
fun rememberSpringTo(target: Float, def: SpringDef = Motion.Move, threshold: Float = 0.01f): SpringFloat {
    val quiet = LocalQuietMotion.current
    val sf = rememberSpringFloat(target)
    val first = remember { booleanArrayOf(true) }
    LaunchedEffect(target) {
        if (first[0]) {
            first[0] = false
            sf.snap(target)
        } else {
            sf.go(target, def, quiet, threshold = threshold)
        }
    }
    return sf
}


@Immutable
data class OffsetDp(val x: Float, val y: Float)

@Immutable
data class RectDp(val x: Float, val y: Float, val w: Float, val h: Float)

sealed interface TransitionFrom {
    data object Slide : TransitionFrom
    data class Card(val rect: RectDp) : TransitionFrom
}

enum class Gesture {
    TAP, SWITCH, CRUISE, TOSS, PULL, HOLD, SWIPE
}
