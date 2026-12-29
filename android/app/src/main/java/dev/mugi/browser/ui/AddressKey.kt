package dev.mugi.browser.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sign

/** Crossing this horizontal distance (dp) commits back/forward navigation. */
const val ADDRESS_SWIPE_DP = 56f
private const val ADDRESS_DEAD_DP = 8f
private const val REFRESH_DP = 56f

internal fun dockSwipe(dx: Float, dy: Float): Boolean? = when {
    abs(dy) < abs(dx) * 1.5f -> null
    dy <= -18f -> true
    dy >= 60f -> false
    else -> null
}

internal class AddressDrag(private val canReload: Boolean) {
    enum class Mode { TAP, HISTORY, REFRESH, CANCEL }
    var mode = Mode.TAP
        private set
    var progress = 0f
        private set
    val ready get() = progress >= 1f

    fun move(dx: Float, dy: Float) {
        if (mode == Mode.TAP && max(abs(dx), abs(dy)) >= ADDRESS_DEAD_DP) {
            mode = when {
                abs(dx) >= abs(dy) * 1.2f -> Mode.HISTORY
                canReload && -dy >= abs(dx) * 1.2f -> Mode.REFRESH
                else -> Mode.CANCEL
            }
        }
        if (mode == Mode.REFRESH) {
            progress = ((-dy - ADDRESS_DEAD_DP) / (REFRESH_DP - ADDRESS_DEAD_DP)).coerceIn(0f, 1f)
        }
    }
}

/** Rubber-band page follow offset in dp while dragging the address key. */
fun followOf(vDp: Float): Float = sign(vDp) * 72f * (1f - exp(-abs(vDp) / 110f))

/**
 * Tap to edit, swipe horizontally for history, pull up and release to reload.
 * Mirrors AddressKey.tsx physics, target label cross-slide, resistance, and arming.
 */
@Composable
fun AddressKey(
    tabId: Long,
    label: String,
    prev: String?,
    next: String?,
    widthDp: Float,
    toneDark: Boolean,
    swipe: SpringFloat,
    onPressDown: () -> Unit,
    onPressUp: () -> Unit,
    onOpen: () -> Unit,
    onReload: (() -> Unit)?,
    onStep: (Int) -> Unit,
    onArm: (String?) -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val surface = surfacePaletteOf(toneDark)

    var armed by remember { mutableIntStateOf(0) } // 1 = back, -1 = forward

    val latestPrev by rememberUpdatedState(prev)
    val latestNext by rememberUpdatedState(next)
    val latestWidth by rememberUpdatedState(widthDp)
    val latestQuiet by rememberUpdatedState(quiet)
    val latestDown by rememberUpdatedState(onPressDown)
    val latestUp by rememberUpdatedState(onPressUp)
    val latestOpen by rememberUpdatedState(onOpen)
    val latestReload by rememberUpdatedState(onReload)
    val pull = rememberSpringFloat(0f)
    val latestStep by rememberUpdatedState(onStep)
    val latestArm by rememberUpdatedState(onArm)

    fun ok(v: Float): Boolean = when {
        v > 0f -> latestPrev != null
        v < 0f -> latestNext != null
        else -> false
    }

    fun prog(v: Float): Float = if (ok(v)) clamp(abs(v) / ADDRESS_SWIPE_DP, 0f, 1f) else 0f

    fun resist(dxDp: Float): Float {
        val d = sign(dxDp)
        val m = max(0f, abs(dxDp) - ADDRESS_DEAD_DP)
        return if (ok(d)) d * m else d * min(14f, m * 0.18f)
    }

    val bgColor by animateColorAsState(
        targetValue = if (armed != 0) surface.ink else Color.Transparent,
        animationSpec = tween(140),
        label = "addrBg",
    )
    val fgColor by animateColorAsState(
        targetValue = if (armed != 0) surface.paper else surface.ink,
        animationSpec = tween(140),
        label = "addrFg",
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(bgColor)
            .pointerInput(tabId) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    down.consume()
                    latestDown()
                    val startPos = down.position
                    val pointerId = down.id
                    val drag = AddressDrag(latestReload != null)
                    var curArmed = 0

                    fun setArm(a: Int) {
                        if (a == curArmed) return
                        curArmed = a
                        armed = a
                        latestArm(
                            when {
                                a == 1 -> latestPrev
                                a < 0 -> latestNext
                                else -> null
                            }
                        )
                        haptic.performHapticFeedback(
                            if (a != 0) HapticFeedbackType.LongPress else HapticFeedbackType.TextHandleMove
                        )
                    }

                    var stepped = false
                    try {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Main)
                            val change = event.changes.singleOrNull { it.id == pointerId } ?: break
                            if (change.isConsumed || event.changes.size != 1) break
                            change.consume()
                            val delta = (change.position - startPos) / density.density
                            val wasTap = drag.mode == AddressDrag.Mode.TAP
                            drag.move(delta.x, delta.y)
                            if (wasTap && drag.mode != AddressDrag.Mode.TAP) latestUp()
                            when (drag.mode) {
                                AddressDrag.Mode.TAP -> if (!change.pressed) latestOpen()
                                AddressDrag.Mode.HISTORY -> {
                                    val v = resist(delta.x)
                                    swipe.snap(v)
                                    setArm(if (ok(v) && abs(v) >= ADDRESS_SWIPE_DP) sign(v).toInt() else 0)
                                    if (!change.pressed && curArmed != 0) {
                                        stepped = true
                                        latestStep(-curArmed)
                                    }
                                }
                                AddressDrag.Mode.REFRESH -> {
                                    pull.snap(drag.progress)
                                    setArm(if (drag.ready) 2 else 0)
                                    if (!change.pressed && drag.ready) latestReload?.invoke()
                                }
                                AddressDrag.Mode.CANCEL -> Unit
                            }
                            if (!change.pressed) break
                        }
                    } finally {
                        if (drag.mode == AddressDrag.Mode.TAP) latestUp()
                        armed = 0
                        latestArm(null)
                        if (drag.mode == AddressDrag.Mode.HISTORY) {
                            if (stepped) swipe.snap(0f) else swipe.go(0f, Motion.Move, latestQuiet)
                        }
                        if (drag.mode == AddressDrag.Mode.REFRESH) pull.go(0f, Motion.Move, latestQuiet)
                    }
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        val shiftDp = min(latestWidth * 0.55f, 84f)

        // Current label
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 16.dp)
                .graphicsLayer {
                    val v = swipe.value
                    val xDp = if (ok(v)) sign(v) * prog(v) * shiftDp else v
                    translationX = xDp * density.density
                    translationY = -pull.value * 24.dp.toPx()
                    alpha = (1f - min(1f, prog(v) * 2.2f)) * (1f - pull.value * 2f).coerceIn(0f, 1f)
                },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = label,
                color = fgColor,
                fontSize = 16.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        if (onReload != null && pull.value > 0.001f) {
            Row(
                Modifier.graphicsLayer {
                    translationY = (1f - pull.value) * 24.dp.toPx()
                    alpha = (pull.value * 2f).coerceIn(0f, 1f)
                },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(MugiIcons.RotateCw, null, tint = fgColor, modifier = Modifier.size(18.dp)
                    .graphicsLayer { rotationZ = (pull.value - 1f) * 220f })
                Text(
                    text = if (widthDp < 96f) "刷新" else if (armed == 2) "松手刷新" else "上拉刷新",
                    modifier = Modifier.padding(start = 5.dp),
                    color = fgColor, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1,
                )
            }
        }

        // Previous (Back) label
        if (prev != null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 16.dp)
                    .graphicsLayer {
                        val v = swipe.value
                        val pVal = if (v > 0f) prog(v) else 0f
                        translationX = -(1f - pVal) * shiftDp * density.density
                        alpha = if (v > 0f) max(0f, (pVal - 0.4f) / 0.6f) else 0f
                    },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = prev,
                    color = fgColor,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        // Next (Forward) label
        if (next != null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 16.dp)
                    .graphicsLayer {
                        val v = swipe.value
                        val pVal = if (v < 0f) prog(v) else 0f
                        translationX = (1f - pVal) * shiftDp * density.density
                        alpha = if (v < 0f) max(0f, (pVal - 0.4f) / 0.6f) else 0f
                    },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = next,
                    color = fgColor,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** Edge arrow chips that slide in when dragging the address bar to indicate back/forward. */
@Composable
fun SwipeHint(
    swipe: SpringFloat,
    screenWidthDp: Float,
    screenHeightDp: Float,
    canBack: Boolean,
    canFwd: Boolean,
    dark: Boolean,
) {
    val density = LocalDensity.current
    val palette = paletteOf(dark)
    val v = swipe.value
    if (abs(v) < 0.5f) return

    fun p(value: Float): Float {
        val valid = if (value > 0f) canBack else if (value < 0f) canFwd else false
        return if (valid) clamp(abs(value) / ADDRESS_SWIPE_DP, 0f, 1f) else 0f
    }

    val progress = p(v)
    val armed = progress >= 1f
    val bg by animateColorAsState(if (armed) palette.ink else palette.paper, tween(140), label = "hintBg")
    val fg by animateColorAsState(if (armed) palette.paper else palette.ink, tween(140), label = "hintFg")
    val shape = RoundedCornerShape(12.dp)
    val topPx = with(density) { (screenHeightDp / 2f - 22f).dp.toPx() }

    Box(modifier = Modifier.fillMaxSize().zIndex(19f)) {
        if (v > 0f && canBack) {
            val backX = -52f + progress * 68f
            val backO = min(1f, progress * 2f)
            Box(
                modifier = Modifier
                    .graphicsLayer {
                        translationX = backX * density.density
                        translationY = topPx
                        alpha = backO
                    }
                    .size(44.dp)
                    .shadow(8.dp, shape, ambientColor = Color.Black.copy(alpha = 0.2f), spotColor = Color.Black.copy(alpha = 0.28f))
                    .clip(shape)
                    .background(bg),
                contentAlignment = Alignment.Center,
            ) {
                Icon(MugiIcons.ArrowLeft, contentDescription = null, tint = fg, modifier = Modifier.size(20.dp))
            }
        }

        if (v < 0f && canFwd) {
            val fwdX = screenWidthDp + 8f - progress * 68f
            val fwdO = min(1f, progress * 2f)
            Box(
                modifier = Modifier
                    .graphicsLayer {
                        translationX = fwdX * density.density
                        translationY = topPx
                        alpha = fwdO
                    }
                    .size(44.dp)
                    .shadow(8.dp, shape, ambientColor = Color.Black.copy(alpha = 0.2f), spotColor = Color.Black.copy(alpha = 0.28f))
                    .clip(shape)
                    .background(bg),
                contentAlignment = Alignment.Center,
            ) {
                Icon(MugiIcons.ArrowRight, contentDescription = null, tint = fg, modifier = Modifier.size(20.dp))
            }
        }
    }
}
