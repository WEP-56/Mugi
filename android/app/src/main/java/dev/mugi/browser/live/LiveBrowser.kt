package dev.mugi.browser.live

import dev.mugi.browser.contract.*
import dev.mugi.browser.contract.Action.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

internal data class Library(
    val history: List<Visit> = emptyList(),
    val bookmarks: List<Page> = emptyList(),
    val closed: List<Closed> = emptyList(),
)

internal data class Session(
    val state: BrowserState,
    val nextId: Long,
    val inactive: Map<Long, Library> = emptyMap(),
) {
    companion object {
        fun fresh() = Session(
            BrowserState(
                spaces = listOf(Space(1, "😋", "日常", listOf(Tab(2, Addresses.home)), listOf(2))),
                spaceId = 1, guideSeen = true,
            ), 3,
        )
    }
}

internal interface WebHost {
    fun navigate(id: Long, action: Action)
    fun discard(id: Long)
    fun sync(state: BrowserState)
}

/** Main-thread session owner. WebViews are owned by the Activity and never stored here. */
internal class LiveBrowser(
    session: Session,
    private val profiles: Boolean,
    private val save: (Session) -> Unit,
) : Browser {
    private val mutable = MutableStateFlow(session.state.copy(spaceLimit = if (profiles) MAX_SPACES else 1))
    override val state = mutable.asStateFlow()
    private val inactive = session.inactive.toMutableMap()
    private val actions = SessionActions(session.nextId, ::metadata)
    var host: WebHost? = null

    private fun metadata(url: String): Page {
        val s = state.value
        return s.space.tabs.firstOrNull { it.page.url == url }?.page
            ?: s.history.firstOrNull { it.page.url == url }?.page ?: Addresses.page(url)
    }

    override fun resolve(input: String) = Addresses.resolve(input, state.value.settings.engine)
    override fun suggestions(input: String): List<Page> {
        val s = state.value
        val q = input.trim()
        return (s.history.map { it.page } + s.bookmarks).distinctBy { it.url }
            .filter { it.title.contains(q, true) || it.url.contains(q, true) }
    }

    private fun publish(s: BrowserState) {
        if (s == mutable.value) return
        mutable.value = s
        save(Session(s, actions.next, inactive.toMap()))
    }

    private fun BrowserState.replace(tab: Tab) = copy(spaces = spaces.map { home ->
        if (tab.id !in home.mru) home else home.copy(tabs = home.tabs.map { if (it.id == tab.id) tab else it })
    })

    // A changing counter in document.title is not a navigation. Keep the latest title
    // in memory and let the next normal session write include it.
    fun updateTitle(spaceId: Long, id: Long, url: String, title: String?) {
        val s = state.value
        val tab = s.spaces.find { it.id == spaceId }?.tabs?.find { it.id == id } ?: return
        if (tab.load != PageLoad.COMPLETE || tab.page.url != url || url == START) return
        val page = Addresses.page(url, title)
        if (page != tab.page) mutable.value = s.replace(tab.copy(page = page))
    }

    // A detached or moved WebView must never update a different space.
    fun report(spaceId: Long, id: Long, url: String, title: String?, load: PageLoad,
               back: Page?, forward: Page?, visit: Boolean) {
        val s = state.value
        val tab = s.spaces.find { it.id == spaceId }?.tabs?.find { it.id == id } ?: return
        if (tab.page.url == START) return
        val page = Addresses.page(Addresses.webUrl(url) ?: return, title)
        val updated = s.replace(tab.copy(page = page, previous = back ?: Addresses.home, next = forward, load = load))
        if (!visit) {
            publish(updated)
        } else if (spaceId == s.spaceId) {
            publish(with(actions) { updated.visit(page) })
        } else {
            val lib = inactive[spaceId] ?: Library()
            inactive[spaceId] = lib.copy(history = with(actions) { s.copy(history = lib.history).visit(page).history })
            publish(updated)
        }
    }

    /** Snapshot of bookmarks & history for any space (active or inactive), main thread only. */
    fun libraryFor(spaceId: Long): Pair<List<Page>, List<Visit>> {
        val s = state.value
        if (s.spaceId == spaceId) return s.bookmarks to s.history
        val lib = inactive[spaceId] ?: return emptyList<Page>() to emptyList()
        return lib.bookmarks to lib.history
    }

    /**
     * Merge imported bookmarks and history into [spaceId] (active or background space),
     * preserving existing items and deduplicating by normalized URL.
     * Returns Pair(addedBookmarks, addedHistory).
     */
    fun importInto(spaceId: Long, bookmarks: List<Page>, history: List<Visit>): Pair<Int, Int> {
        val s = state.value
        if (s.spaces.none { it.id == spaceId }) return 0 to 0
        fun mergeB(incoming: List<Page>, current: List<Page>): List<Page> =
            (incoming.map { it.copy(url = it.url) } + current).distinctBy { it.url }
        fun mergeH(incoming: List<Visit>, current: List<Visit>): List<Visit> =
            (incoming + current).sortedByDescending { it.atMillis }.distinctBy { it.page.url }.take(2000)

        if (spaceId == s.spaceId) {
            val mergedB = mergeB(bookmarks, s.bookmarks)
            val mergedH = mergeH(history, s.history)
            publish(s.copy(bookmarks = mergedB, history = mergedH))
            host?.sync(state.value)
            return (mergedB.size - s.bookmarks.size) to (mergedH.size - s.history.size)
        } else {
            val lib = inactive[spaceId] ?: Library()
            val mergedB = mergeB(bookmarks, lib.bookmarks)
            val mergedH = mergeH(history, lib.history)
            inactive[spaceId] = lib.copy(bookmarks = mergedB, history = mergedH)
            save(Session(s, actions.next, inactive.toMap()))
            return (mergedB.size - lib.bookmarks.size) to (mergedH.size - lib.history.size)
        }
    }

    // The dead renderer has no usable history. Keep the last URL and an escape to Home.
    fun interruptPage(id: Long) {
        val s = state.value
        val current = s.current
        if (current.id != id || current.page.url == START) return
        mutable.value = s.replace(current.copy(previous = Addresses.home, next = null, load = PageLoad.INTERRUPTED))
    }

    override fun dispatch(action: Action) {
        val before = state.value
        val tab = before.current
        when (action) {
            is Go -> {
                val url = Addresses.webUrl(action.url) ?: return
                val target = Addresses.page(url)
                if (tab.page.url == START || tab.load == PageLoad.INTERRUPTED) {
                    host?.discard(tab.id)
                    publish(before.replace(tab.copy(page = target, previous = Addresses.home, next = null,
                        load = PageLoad.LOADING, revision = tab.revision + 1)))
                } else host?.navigate(tab.id, Go(url))
                return
            }
            Back, Forward, Reload -> {
                if (action == Reload && tab.load == PageLoad.INTERRUPTED) {
                    dispatch(Go(tab.page.url))
                } else if (action == Back && tab.previous == Addresses.home) {
                    publish(before.replace(Tab(tab.id, Addresses.home, next = tab.page, revision = tab.revision + 1)))
                    host?.sync(state.value)
                } else if (tab.page.url == START) {
                    if (action == Forward) tab.next?.let { page ->
                        publish(before.replace(Tab(tab.id, page, previous = Addresses.home, revision = tab.revision + 1)))
                    }
                } else host?.navigate(tab.id, action)
                return
            }
            is NewTab -> if (action.url != START && Addresses.webUrl(action.url) == null) return
            is Bookmark -> if (Addresses.webUrl(action.url) == null) return
            is BookmarkAdd -> if (action.urls.any { it != START && Addresses.webUrl(it) == null }) return
            NewSpace -> if (!profiles) return
            else -> Unit
        }
        var after = actions.reduce(before, action)
        if (action is Commit && action.close.isNotEmpty()) {
            // Manager actions may include tabs belonging to several spaces.
            val gone = before.spaces.flatMap { space ->
                space.tabs.filter { it.id in action.close && it.page.url != START }
                    .map { Closed(space.id, Tab(it.id, it.page, previous = Addresses.home)) }
            }.reversed().groupBy { it.spaceId }
            for ((id, items) in gone) {
                if (id == before.spaceId) continue
                val lib = inactive[id] ?: Library()
                inactive[id] = lib.copy(closed = (items + lib.closed).take(25))
            }
            after = after.copy(closed = (gone[before.spaceId].orEmpty() + before.closed).take(25))
        }
        if (action is MoveTabs) {
            val moving = before.spaces.filterNot { it.id == action.spaceId }.flatMap { it.mru }.toSet()
            after = after.copy(spaces = after.spaces.map { space ->
                if (space.id != action.spaceId) space else space.copy(tabs = space.tabs.map {
                    if (it.id in moving) Tab(it.id, Addresses.page(it.page.url)) else it
                })
            })
        }
        if (action is DeleteSpace) {
            inactive.remove(action.id)
            after = after.copy(closed = before.closed)
        }
        if (after.spaceId != before.spaceId) {
            if (after.spaces.any { it.id == before.spaceId }) {
                inactive[before.spaceId] = Library(before.history, before.bookmarks, before.closed)
            }
            val lib = inactive.remove(after.spaceId) ?: Library()
            after = after.copy(history = lib.history, bookmarks = lib.bookmarks, closed = lib.closed)
        }
        publish(after)
        host?.sync(after)
    }
}
