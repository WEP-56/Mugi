package dev.mugi.browser.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputScope
import kotlin.math.abs
import kotlin.math.roundToInt

// One continuous track: edge (0), ball (1), full Jelly (2), address (3).
internal const val DOCK_OPEN = 3f
internal const val BALL_LIFT_DP = 42f

internal fun dockStage(value: Float, start: Int): Float {
    val t = (value - start).coerceIn(0f, 1f)
    return t * t * (3f - 2f * t)
}

// Use the same geometry for painting and hit testing, including during a drag.
internal class JellyPose(value: Float, active: Float, dir: Int) {
    val edge = (1f - dockStage(value, 0)) * (1f - active)
    val small = (1f - dockStage(value, 1)) * (1f - active)
    val dx = -dir * (EDGE_DP + KEY_DP / 2f) * edge
    val dy = -BALL_LIFT_DP * small
    val radius = 24f - 12f * small - 2f * edge
    val hitSize = 2f * radius + 8f * (1f - small)
}

internal class DockDrag(start: Float) {
    private val origin = start.coerceIn(0f, DOCK_OPEN)
    private var previousY = 0f
    private var horizontal = false
    var position = origin
        private set
    var dragging = false
        private set

    fun move(dx: Float, dy: Float) {
        if (horizontal) return
        if (!dragging) {
            if (maxOf(abs(dx), abs(dy)) < 8f) return
            if (abs(dy) < abs(dx) * 1.5f) {
                horizontal = true
                return
            }
            dragging = true
            previousY = if (dy > 0f) 8f else -8f
        }
        val delta = dy - previousY
        previousY = dy
        val step = if (delta >= 0f) 24f else 14f
        position = (position + delta / step).coerceIn(0f, DOCK_OPEN)
    }

    fun settle(cancelled: Boolean) = (if (cancelled) origin else position).roundToInt().toFloat()
}

// Observe page gestures before WebView consumes them. Never intercept page input.
internal suspend fun PointerInputScope.trackDock(dock: SpringFloat, quiet: Boolean, enabled: () -> Boolean) {
    awaitEachGesture {
        val down = awaitFirstDown(false, PointerEventPass.Initial)
        if (!enabled()) return@awaitEachGesture
        val drag = DockDrag(dock.value)
        var cancelled = true
        try {
            while (true) {
                val finger = awaitPointerEvent(PointerEventPass.Initial).changes.singleOrNull() ?: break
                if (finger.id != down.id || !enabled()) break
                val delta = (finger.position - down.position) / density
                drag.move(delta.x, delta.y)
                if (drag.dragging && drag.position != dock.value) dock.snap(drag.position)
                if (!finger.pressed) {
                    cancelled = false
                    break
                }
            }
        } finally {
            if (drag.dragging && enabled()) dock.go(drag.settle(cancelled), Motion.Move, quiet)
        }
    }
}
