package dev.mugi.browser.live

import org.junit.Assert.*
import org.junit.Test

class ExternalLinksTest {
    @Test fun outboundLinksOnlyAllowAppSchemesOrTargetedWebIntents() {
        for (scheme in listOf(null, "", "File", "content", "javascript", "DATA", "intent", "about", "blob")) {
            assertFalse(appSchemeAllowed(scheme, true))
        }
        assertFalse(appSchemeAllowed("https", false))
        assertTrue(appSchemeAllowed("https", true))
        assertTrue(appSchemeAllowed("bilibili", false))
        assertTrue(appSchemeAllowed("mailto", false))
    }

    @Test fun viewDataOnlyAcceptsHttpAndHttps() {
        assertEquals("https://example.com/path", ExternalLinks.fromViewData("https://example.com/path"))
        assertNull(ExternalLinks.fromViewData("javascript:alert(1)"))
        assertNull(ExternalLinks.fromViewData("intent://example.com#Intent;scheme=https;end"))
        assertNull(ExternalLinks.fromViewData("file:///sdcard/x.html"))
        assertNull(ExternalLinks.fromViewData("content://media/external/1"))
        assertNull(ExternalLinks.fromViewData("https://user:pass@example.com/"))
        assertNull(ExternalLinks.fromViewData(null))
    }

    @Test fun sharedTextExtractsUrlsWithoutDuplicates() {
        val text = "看看这个 https://example.com/a?x=1。还有 https://example.com/a?x=1 和 http://test.org/path)."
        val urls = ExternalLinks.fromSharedText(text)
        assertEquals(listOf("https://example.com/a?x=1", "http://test.org/path"), urls)
    }

    @Test fun importIntoBackgroundAndActiveSpacesDedups() {
        var saved = Session.fresh()
        val live = LiveBrowser(saved, true) { saved = it }
        val b = listOf(dev.mugi.browser.contract.Page("https://x.test", "X"), dev.mugi.browser.contract.Page("https://y.test", "Y"))
        val h = listOf(dev.mugi.browser.contract.Visit(b[0], 12345L))
        val r1 = live.importInto(1L, b, h)
        assertEquals(2 to 1, r1)
        assertEquals(2, live.state.value.bookmarks.size)
        // Import again to inactive space after creating space 2
        live.dispatch(dev.mugi.browser.contract.Action.NewSpace)
        val space2 = live.state.value.spaceId
        val r2 = live.importInto(1L, b, h)
        assertEquals(0 to 0, r2)
        assertTrue(live.state.value.bookmarks.isEmpty()) // active is space2, untouched
        live.dispatch(dev.mugi.browser.contract.Action.SwitchSpace(1L))
        assertEquals(2, live.state.value.bookmarks.size) // space1 kept its 2 bookmarks
        val r3 = live.importInto(space2, b, emptyList())
        assertEquals(2 to 0, r3)
    }
}
