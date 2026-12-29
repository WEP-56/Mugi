package dev.mugi.browser.ui

import org.junit.Assert.*
import org.junit.Test

class AddressDragTest {
    @Test fun webDockRequiresDeliberatePullAndHidesSooner() {
        assertNull(dockSwipe(0f, 0f))
        assertNull(dockSwipe(2f, 50f))
        assertNull(dockSwipe(80f, 65f))
        assertEquals(false, dockSwipe(10f, 60f))
        assertEquals(true, dockSwipe(0f, -18f))
    }

    @Test fun jellyCanStartVerticallyAndRetractBeforeRelease() {
        assertTrue(startsSwitch(0f, -12f))
        assertTrue(startsSwitch(18f, -2f))
        assertFalse(startsSwitch(0f, 18f))
        assertFalse(startsSwitch(-25f, -4f))
        assertTrue(tossArmed(-120f))
        assertFalse(tossArmed(-60f))
        assertFalse(tossArmed(120f))
    }

    @Test fun refreshArmsAndCanBeRetracted() {
        val drag = AddressDrag(true)
        drag.move(2f, -5f)
        assertEquals(AddressDrag.Mode.TAP, drag.mode)
        drag.move(3f, -55f)
        assertEquals(AddressDrag.Mode.REFRESH, drag.mode)
        assertFalse(drag.ready)
        drag.move(4f, -56f)
        assertTrue(drag.ready)
        drag.move(80f, -20f)
        assertFalse(drag.ready)
        assertEquals(AddressDrag.Mode.REFRESH, drag.mode)
    }

    @Test fun horizontalSwipeKeepsHistoryEvenWhenFingerCurvesUp() {
        for (dx in listOf(-12f, 12f)) {
            val drag = AddressDrag(true)
            drag.move(dx, -4f)
            drag.move(dx, -100f)
            assertEquals(AddressDrag.Mode.HISTORY, drag.mode)
            assertFalse(drag.ready)
        }
    }

    @Test fun downwardDiagonalAndStartPageDragsCannotReloadOrTap() {
        for ((enabled, x, y) in listOf(Triple(true, 0f, 12f), Triple(true, 14f, -14f), Triple(false, 0f, -12f))) {
            val drag = AddressDrag(enabled)
            drag.move(x, y)
            drag.move(0f, -90f)
            assertEquals(AddressDrag.Mode.CANCEL, drag.mode)
            assertFalse(drag.ready)
        }
    }
}
