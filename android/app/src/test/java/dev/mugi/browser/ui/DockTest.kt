package dev.mugi.browser.ui

import org.junit.Assert.*
import org.junit.Test

class DockTest {
    @Test fun swipeFollowsFingerThenSnapsAtEachStage() {
        val drag = DockDrag(0f)
        drag.move(2f, 7f)
        assertFalse(drag.dragging)
        drag.move(0f, 32f)
        assertEquals(1f, drag.settle(false))
        drag.move(5f, 56f)
        assertEquals(2f, drag.settle(false))
        drag.move(5f, 68f)
        assertEquals(.5f, dockStage(drag.position, 2))
        drag.move(5f, 90f)
        assertEquals(3f, drag.settle(false))
        assertEquals(0f, drag.settle(true))
        drag.move(5f, 48f)
        assertEquals(0f, drag.settle(false))
    }

    @Test fun ignoreHorizontalAndAllowPartialRetraction() {
        val side = DockDrag(0f)
        side.move(45f, 3f)
        side.move(48f, 120f)
        assertFalse(side.dragging)
        val up = DockDrag(3f)
        up.move(0f, -22f)
        assertEquals(2f, up.settle(false))
        up.move(0f, -55f)
        assertEquals(0f, up.settle(false))
        assertEquals(3f, up.settle(true))
    }

    @Test fun touchBoundsFollowTheBallOnEitherSide() {
        for (dir in listOf(-1, 1)) {
            val edge = JellyPose(0f, 0f, dir)
            assertEquals(0f, EDGE_DP + KEY_DP / 2 + dir * edge.dx)
            assertEquals(10f, edge.hitSize / 2f)
            val ball = JellyPose(1f, 0f, dir)
            assertEquals(24f, ball.hitSize)
            assertEquals(edge.dy, ball.dy)
            assertTrue(ball.dy + ball.radius < -KEY_DP / 2)
            assertEquals(56f, JellyPose(2f, 0f, dir).hitSize)
            assertEquals(56f, JellyPose(0f, 1f, dir).hitSize)
        }
    }
}
