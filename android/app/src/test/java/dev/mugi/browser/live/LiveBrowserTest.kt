package dev.mugi.browser.live

import com.google.gson.Gson
import dev.mugi.browser.contract.*
import dev.mugi.browser.contract.Action.*
import org.junit.Assert.*
import org.junit.Test

class LiveBrowserTest {
    private var snapshot = Session.fresh()
    private val live = LiveBrowser(snapshot, true) { snapshot = it }
    private val state get() = live.state.value
    private val url = "https://example.org/Test?q=One"
    private fun send(a: Action) = live.dispatch(a)

    @Test fun openLinkInAnotherSpaceLeavesSourceAndItsHistoryAlone() {
        visit()
        val source = state.current
        send(NewSpace)
        val target = state.spaceId
        send(SwitchSpace(1))
        live.openInSpace(-1, url)
        assertEquals(1, state.space.tabs.size)
        val destination = "https://example.com/other"
        live.openInSpace(target, destination)
        assertEquals(target, state.spaceId)
        assertEquals(destination, state.current.page.url)
        assertEquals(2, state.space.tabs.size)
        assertTrue(state.history.isEmpty())
        send(SwitchSpace(1))
        assertEquals(source, state.current)
        assertEquals(url, state.history.single().page.url)
    }

    @Test fun deckSelectionSurvivesRestartAndStaysInItsSpace() {
        val second = "https://example.com/"
        send(BookmarkAdd(listOf(url, second)))
        send(ShowBookmark(1, second))
        assertEquals(listOf(url, second), state.bookmarks.map { it.url })
        send(NewSpace)
        send(Bookmark(url))
        send(ShowBookmark(1, second))
        assertEquals(url, state.space.frontBookmark)
        val restored = LiveBrowser(Gson().fromJson(Gson().toJson(snapshot), Session::class.java), true) {}
        restored.dispatch(SwitchSpace(1))
        assertEquals(second, restored.state.value.space.frontBookmark)
        restored.dispatch(Bookmark(second))
        assertEquals(url, restored.state.value.space.frontBookmark)
        restored.dispatch(Bookmark(url))
        assertNull(restored.state.value.space.frontBookmark)
    }

    private fun visit(address: String = url) {
        send(Go(address))
        live.report(state.spaceId, state.current.id, address, "Example", PageLoad.COMPLETE, null, null, true)
    }

    @Test fun dynamicTitlesDoNotRewriteSessionOrChangeHistory() {
        visit()
        val saved = snapshot
        val tab = state.current.id
        repeat(50) { live.updateTitle(1, tab, url, "Inbox $it") }
        assertSame(saved, snapshot)
        assertEquals("Inbox 49", state.current.page.title)
        assertEquals("Example", state.history.single().page.title)
        live.updateTitle(1, tab, "https://old.example/", "stale")
        live.updateTitle(2, tab, url, "another space")
        send(Bookmark(url))
        assertEquals("Inbox 49", snapshot.state.bookmarks.single().title)
        send(Back)
        live.updateTitle(1, tab, url, "late")
        assertEquals(START, state.current.page.url)
    }

    @Test fun interruptedRendererCanRetryNavigateOrReturnHome() {
        visit()
        live.interruptPage(state.current.id + 1)
        assertEquals(PageLoad.COMPLETE, state.current.load)
        live.interruptPage(state.current.id)
        assertEquals(PageLoad.INTERRUPTED, state.current.load)
        assertFalse(state.current.canGoForward)
        send(Reload)
        assertEquals(PageLoad.LOADING, state.current.load)
        assertEquals(url, state.current.page.url)
        live.interruptPage(state.current.id)
        send(Go("https://other.example/"))
        assertEquals("https://other.example/", state.current.page.url)
        live.interruptPage(state.current.id)
        send(Back)
        assertEquals(START, state.current.page.url)
        live.interruptPage(state.current.id)
        assertEquals(PageLoad.IDLE, state.current.load)
    }

    @Test fun cleanStartAndNavigation() {
        assertEquals(START, state.current.page.url)
        assertTrue(state.guideSeen && state.history.isEmpty() && state.bookmarks.isEmpty())
        visit()
        assertEquals(url, state.history.single().page.url)
        send(Bookmark(url))
        assertEquals("Example", state.bookmarks.single().title)
        send(Back)
        assertEquals(START, state.current.page.url)
        assertEquals(url, state.current.next?.url)
        send(Forward)
        assertEquals(url, state.current.page.url)
        send(Bookmark(url))
        assertTrue(state.bookmarks.isEmpty())
    }

    @Test fun addressesAndEngines() {
        assertEquals(url, live.resolve("example.org/Test?q=One"))
        assertEquals("http://localhost:8080/", live.resolve("http://localhost:8080/"))
        assertEquals("https://xn--fsqu00a.xn--0zwm56d", live.resolve("例子.测试"))
        assertEquals("https://www.google.com/search?q=a+b", live.resolve("a b"))
        send(UpdateSettings(state.settings.copy(engine = "Bing")))
        assertEquals("https://www.bing.com/search?q=A%26B", live.resolve("A&B"))
        for (invalid in listOf("javascript:alert(1)", "file:///tmp/a", "intent://x", "https://x@y.test", "data:,foo")) {
            assertNull(live.resolve(invalid))
            send(Go(invalid))
            assertEquals(START, state.current.page.url)
        }
    }

    @Test fun isolationAndStaleCallbacks() {
        visit()
        val tab = state.current.id
        send(Bookmark(url))
        send(NewSpace)
        assertTrue(state.history.isEmpty() && state.bookmarks.isEmpty())
        val target = state.spaceId
        send(MoveTabs(setOf(tab), target))
        send(Activate(tab))
        assertNull(state.current.previous)
        live.report(1, tab, "https://stale.test/", "stale", PageLoad.COMPLETE, null, null, true)
        assertEquals(url, state.current.page.url)
        assertTrue(state.history.isEmpty())
        send(SwitchSpace(1))
        assertEquals(url, state.bookmarks.single().url)
        assertEquals(START, state.current.page.url)
        send(Commit(setOf(tab)))
        assertTrue(state.closed.isEmpty())
        send(SwitchSpace(target))
        assertEquals(tab, state.closed.single().tab.id)
    }

    @Test fun oldProviderKeepsOneSpace() {
        val old = LiveBrowser(Session.fresh(), false) {}
        old.dispatch(NewSpace)
        assertEquals(1, old.state.value.spaceLimit)
        assertEquals(1, old.state.value.spaces.size)
    }

    @Test fun serializeAndRestore() {
        visit()
        send(Bookmark(url))
        send(NewSpace)
        send(NewTab("https://second.test"))
        val gson = Gson()
        val restored = LiveBrowser(gson.fromJson(gson.toJson(snapshot), Session::class.java), true) {}
        assertEquals("https://second.test", restored.state.value.current.page.url)
        restored.dispatch(SwitchSpace(1))
        assertEquals(url, restored.state.value.bookmarks.single().url)
        assertEquals(url, restored.state.value.history.single().page.url)
        restored.dispatch(NewTab())
        assertEquals(snapshot.nextId, restored.state.value.current.id)
    }
}
