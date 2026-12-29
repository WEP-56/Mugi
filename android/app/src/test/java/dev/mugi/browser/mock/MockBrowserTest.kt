package dev.mugi.browser.mock

import dev.mugi.browser.contract.*
import dev.mugi.browser.contract.Action.*
import org.junit.Assert.*
import org.junit.Test

class MockBrowserTest {
    private val browser = MockBrowser { 123456789L }
    private val state get() = browser.state.value
    private fun send(action: Action) = browser.dispatch(action)

    @Test fun selectionAndManualOrderingAreIndependent() {
        val order = state.space.tabs.map(Tab::id)
        send(Activate(4))
        assertEquals(order, state.space.tabs.map(Tab::id))
        send(MoveTab(4, 0))
        assertEquals(4L, state.space.tabs.first().id)
        send(Activate(state.space.mru[1]))
        assertEquals(1L, state.current.id)
        assertEquals(4L, state.space.recent[1].id)
    }

    @Test fun throwsAndPickCommitTogether() {
        send(Commit(setOf(1, 3, 4), 5))
        assertEquals(5L, state.current.id)
        assertEquals(7, state.space.tabs.size)
        assertEquals(listOf(4L, 3L, 1L), state.closed.map { it.tab.id })
        send(Restore(1))
        assertEquals(1L, state.current.id)
        send(Back)
        assertEquals("search:house", state.current.page.url)
    }

    @Test fun navigationTruncatesForwardAndReloadIsObservable() {
        assertEquals("house", state.current.previous?.label)
        send(Back)
        assertEquals("forma.site", state.current.next?.label)
        assertTrue(state.current.canGoForward)
        send(Forward)
        assertEquals("forma.site", state.current.page.url)
        send(Back)
        send(Go("arkmag.jp"))
        assertFalse(state.current.canGoForward)
        val before = state.current
        send(Forward)
        assertEquals(before, state.current)
        send(Reload)
        assertEquals(before.revision + 1, state.current.revision)
        assertEquals(123456789L, state.history.first().atMillis)
    }

    @Test fun backgroundTabAndMoveAllPreserveTargetFocus() {
        send(NewTab("example.org", background = true))
        assertEquals(1L, state.current.id)
        assertEquals("example.org", state.space.recent[1].page.url)
        val target = state.spaces[1].current
        val ids = state.space.mru.toSet()
        send(MoveTabs(ids, 102))
        assertEquals(START, state.current.page.url)
        send(SwitchSpace(102))
        assertEquals(target, state.current)
        assertTrue(state.space.mru.containsAll(ids))
    }

    @Test fun closingLastTabCreatesUniqueBlankAndRestoreSurvivesDeletedSpace() {
        send(NewSpace)
        val blank = state.current
        send(Commit(setOf(blank.id), blank.id))
        assertNotEquals(blank.id, state.current.id)
        assertTrue(state.closed.isEmpty())
        send(Go("example.org"))
        send(DeleteSpace(state.spaceId))
        send(Restore())
        assertEquals("example.org", state.current.page.url)
        assertEquals(101L, state.spaceId)
    }

    @Test fun settingsHistoryAndBookmarksMatchPreview() {
        send(BookmarkAdd(listOf(START, "search:x", "test.net", "test.net")))
        assertEquals(6, state.bookmarks.size)
        send(Bookmark("test.net"))
        send(UpdateSettings(state.settings.copy(left = true)))
        send(FinishGuide)
        send(Commit(setOf(1)))
        send(ClearData)
        assertTrue(state.settings.left && state.guideSeen)
        assertTrue(state.history.isEmpty() && state.closed.isEmpty())
        assertEquals(5, state.bookmarks.size)
    }

    @Test fun addressAndLocalSuggestions() {
        assertNull(browser.resolve("  "))
        assertEquals("forma.site", browser.resolve("Forma"))
        assertEquals("example.org/Ab", browser.resolve("https://example.org/Ab"))
        assertEquals("search:two words", browser.resolve("two words"))
        assertEquals("yehang.cc", browser.suggestions("夜航").single().url)
    }

    @Test fun stressAndBounds() {
        repeat(10) { send(NewSpace) }
        assertEquals(MAX_SPACES, state.spaces.size)
        repeat(100) { send(NewTab("page$it.test")) }
        assertEquals(80, state.history.size)
        send(Commit(state.space.mru.toSet()))
        assertEquals(25, state.closed.size)
        repeat(25) { send(Restore()) }
        repeat(10) { send(DeleteSpace(state.spaceId)) }
        assertEquals(1, state.spaces.size)
        assertEquals(state.space.tabs.map(Tab::id).sorted(), state.space.mru.sorted())
        assertEquals(state.space.mru.distinct(), state.space.mru)
    }
}
