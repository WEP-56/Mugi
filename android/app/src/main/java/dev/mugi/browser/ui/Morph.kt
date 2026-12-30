package dev.mugi.browser.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

const val KEY_DP = 48f
const val EDGE_DP = 20f
const val GAP_DP = 8f
const val ROW_DP = 48f

/**
 * Coordinates press-open-slide-release selection for Morph panels (space & more).
 * Items inside an open panel register their window bounds and click action.
 */
@Stable
class SlidePickController {
    private data class Target(val rect: Rect, val enabled: Boolean, val onClick: () -> Unit)
    private val targets = mutableMapOf<Any, Target>()
    var hotKey by mutableStateOf<Any?>(null)
        private set

    fun register(key: Any, rect: Rect, enabled: Boolean, onClick: () -> Unit) {
        targets[key] = Target(rect, enabled, onClick)
    }

    fun unregister(key: Any) {
        targets.remove(key)
        if (hotKey == key) hotKey = null
    }

    fun updateHover(windowPos: Offset) {
        val hit = targets.entries.firstOrNull { (_, t) -> t.enabled && t.rect.contains(windowPos) }?.key
        if (hit != hotKey) hotKey = hit
    }

    fun commitAndClear(): Boolean {
        val key = hotKey
        hotKey = null
        val target = key?.let(targets::get)
        return if (target != null && target.enabled) {
            target.onClick()
            true
        } else {
            false
        }
    }

    fun clear() {
        hotKey = null
    }
}

val LocalSlidePick = compositionLocalOf<SlidePickController?> { null }

@Composable
fun Modifier.slidePickItem(
    key: Any,
    enabled: Boolean = true,
    onClick: () -> Unit,
): Modifier {
    val controller = LocalSlidePick.current ?: return this
    val latestClick by rememberUpdatedState(onClick)
    val latestEnabled by rememberUpdatedState(enabled)
    DisposableEffect(controller, key) {
        onDispose { controller.unregister(key) }
    }
    return this.onGloballyPositioned { coords ->
        if (coords.isAttached) {
            controller.register(key, coords.boundsInWindow(), latestEnabled) { latestClick() }
        }
    }
}

/**
 * Modifier for trigger buttons that open on pointer-down and support sliding onto panel items
 * without lifting the finger (matches App.tsx slidePick).
 */
@Composable
fun Modifier.slidePickTrigger(
    controller: SlidePickController,
    isOpen: Boolean,
    onPressDown: () -> Unit,
    onPressUp: () -> Unit,
    onOpen: () -> Unit,
): Modifier {
    val latestIsOpen by rememberUpdatedState(isOpen)
    val latestDown by rememberUpdatedState(onPressDown)
    val latestUp by rememberUpdatedState(onPressUp)
    val latestOpen by rememberUpdatedState(onOpen)
    val density = LocalDensity.current
    var coords by remember { mutableStateOf<LayoutCoordinates?>(null) }

    return this
        .onGloballyPositioned { coords = it }
        .pointerInput(controller) {
            val dragSlopPx = with(density) { 12.dp.toPx() }
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                if (latestIsOpen) return@awaitEachGesture
                down.consume()
                latestDown()
                latestOpen()
                val startPos = down.position
                val pointerId = down.id
                var movedBeyondSlop = false

                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Main)
                    val change = event.changes.firstOrNull { it.id == pointerId } ?: break
                    if (!change.pressed) {
                        change.consume()
                        latestUp()
                        if (movedBeyondSlop) {
                            controller.commitAndClear()
                        } else {
                            controller.clear()
                        }
                        break
                    }
                    val dist = hypot(change.position.x - startPos.x, change.position.y - startPos.y)
                    if (!movedBeyondSlop && dist >= dragSlopPx) {
                        movedBeyondSlop = true
                    }
                    if (movedBeyondSlop) {
                        change.consume()
                        val c = coords
                        if (c != null && c.isAttached) {
                            controller.updateHover(c.localToWindow(change.position))
                        }
                    }
                }
            }
        }
}

/**
 * Morph: A floating key that morphs directly into its own popover panel.
 * Faithfully mirrors Morph.tsx physics, continuous glass transition, and pointer-distance stagger.
 */
@Composable
fun Morph(
    page: androidx.compose.ui.graphics.layer.GraphicsLayer,
    screenWidthDp: Float,
    bottomDp: Float,
    restLeftDp: Float,
    restWidthDp: Float,
    openLeftDp: Float,
    openWidthDp: Float,
    openHeightDp: Float,
    isOpen: Boolean,
    hidden: Boolean,
    toneDark: Boolean,
    homeBottom: (() -> Float)? = null,
    reveal: () -> Float = { 1f },
    hideDelayMs: Long = 0L,
    pointerX: () -> Float,
    trigger: @Composable (onPressDown: () -> Unit, onPressUp: () -> Unit) -> Unit,
    content: @Composable () -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current

    val p = rememberSpringFloat(if (isOpen) 1f else 0f)
    val y = rememberSpringFloat(if (hidden) bottomDp + KEY_DP + 24f else 0f)
    val press = rememberSpringFloat(1f)
    val restO = rememberSpringFloat(if (isOpen) 0f else 1f)
    val openO = rememberSpringFloat(if (isOpen) 1f else 0f)

    val rl = rememberSpringTo(restLeftDp, Motion.Move, threshold = 0.1f)
    val rw = rememberSpringTo(restWidthDp, Motion.Move, threshold = 0.1f)
    val ol = rememberSpringTo(openLeftDp, Motion.Move, threshold = 0.1f)
    val ow = rememberSpringTo(openWidthDp, Motion.Move, threshold = 0.1f)
    val oh = rememberSpringTo(openHeightDp, Motion.Move, threshold = 0.1f)

    var panelVisible by remember { mutableStateOf(isOpen) }
    val firstOpen = remember { booleanArrayOf(true) }
    val firstHidden = remember { booleanArrayOf(true) }

    LaunchedEffect(isOpen) {
        if (firstOpen[0]) {
            firstOpen[0] = false
            return@LaunchedEffect
        }
        p.go(if (isOpen) 1f else 0f, if (isOpen) Motion.Open else Motion.Close, quiet, threshold = 0.001f)
        restO.fade(if (isOpen) 0f else 1f)
        openO.fade(if (isOpen) 1f else 0f)
        press.go(1f, Motion.Move, quiet)
        if (isOpen) panelVisible = true
    }

    LaunchedEffect(isOpen) {
        if (!isOpen) {
            snapshotFlow { p.value }.collect { v ->
                if (v < 0.03f && panelVisible) panelVisible = false
            }
        }
    }

    val latestRestLeft by rememberUpdatedState(restLeftDp)
    val latestRestWidth by rememberUpdatedState(restWidthDp)
    val latestBottom by rememberUpdatedState(bottomDp)
    val latestScreenW by rememberUpdatedState(screenWidthDp)
    val latestHideDelay by rememberUpdatedState(hideDelayMs)

    LaunchedEffect(hidden) {
        if (firstHidden[0]) {
            firstHidden[0] = false
            if (hidden) y.snap(latestBottom + KEY_DP + 24f)
            return@LaunchedEffect
        }
        if (hidden) {
            y.go(latestBottom + KEY_DP + 24f, Motion.EdgeOut, quiet, delayMs = latestHideDelay, threshold = 0.1f)
        } else {
            val dist = abs(latestRestLeft + latestRestWidth / 2f - pointerX())
            val near = 1f - clamp(dist / max(1f, latestScreenW), 0f, 1f)
            val delay = min(dist / 8f, 120f).toLong()
            y.go(
                target = 0f,
                def = SpringDef(mix(23f, 27f, near), mix(0.78f, 0.54f, near)),
                quiet = quiet,
                delayMs = delay,
                threshold = 0.1f,
            )
        }
    }

    val expansion = p.value.coerceIn(0f, 1f)
    val anchor = rememberSpringTo(if (homeBottom != null) 1f else 0f, Motion.Move, .001f)
    val lastHome = remember { mutableStateOf<(() -> Float)?>(null) }
    LaunchedEffect(homeBottom) { if (homeBottom != null) lastHome.value = homeBottom }
    val atTop = anchor.value.coerceIn(0f, 1f) * (1f - expansion)
    fun bottom() = if (atTop == 0f) bottomDp else
        mix(bottomDp, (homeBottom ?: lastHome.value)?.invoke() ?: bottomDp, atTop)
    fun slideDp() = max(y.value, (1f - reveal()) * (bottomDp + KEY_DP + 24f))
    val corner = mix(mix(KEY_DP / 2f, 20f, expansion), 15f, atTop)
    val shape = RoundedCornerShape(corner.dp)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(if (panelVisible) 30f else 20f)
    ) {
        Box(
            modifier = Modifier
                .layout { measurable, constraints ->
                    val t = p.value
                    val leftPx = with(density) { mix(rl.value, ol.value, t).dp.toPx() }
                    val widthPx = with(density) { max(KEY_DP, mix(rw.value, ow.value, t)).dp.toPx() }.roundToInt().coerceAtLeast(1)
                    val heightPx = with(density) { max(KEY_DP, mix(KEY_DP, oh.value, t)).dp.toPx() }.roundToInt().coerceAtLeast(1)
                    val bottomPx = with(density) { bottom().dp.toPx() }
                    val placeable = measurable.measure(Constraints.fixed(widthPx, heightPx))
                    layout(constraints.maxWidth, constraints.maxHeight) {
                        val topPx = constraints.maxHeight - bottomPx - heightPx
                        placeable.place(leftPx.roundToInt(), topPx.roundToInt())
                    }
                }
                .graphicsLayer {
                    translationY = with(density) { (slideDp() * (1f - atTop)).dp.toPx() }
                    alpha = reveal() * (1f - atTop * (y.value / KEY_DP).coerceIn(0f, 1f))
                    val sc = press.value
                    scaleX = sc
                    scaleY = sc
                }
                .shadow(
                    elevation = (if (toneDark) 6.dp else 10.dp) * (1f - atTop),
                    shape = shape,
                    ambientColor = Color.Black.copy(alpha = if (toneDark) 0.36f else 0.18f),
                    spotColor = Color.Black.copy(alpha = if (toneDark) 0.44f else 0.24f),
                )
                .clip(shape)
        ) {
            if (atTop < 1f) {
                KeyGlass(
                    page, toneDark, corner, expansion,
                    leftDp = { mix(rl.value, ol.value, p.value) },
                    bottomDp = { bottom() - slideDp() },
                )
            }
            if (atTop > 0f) {
                val fill = if (toneDark) Color(0xff2b2b2e) else Color(0xffefeff0)
                Box(Modifier.fillMaxSize().background(fill.copy(alpha = atTop)))
            }
            // Trigger layer stays mounted so press-drag slidePick gesture is never interrupted.
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer { alpha = restO.value }
            ) {
                trigger(
                    { press.go(0.92f, Motion.Move, quiet) },
                    { press.go(1f, Motion.Move, quiet) },
                )
            }

            // Panel content layer: fixed at openWidth x openHeight anchored to bottom-left
            // so content never reflows during the morph spring.
            if (panelVisible || isOpen || openO.value > 0.01f) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .size(openWidthDp.dp, openHeightDp.dp)
                        .graphicsLayer { alpha = openO.value }
                        .then(
                            if (isOpen) Modifier.pointerInput(Unit) {
                                // Prevent taps on empty panel padding from leaking to trigger
                                awaitEachGesture {
                                    awaitFirstDown(requireUnconsumed = false)
                                }
                            } else Modifier
                        )
                ) {
                    content()
                }
            }
        }
    }
}
