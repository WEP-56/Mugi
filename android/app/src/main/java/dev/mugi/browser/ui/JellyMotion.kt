package dev.mugi.browser.ui

import android.graphics.Path
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import dev.mugi.browser.contract.PageLoad
import dev.mugi.browser.contract.Tab
import kotlinx.coroutines.delay
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

// Only the outline turns. The label stays upright and touch coordinates never move.
class JellyMotion {
    val morph = Animatable(0f) // 0 squircle, 1 diamond, 2 flower
    val phase = Animatable(0f)
    val squash = Animatable(0f)
    val shake = Animatable(0f)

    private val samples = 96
    private val angles = FloatArray(samples) { (it * 2 * PI / samples).toFloat() }
    private val x = FloatArray(samples) { cos(angles[it]) }
    private val y = FloatArray(samples) { sin(angles[it]) }
    private val square = FloatArray(samples) {
        val xx = x[it] * x[it]
        val yy = y[it] * y[it]
        1f / sqrt(sqrt(xx * xx + yy * yy))
    }
    private val diamond = FloatArray(samples) { 1.025f + .12f * cos(angles[it] * 4) }

    fun outline(path: Path, cx: Float, cy: Float, radius: Float, circle: Float, impact: Float) {
        val t = morph.value
        val spin = phase.value * 2f * PI.toFloat()
        val flatten = (squash.value * .15f + impact * .09f) * (1f - circle)
        val ripple = shake.value * .095f + impact * .055f
        for (i in angles.indices) {
            var length = mix(square[i], diamond[i], t.coerceAtMost(1f))
            if (t > 1f) length = mix(length, 1.025f - .108f * cos(angles[i] * 6 - spin), t - 1f)
            length -= ripple * cos(angles[i] * 4)
            val r = radius * mix(length, 1f, circle)
            val px = cx + x[i] * r * (1f + flatten)
            val py = cy + y[i] * r * (1f - flatten)
            if (i == 0) path.moveTo(px, py) else path.lineTo(px, py)
        }
        path.close()
    }
}

@Composable
fun rememberJellyMotion(tab: Tab, quiet: Boolean): JellyMotion {
    val motion = remember(tab.id) { JellyMotion() }
    LaunchedEffect(motion, tab.revision, tab.load, quiet) {
        with(motion) {
            shake.snapTo(0f)
            squash.snapTo(0f)
            val wasLoading = morph.value > 0f
            if (tab.load == PageLoad.LOADING) {
                phase.snapTo(0f)
                morph.animateTo(1f, tween(170))
                delay(75)
                morph.animateTo(2f, tween(210))
                if (!quiet) {
                    while (true) {
                        phase.animateTo(1f, tween(920, easing = LinearEasing))
                        phase.snapTo(0f)
                    }
                }
                return@LaunchedEffect
            }
            if (!wasLoading) return@LaunchedEffect
            morph.animateTo(0f, tween(135))
            when (tab.load) {
                PageLoad.COMPLETE -> {
                    squash.animateTo(1f, tween(95))
                    squash.animateTo(0f, Motion.Pop.spec(quiet))
                }
                PageLoad.FAILED -> {
                    shake.animateTo(1f, tween(65))
                    if (!quiet) {
                        repeat(2) {
                            shake.animateTo(-.75f, tween(76))
                            shake.animateTo(.75f, tween(76))
                        }
                    }
                    shake.animateTo(0f, tween(110))
                }
                else -> Unit
            }
        }
    }
    return motion
}
