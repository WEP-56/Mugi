package dev.mugi.browser.ui

import android.graphics.Paint
import android.graphics.Path
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.FloatState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.ViewConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.Tab
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sign
import kotlin.math.sin

private const val CARD_W = 140f
private const val CARD_H = 202f
private const val DEAD_DP = 14f
private const val LIFT_DEAD_DP = 44f
private const val THROW_DP = 58f
private const val PULL_DP = 44f
private const val HOLD_MS = 460L
private const val EDGE_DP_ZONE = 46f

internal fun tossArmed(dy: Float) = -dy >= LIFT_DEAD_DP + THROW_DP

internal fun startsSwitch(travel: Float, dy: Float) =
    (travel > 7f && travel > abs(dy) * 0.7f) || (dy < -9f && -dy > abs(travel))

private fun fitOf(screenW: Float): Float = min(1f, screenW / 400f)

private fun cardOffsetDp(d: Float, screenW: Float): Float =
    fitOf(screenW) * sign(d) * (min(abs(d), 1f) * 134f + max(abs(d) - 1f, 0f) * 116f)

private fun cardScaleAt(d: Float, screenW: Float): Float =
    fitOf(screenW) * (1f - 0.27f * min(abs(d), 1f))

@Stable
class MagicKeyHandle {
    internal var swallowImpl: ((OffsetDp, () -> Unit) -> Unit)? = null
    internal var popImpl: (() -> Unit)? = null

    fun swallow(from: OffsetDp, done: () -> Unit) {
        val fn = swallowImpl
        if (fn != null) fn(from, done) else done()
    }

    fun pop() {
        popImpl?.invoke()
    }
}

private data class FlyingCard(val tab: Tab, val xDp: Float, val yDp: Float, val scale: Float)

private class MagicGestureState {
    var down = false
    var mode = "" // "" | "switch" | "pull"
    var tx = 0f
    var ty = 0f
    var idx = 0
    var list: List<Tab> = emptyList()
    var pending: MutableList<Long> = mutableListOf()
    var origin: Long = -1L
    var liftTo = 0f
    var focusTo = 0f
    var cruise = 0f
    var armed = false
    var moved = false
    var holdFired = false
    var edge = 0f
    var cruised = false
    var holdJob: Job? = null
    var loopJob: Job? = null
    var tapJob: Job? = null
}

@Composable
private fun SwitcherCard(
    tab: Tab,
    index: Int,
    focus: FloatState,
    lift: FloatState,
    screenW: Float,
    cardY: Float,
    dir: Int,
    selected: Boolean,
    content: BrowserContent,
) {
    val density = LocalDensity.current
    val slot = rememberSpringTo(index.toFloat(), Motion.Move, threshold = 0.005f)
    val shape = RoundedCornerShape(11.dp)

    Column(
        modifier = Modifier
            .width(CARD_W.dp)
            .zIndex(if (selected) 2f else 1f)
            .graphicsLayer {
                val f = focus.value
                val s = slot.value
                val d = s - f
                val liftVal = if (selected) lift.value else 0f
                val xDp = screenW / 2f - CARD_W / 2f + dir * cardOffsetDp(d, screenW)
                val topDp = cardY - 8f * min(abs(d), 1f) - liftVal
                val sc = cardScaleAt(d, screenW)
                transformOrigin = TransformOrigin(0.5f, 1f)
                translationX = xDp * density.density
                translationY = topDp * density.density
                scaleX = sc
                scaleY = sc
            },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(CARD_H.dp)
                .shadow(
                    elevation = 12.dp,
                    shape = shape,
                    ambientColor = Color.Black.copy(alpha = 0.30f),
                    spotColor = Color.Black.copy(alpha = 0.35f),
                )
                .clip(shape),
        ) {
            content.Thumbnail(tab, Modifier.fillMaxSize())
        }
        Text(
            text = tab.page.label,
            color = Color.White,
            fontSize = 13.sp,
            lineHeight = 18.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
        )
    }
}

@Composable
private fun GhostCard(
    card: FlyingCard,
    screenH: Float,
    dir: Int,
    content: BrowserContent,
    onDone: () -> Unit,
) {
    val density = LocalDensity.current
    val yAnim = remember { Animatable(card.yDp) }
    val rotAnim = remember { Animatable(0f) }
    val alphaAnim = remember { Animatable(1f) }
    val latestDone by rememberUpdatedState(onDone)

    LaunchedEffect(card) {
        launch { yAnim.animateTo(card.yDp - screenH * 0.55f, tween(420, easing = Motion.ThrowEase)) }
        launch { rotAnim.animateTo(dir * 7f, tween(420)) }
        launch {
            delay(100)
            alphaAnim.animateTo(0f, tween(240))
        }
        delay(430)
        latestDone()
    }

    val shape = RoundedCornerShape(11.dp)
    Box(
        modifier = Modifier
            .width(CARD_W.dp)
            .height(CARD_H.dp)
            .zIndex(3f)
            .graphicsLayer {
                transformOrigin = TransformOrigin(0.5f, 1f)
                translationX = card.xDp * density.density
                translationY = yAnim.value * density.density
                scaleX = card.scale
                scaleY = card.scale
                rotationZ = rotAnim.value
                alpha = alphaAnim.value
            }
            .shadow(
                elevation = 12.dp,
                shape = shape,
                ambientColor = Color.Black.copy(alpha = 0.28f),
                spotColor = Color.Black.copy(alpha = 0.32f),
            )
            .clip(shape),
    ) {
        content.Thumbnail(card.tab, Modifier.fillMaxSize())
    }
}

/**
 * The Jelly Magic Key: liquid-neck physics, continuous gestures (tap, horizontal drag switch,
 * variable-speed edge cruise, release-to-close upward throw, downward pull-to-new with undo,
 * hold-to-inflate into Tab Manager, optional double-tap restore, left-hand mirror, quiet mode).
 */
@Composable
fun MagicKey(
    handle: MagicKeyHandle,
    screenWidthDp: Float,
    screenHeightDp: Float,
    bottomDp: Float,
    tabs: List<Tab>,
    spaceId: Long,
    toneDark: Boolean,
    dock: SpringFloat,
    dir: Int, // -1 = right-hand (drag left), +1 = left-hand (drag right)
    disabled: Boolean,
    hidden: Boolean,
    canRestore: Boolean,
    doubleTap: Boolean,
    pullNew: Boolean,
    cruise: Boolean,
    content: BrowserContent,
    onOpenChange: (Boolean) -> Unit,
    onCommit: (close: Set<Long>, pick: Long?, from: TransitionFrom) -> Unit,
    onNew: () -> Unit,
    onRestore: () -> Unit,
    onManager: () -> Unit,
    onGesture: (Gesture) -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()

    val cx = if (dir < 0) screenWidthDp - EDGE_DP - KEY_DP / 2f else EDGE_DP + KEY_DP / 2f
    val cy = screenHeightDp - bottomDp - KEY_DP / 2f
    // Hand switch: head travels faster than tail, stretching the jelly across the screen.
    val headX = rememberSpringTo(cx, Motion.Open, threshold = 0.1f)
    val tailX = rememberSpringTo(cx, Motion.Tail, threshold = 0.1f)
    val cardY = cy - 27f - 14f - 26f - CARD_H
    val maxTravel = (screenWidthDp - EDGE_DP - KEY_DP / 2f - 38f).coerceAtLeast(120f)

    val hx = rememberSpringFloat(0f)
    val hy = rememberSpringFloat(0f)
    val on = rememberSpringFloat(0f)
    val press = rememberSpringFloat(1f)
    val charge = rememberSpringFloat(0f)
    val tossCue = rememberSpringFloat(0f)
    val impact = rememberSpringFloat(0f)
    var holding by remember { mutableStateOf(false) }
    var closing by remember { mutableStateOf(false) }
    val dotP = rememberSpringFloat(0f)
    val pose = remember(dock, dir) {
        derivedStateOf { JellyPose(dock.value, max(on.value, charge.value).coerceIn(0f, 1f), dir) }
    }
    val focus = remember { mutableFloatStateOf(0f) }
    val lift = remember { mutableFloatStateOf(0f) }
    val show = rememberSpringFloat(0f)
    val rise = rememberSpringFloat(48f)

    var list by remember { mutableStateOf<List<Tab>>(emptyList()) }
    var ghosts by remember { mutableStateOf<List<FlyingCard>>(emptyList()) }
    var open by remember { mutableStateOf(false) }
    var idx by remember { mutableIntStateOf(0) }
    var gone by remember { mutableIntStateOf(0) }
    var plus by remember { mutableStateOf(false) }

    val g = remember { MagicGestureState() }
    val flyFrom = remember { arrayOf(OffsetDp(0f, 0f)) }
    val flyArc = remember { booleanArrayOf(false) }
    val fed = remember { booleanArrayOf(false) }
    val calm = remember { booleanArrayOf(false) }

    val latestTabs by rememberUpdatedState(tabs)
    val latestQuiet by rememberUpdatedState(quiet)
    val latestDir by rememberUpdatedState(dir)
    val latestDisabled by rememberUpdatedState(disabled)
    val latestHidden by rememberUpdatedState(hidden)
    val latestCanRestore by rememberUpdatedState(canRestore)
    val latestDoubleTap by rememberUpdatedState(doubleTap)
    val latestPullNew by rememberUpdatedState(pullNew)
    val latestCruise by rememberUpdatedState(cruise)
    val latestScreenW by rememberUpdatedState(screenWidthDp)
    val latestScreenH by rememberUpdatedState(screenHeightDp)
    val latestCardY by rememberUpdatedState(cardY)
    val latestCy by rememberUpdatedState(cy)
    val latestMaxTravel by rememberUpdatedState(maxTravel)
    val latestOnOpenChange by rememberUpdatedState(onOpenChange)
    val latestOnCommit by rememberUpdatedState(onCommit)
    val latestOnNew by rememberUpdatedState(onNew)
    val latestOnRestore by rememberUpdatedState(onRestore)
    val latestOnManager by rememberUpdatedState(onManager)
    val latestOnGesture by rememberUpdatedState(onGesture)

    fun pulse(to: Float) {
        impact.snap(if (to > 1f) 1f else -.65f)
        impact.go(0f, Motion.Pop, latestQuiet)
        press.snap(to)
        press.go(1f, Motion.Pop, latestQuiet)
    }

    fun fly(from: OffsetDp, arc: Boolean, durationMs: Int, done: () -> Unit) {
        flyFrom[0] = from
        flyArc[0] = arc
        dotP.snap(0.001f)
        dotP.tween(1f, durationMs, Motion.FlyEase) {
            dotP.snap(0f)
            done()
        }
    }

    DisposableEffect(handle) {
        handle.swallowImpl = { from, done ->
            fed[0] = true
            fly(from, arc = true, durationMs = 440, done = done)
        }
        handle.popImpl = { pulse(1.14f) }
        onDispose {
            handle.swallowImpl = null
            handle.popImpl = null
            g.holdJob?.cancel()
            g.loopJob?.cancel()
            g.tapJob?.cancel()
        }
    }

    // Organic reaction when tab count changes in the same space
    val prevCountAndSpace = remember { longArrayOf(tabs.size.toLong(), spaceId) }
    LaunchedEffect(tabs.size, spaceId) {
        val prevN = prevCountAndSpace[0].toInt()
        val prevSpace = prevCountAndSpace[1]
        val d = tabs.size - prevN
        val same = prevSpace == spaceId
        prevCountAndSpace[0] = tabs.size.toLong()
        prevCountAndSpace[1] = spaceId
        val skip = calm[0]
        calm[0] = false
        if (d == 0 || !same || skip) {
            fed[0] = false
            return@LaunchedEffect
        }
        if (d < 0) {
            pulse(0.84f)
        } else if (fed[0]) {
            fed[0] = false
            pulse(1.2f)
        } else {
            fly(
                from = OffsetDp(headX.value + latestDir * 20f, latestCy - 60f),
                arc = false,
                durationMs = 240,
            ) {
                pulse(1.2f)
            }
        }
    }

    fun pitchOf(n: Int): Float {
        val mt = latestMaxTravel
        return if (latestCruise) {
            clamp((mt - EDGE_DP_ZONE - DEAD_DP) / max(1, n - 1), 58f, 76f)
        } else {
            clamp((mt - DEAD_DP) / max(1, n - 1), 12f, 76f)
        }
    }

    fun selectIdx(i: Int) {
        if (i == g.idx) return
        g.idx = i
        idx = i
        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
    }

    fun clearTimers() {
        g.holdJob?.cancel()
        g.holdJob = null
        g.loopJob?.cancel()
        g.loopJob = null
    }

    fun toss() {
        val t = g.list.getOrNull(g.idx) ?: return
        val w = latestScreenW
        val d = g.idx - focus.value
        val k = cardScaleAt(d, w)
        val flying = FlyingCard(
            tab = t,
            xDp = w / 2f - CARD_W / 2f + latestDir * cardOffsetDp(d, w),
            yDp = latestCardY - lift.value - 8f * min(abs(d), 1f),
            scale = k,
        )
        ghosts = ghosts + flying
        g.pending.add(t.id)
        g.list = g.list.filterNot { it.id == t.id }
        g.idx = max(0, min(g.idx, g.list.size - 1))
        g.liftTo = 0f
        lift.floatValue = 0f
        closing = false
        tossCue.go(0f, Motion.Pop, latestQuiet)
        list = g.list
        idx = g.idx
        gone = g.pending.size
        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        pulse(0.84f)
    }

    fun updateSwitch(dt: Float) {
        val n = g.list.size
        val travel = latestDir * g.tx
        val up = max(0f, -g.ty - LIFT_DEAD_DP)
        val lt = if (n > 0) up else 0f
        if (lt != g.liftTo) {
            g.liftTo = lt
            tossCue.snap((lt / THROW_DP).coerceAtMost(1f))
            closing = tossArmed(g.ty)
            lift.floatValue = lt
        }
        if (up > 8f) return // Lock selection while lifting card

        val pitch = pitchOf(n)
        if (latestCruise && dt > 0f) {
            val mt = latestMaxTravel
            val far = clamp((travel - (mt - EDGE_DP_ZONE)) / EDGE_DP_ZONE, 0f, 1f)
            if (far > 0f) {
                g.edge += dt
                if (g.edge > 0.3f) g.cruised = true
            }
            val near = clamp(1f - travel / 40f, 0f, 1f)
            val v = when {
                far > 0f -> 1.2f + far * far * 11f
                near > 0f -> -(2f + near * 9f)
                else -> 0f
            }
            val most = max(0f, n - 1f - (mt - DEAD_DP) / pitch)
            g.cruise = clamp(g.cruise + v * dt, 0f, most)
        }
        val f = clamp((travel - DEAD_DP) / pitch + 0.5f + g.cruise, 0f, max(0f, (n - 1).toFloat()))
        if (abs(f - g.idx) > 0.54f) selectIdx(f.roundToInt())
        // Continuous tracking with a soft detent at each card center.
        val ft = f - 0.065f * kotlin.math.sin(f * 2f * kotlin.math.PI.toFloat())
        if (abs(ft - g.focusTo) > 0.002f) {
            g.focusTo = ft
            focus.floatValue = ft
        }
    }

    fun beginSwitch() {
        val all = latestTabs
        g.mode = "switch"
        g.idx = 0
        g.list = all
        g.pending = mutableListOf()
        g.origin = all.firstOrNull()?.id ?: -1L
        g.liftTo = 0f
        g.focusTo = 0f
        g.cruise = 0f
        g.edge = 0f
        g.cruised = false

        list = all
        ghosts = emptyList()
        idx = 0
        gone = 0
        open = true
        latestOnOpenChange(true)
        focus.floatValue = 0f
        lift.floatValue = 0f
        on.go(1f, Motion.Open, latestQuiet)
        show.fade(1f, ms = 75)
        if (show.value < 0.05f) rise.snap(16f)
        rise.go(0f, Motion.Open, latestQuiet, threshold = 0.1f)
        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)

        g.loopJob?.cancel()
        g.loopJob = scope.launch {
            var lastNs = 0L
            while (g.mode == "switch" && g.down) {
                withFrameNanos { nowNs ->
                    val dt = if (lastNs == 0L) 0f else min(0.05f, (nowNs - lastNs) / 1_000_000_000f)
                    lastNs = nowNs
                    updateSwitch(dt)
                }
            }
        }
    }

    fun finish(pickIndex: Int?, cancelled: Boolean) {
        clearTimers()
        if (g.mode == "switch") {
            if (!cancelled) {
                val target = pickIndex?.let { g.list.getOrNull(it) }
                val lostHome = g.origin in g.pending
                var pick: Long? = null
                var transFrom: TransitionFrom = TransitionFrom.Slide
                if (target != null && (pickIndex!! > 0 || lostHome)) {
                    val w = latestScreenW
                    val d = pickIndex - focus.value
                    val k = cardScaleAt(d, w)
                    val cw = CARD_W * k
                    val ch = CARD_H * k
                    val base = latestCardY + rise.value - lift.value - 8f * min(abs(d), 1f)
                    pick = target.id
                    transFrom = TransitionFrom.Card(
                        RectDp(
                            x = w / 2f + latestDir * cardOffsetDp(d, w) - cw / 2f,
                            y = base + (CARD_H + 26f) * (1f - k),
                            w = cw,
                            h = ch,
                        )
                    )
                }
                val pendingSet = g.pending.toSet()
                if (pendingSet.isNotEmpty()) {
                    calm[0] = true
                    scope.launch {
                        delay(120)
                        calm[0] = false
                    }
                }
                if (pendingSet.isNotEmpty() || pick != null) {
                    latestOnCommit(pendingSet, pick, transFrom)
                }
                if (pendingSet.isNotEmpty()) latestOnGesture(Gesture.TOSS)
                if (g.cruised) latestOnGesture(Gesture.CRUISE)
                if (pick != null) latestOnGesture(Gesture.SWITCH)
            }
            open = false
            gone = 0
            latestOnOpenChange(false)
            show.fade(0f)
            rise.go(48f, Motion.Close, latestQuiet, threshold = 0.1f)
        }
        g.down = false
        g.mode = ""
        g.pending = mutableListOf()
        g.armed = false
        g.cruise = 0f
        g.edge = 0f
        g.cruised = false
        g.moved = false
        plus = false
        holding = false
        closing = false
        tossCue.go(0f, Motion.Move, latestQuiet)
        press.go(1f, Motion.Move, latestQuiet)
        hx.go(0f, Motion.Move, latestQuiet, threshold = 0.1f)
        hy.go(0f, Motion.Move, latestQuiet, threshold = 0.1f)
        on.go(0f, Motion.Close, latestQuiet)
        charge.go(0f, Motion.Move, latestQuiet)
    }

    fun fireSingleTap() {
        val curTabs = latestTabs
        if (curTabs.size > 1) {
            latestOnCommit(emptySet(), curTabs[1].id, TransitionFrom.Slide)
        } else {
            latestOnNew()
        }
        latestOnGesture(Gesture.TAP)
    }

    fun handleTap() {
        if (!latestDoubleTap || !latestCanRestore) {
            fireSingleTap()
            return
        }
        val existing = g.tapJob
        if (existing != null && existing.isActive) {
            existing.cancel()
            g.tapJob = null
            fed[0] = true
            latestOnRestore()
            return
        }
        g.tapJob = scope.launch {
            delay(240)
            g.tapJob = null
            fireSingleTap()
        }
    }

    val count = max(0, tabs.size - gone)
    val prevSeen = remember { intArrayOf(count) }
    val rollUp = plus || count >= prevSeen[0]
    LaunchedEffect(count) { prevSeen[0] = count }
    val asPlus = plus || count <= 1

    val keyColor = if (toneDark) Color.White else Color(0xFF0B0B0B)
    val onKeyColor = if (toneDark) Color(0xFF0B0B0B) else Color.White

    // Reusable native Paint & Paths for zero-allocation liquid rendering with clean drop shadow
    val jellyPaint = remember {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
        }
    }
    val headPath = remember { Path() }
    val stubPath = remember { Path() }
    val neckPath = remember { Path() }
    val dotPath = remember { Path() }
    val unionPath = remember { Path() }
    val motion = rememberJellyMotion(tabs.first(), quiet)

    if (hidden) return

    Box(modifier = Modifier.fillMaxSize().zIndex(22f)) {
        // Card Switcher Strip
        if (open || show.value > 0.01f || ghosts.isNotEmpty()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        alpha = show.value
                        translationY = rise.value * density.density
                    }
            ) {
                val radius = (screenWidthDp / (232f * fitOf(screenWidthDp))).toInt() + 2
                for (i in max(0, idx - radius)..min(list.lastIndex, idx + radius)) {
                    val tab = list[i]
                    key(tab.id) {
                        SwitcherCard(
                            tab = tab,
                            index = i,
                            focus = focus,
                            lift = lift,
                            screenW = screenWidthDp,
                            cardY = cardY,
                            dir = dir,
                            selected = i == idx,
                            content = content,
                        )
                    }
                }
                ghosts.forEach { flying ->
                    key(flying.tab.id) {
                        GhostCard(
                            card = flying,
                            screenH = screenHeightDp,
                            dir = dir,
                            content = content,
                            onDone = { ghosts = ghosts.filterNot { it === flying } },
                        )
                    }
                }
            }
        }

        // Liquid Jelly Canvas (stub + tangent cubic-bezier neck + head + flying dot)
        Canvas(modifier = Modifier.fillMaxSize()) {
            val d = density.density
            val up = tossCue.value.coerceIn(0f, 1f)
            val down = charge.value.coerceIn(0f, 1f)
            val vertical = max(up, down)
            val key = pose.value
            val X = headX.value + key.dx + hx.value + motion.shake.value * 3f
            val Y = cy + key.dy + hy.value - up * 22f
            val TX = tailX.value + key.dx
            val TY = cy + key.dy
            val dx = X - TX
            val dy = Y - TY
            val L = hypot(dx, dy)
            val pr = press.value
            val stretch = clamp(max(max(L / 56f, on.value), vertical), 0f, 1f)
            val r = mix(key.radius, mix(25f, 20f, vertical), stretch) * pr
            val s = mix(0f, mix(10f, 5.5f, vertical), (L / 28f).coerceIn(0f, 1f))

            headPath.reset()
            motion.outline(headPath, X * d, Y * d, r * d, max(key.small, stretch), impact.value)
            unionPath.set(headPath)
            if (L >= 16f) {
                stubPath.reset()
                stubPath.addCircle(TX * d, TY * d, s * d, Path.Direction.CW)
                unionPath.op(stubPath, Path.Op.UNION)
                val a = 0.93f
                val px = r * cos(a)
                val py = r * sin(a)
                val n = mix(2.1f + 10f * exp(-L / 50f), 2.35f, vertical)
                val mid = max(px, L * 0.64f)
                val span = mid - px
                val ex = L - s * 0.55f
                val ey = s * 0.86f
                val ux = -dx / L
                val uy = -dy / L
                val c1 = min(span * 0.32f, r * .72f)
                val tail = max(0f, ex - mid)
                val tailControl = ex - min(tail * .25f, s)
                val sinA = sin(a)
                val cosA = cos(a)

                fun ptX(lx: Float, ly: Float): Float = (X + lx * ux - ly * uy) * d
                fun ptY(lx: Float, ly: Float): Float = (Y + lx * uy + ly * ux) * d

                neckPath.reset()
                neckPath.moveTo(ptX(px, -py), ptY(px, -py))
                neckPath.cubicTo(
                    ptX(px + sinA * c1, -py + cosA * c1), ptY(px + sinA * c1, -py + cosA * c1),
                    ptX(mid - span * 0.5f, -n), ptY(mid - span * 0.5f, -n),
                    ptX(mid, -n), ptY(mid, -n),
                )
                neckPath.cubicTo(
                    ptX(mid + tail * 0.6f, -n), ptY(mid + tail * 0.6f, -n),
                    ptX(tailControl, -n - 1f), ptY(tailControl, -n - 1f),
                    ptX(ex, -ey), ptY(ex, -ey),
                )
                neckPath.lineTo(ptX(ex, ey), ptY(ex, ey))
                neckPath.cubicTo(
                    ptX(tailControl, n + 1f), ptY(tailControl, n + 1f),
                    ptX(mid + tail * 0.6f, n), ptY(mid + tail * 0.6f, n),
                    ptX(mid, n), ptY(mid, n),
                )
                neckPath.cubicTo(
                    ptX(mid - span * 0.5f, n), ptY(mid - span * 0.5f, n),
                    ptX(px + sinA * c1, py - cosA * c1), ptY(px + sinA * c1, py - cosA * c1),
                    ptX(px, py), ptY(px, py),
                )
                neckPath.close()
                unionPath.op(neckPath, Path.Op.UNION)
            }

            val pDot = dotP.value
            if (pDot > 0f && pDot < 1f) {
                val f = flyFrom[0]
                val dotX = mix(f.x, X, pDot)
                val dotY = mix(f.y, Y, if (flyArc[0]) pDot * pDot else pDot)
                val dotR = 7f * (1f - 0.5f * clamp((pDot - 0.8f) / 0.2f, 0f, 1f))
                dotPath.reset()
                dotPath.addCircle(dotX * d, dotY * d, dotR * d, Path.Direction.CW)
                unionPath.op(dotPath, Path.Op.UNION)
            }

            jellyPaint.color = keyColor.copy(alpha = 1f - 0.36f * key.edge).toArgb()
            jellyPaint.setShadowLayer(
                10f * d,
                0f,
                5f * d,
                Color.Black.copy(alpha = 0.22f).toArgb(),
            )
            drawIntoCanvas { canvas ->
                canvas.nativeCanvas.drawPath(unionPath, jellyPaint)
            }
        }

        // Rolling Tab Count / Plus Icon inside Jelly Head
        Box(
            modifier = Modifier
                .size(48.dp)
                .graphicsLayer {
                    val d = density.density
                    val key = pose.value
                    val X = headX.value + key.dx + hx.value + motion.shake.value * 3f
                    val Y = cy + key.dy + hy.value - 22f * tossCue.value.coerceIn(0f, 1f)
                    val dx = X - tailX.value - key.dx
                    val dy = Y - cy - key.dy
                    val L = hypot(dx, dy)
                    val c = charge.value
                    val pr = press.value
                    val stretch = clamp(max(L / 56f, on.value), 0f, 1f)
                    val round = clamp(max(max(stretch, c), (pr - 1f) / 0.28f), 0f, 1f)
                    val k = key.small * (1f - round)
                    val sc = mix(1f, 1.10f, stretch) * pr.coerceAtMost(1.15f)
                    translationX = (X - 24f) * d
                    translationY = (Y - 24f) * d
                    scaleX = sc
                    scaleY = sc
                    alpha = clamp(1f - k * 1.6f, 0f, 1f)
                },
            contentAlignment = Alignment.Center,
        ) {
            val displayKey = when {
                holding -> "grid"
                closing -> "close"
                asPlus -> "+"
                else -> count.toString()
            }
            AnimatedContent(
                targetState = displayKey,
                transitionSpec = {
                    val dy = with(density) { 18.dp.roundToPx() }
                    val slideSpec = spring<IntOffset>(
                        dampingRatio = if (quiet) 1f else Motion.Move.z,
                        stiffness = Motion.Move.w * Motion.Move.w,
                    )
                    val enterSlide = slideInVertically(
                        animationSpec = slideSpec,
                        initialOffsetY = { if (rollUp) dy else -dy },
                    ) + fadeIn(tween(150))
                    val exitSlide = slideOutVertically(
                        animationSpec = slideSpec,
                        targetOffsetY = { if (rollUp) -dy else dy },
                    ) + fadeOut(tween(80))
                    enterSlide togetherWith exitSlide
                },
                label = "jellyCount",
            ) { keyStr ->
                if (keyStr == "grid") {
                    Canvas(Modifier.size(24.dp)) {
                        val side = size.width * .4f
                        for (row in 0..1) for (col in 0..1) {
                            drawRoundRect(onKeyColor,
                                topLeft = androidx.compose.ui.geometry.Offset(col * side * 1.5f, row * side * 1.5f),
                                size = androidx.compose.ui.geometry.Size(side, side),
                                cornerRadius = androidx.compose.ui.geometry.CornerRadius(side * .32f))
                        }
                    }
                } else if (keyStr == "+" || keyStr == "close") {
                    Icon(
                        imageVector = MugiIcons.PlusBold,
                        contentDescription = null,
                        tint = onKeyColor,
                        modifier = Modifier.size(22.dp).graphicsLayer { rotationZ = if (keyStr == "close") 45f else 0f },
                    )
                } else {
                    Text(
                        text = keyStr,
                        color = onKeyColor,
                        fontSize = if (keyStr.length > 2) 16.sp else 20.sp,
                        fontWeight = FontWeight.Bold,
                        style = TextStyle(fontFeatureSettings = "tnum"),
                    )
                }
            }
        }

        // Single continuous pointer target (keyed on Unit so gesture stream NEVER restarts)
        JellyTarget(
            x = { headX.value },
            y = cy,
            pose = pose,
            input = Modifier
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        if (latestDisabled || latestHidden || g.down) return@awaitEachGesture
                        down.consume()

                        val pointerId = down.id
                        g.down = true
                        g.mode = ""
                        g.tx = 0f
                        g.ty = 0f
                        g.armed = false
                        g.moved = false
                        g.holdFired = false

                        press.go(0.80f, Motion.Move, latestQuiet)
                        g.holdJob?.cancel()
                        g.holdJob = scope.launch {
                            delay(110)
                            press.tween(1.13f, (HOLD_MS - 110L).toInt(), Motion.EaseOut)
                            delay(100)
                            holding = true
                            delay(HOLD_MS - 210L)
                            g.down = false
                            g.holdFired = true
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            holding = false
                            latestOnManager()
                            latestOnGesture(Gesture.HOLD)
                            press.go(1f, Motion.Move, latestQuiet)
                        }

                        var cancelled = false
                        try {
                            while (true) {
                                val event = awaitPointerEvent(PointerEventPass.Main)
                                val change = event.changes.firstOrNull { it.id == pointerId }
                                if (change == null) {
                                    cancelled = true
                                    break
                                }
                                if (g.holdFired || !g.down) {
                                    change.consume()
                                    if (!change.pressed) break
                                    continue
                                }
                                change.consume()
                                // The target moves as the ball unfolds. Both positions are
                                // relative to its current origin, so only count finger travel.
                                val dPx = change.position - change.previousPosition
                                g.tx += dPx.x / density.density
                                g.ty += dPx.y / density.density
                                val travel = latestDir * g.tx

                                if (g.mode.isEmpty() && hypot(g.tx, g.ty) > 7f) {
                                    if (!g.moved) {
                                        g.moved = true
                                        holding = false
                                        g.holdJob?.cancel()
                                        g.holdJob = null
                                        press.go(1f, Motion.Move, latestQuiet)
                                    }
                                    if (startsSwitch(travel, g.ty)) {
                                        beginSwitch()
                                    } else if (latestPullNew && g.ty > 9f && g.ty > abs(g.tx)) {
                                        g.mode = "pull"
                                    }
                                }

                                if (g.mode == "pull") {
                                    hy.snap(clamp(g.ty * 0.72f, 0f, min(34f, latestScreenH - latestCy - 23f)))
                                    hx.snap(clamp(g.tx * 0.15f, -8f, 8f))
                                    charge.snap(clamp(g.ty / PULL_DP, 0f, 1f))
                                    val nowArmed = g.ty > PULL_DP
                                    if (nowArmed != g.armed) {
                                        g.armed = nowArmed
                                        plus = nowArmed
                                        haptic.performHapticFeedback(
                                            if (nowArmed) HapticFeedbackType.LongPress
                                            else HapticFeedbackType.TextHandleMove
                                        )
                                        if (nowArmed) pulse(1.16f)
                                    }
                                } else {
                                    val reach = if (travel > 0f) min(travel, latestMaxTravel) else max(travel * 0.2f, -10f)
                                    hx.snap(latestDir * reach)
                                    hy.snap(clamp(g.ty * 0.3f, -14f, 10f))
                                    if (g.mode == "switch") updateSwitch(0f)
                                }
                                if (!change.pressed) break
                            }
                        } catch (t: Throwable) {
                            cancelled = true
                            throw t
                        } finally {
                            if (!g.holdFired && g.down) {
                                if (cancelled) {
                                    finish(null, cancelled = true)
                                } else if (g.mode == "switch") {
                                    if (tossArmed(g.ty)) toss()
                                    finish(g.idx, cancelled = false)
                                } else if (g.mode == "pull") {
                                    val fire = g.armed
                                    finish(null, cancelled = true)
                                    if (fire) {
                                        fed[0] = true
                                        hy.go(0f, Motion.Pop, latestQuiet, threshold = 0.1f)
                                        latestOnNew()
                                        latestOnGesture(Gesture.PULL)
                                    }
                                } else {
                                    val tap = !g.moved
                                    finish(null, cancelled = true)
                                    if (tap) handleTap()
                                }
                            } else if (cancelled) {
                                clearTimers()
                                g.down = false
                            }
                        }
                    }
                }
        )
    }
}

@Composable
private fun JellyTarget(x: () -> Float, y: Float, pose: State<JellyPose>, input: Modifier) {
    // Compose otherwise expands even the clipped half-ball to a 48 dp touch target.
    val config = LocalViewConfiguration.current
    val exact = remember(config) {
        object : ViewConfiguration by config {
            override val minimumTouchTargetSize = DpSize.Zero
        }
    }
    CompositionLocalProvider(LocalViewConfiguration provides exact) {
        Box(
            Modifier.layout { measurable, constraints ->
                val key = pose.value
                val side = key.hitSize.dp.roundToPx()
                val target = measurable.measure(Constraints.fixed(side, side))
                layout(constraints.maxWidth, constraints.maxHeight) {
                    target.place(
                        (x() + key.dx).dp.roundToPx() - side / 2,
                        (y + key.dy).dp.roundToPx() - side / 2,
                    )
                }
            }.systemGestureExclusion().then(input)
        )
    }
}
