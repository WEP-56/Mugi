package dev.mugi.browser.contract

import dev.mugi.browser.contract.Action.*

/** Shared tab/space semantics. Navigation and metadata belong to the selected engine. */
internal class SessionActions(
    var next: Long,
    private val pageFor: (String) -> Page,
    private val now: () -> Long = System::currentTimeMillis,
    private val recordNewTab: Boolean = false,
) {
    private fun Space.withTabs(items: List<Tab>, order: List<Long> = mru): Space {
        val valid = items.ifEmpty { listOf(Tab(next++, pageFor(START))) }
        val ids = valid.map(Tab::id).toSet()
        val recent = order.filter { it in ids }.toMutableSet()
        recent.addAll(ids)
        return copy(tabs = valid, mru = recent.toList())
    }

    private fun BrowserState.edit(id: Long, change: Space.() -> Space) =
        copy(spaces = spaces.map { if (it.id == id) it.change() else it })

    private fun BrowserState.activate(id: Long?): BrowserState {
        val home = spaces.find { id in it.mru } ?: return this
        return edit(home.id) { copy(mru = listOfNotNull(id) + mru.filterNot { it == id }) }
            .copy(spaceId = home.id)
    }

    fun BrowserState.visit(page: Page) = if (page.url == START) this else
        copy(history = (listOf(Visit(page, now())) + history.filterNot { it.page.url == page.url }).take(80))

    private fun BrowserState.commit(action: Commit): BrowserState {
        if (action.close.isEmpty()) return activate(action.pick)
        val gone = mutableListOf<Closed>()
        val remaining = spaces.map { home ->
            val (removed, kept) = home.tabs.partition { it.id in action.close }
            gone += removed.filter { it.page.url != START }.map { Closed(home.id, it) }
            if (removed.isEmpty()) home else home.withTabs(kept)
        }
        return copy(spaces = remaining, closed = (gone.reversed() + closed).take(25)).activate(action.pick)
    }

    private fun BrowserState.move(action: MoveTabs): BrowserState {
        if (spaces.none { it.id == action.spaceId }) return this
        val moved = spaces.filterNot { it.id == action.spaceId }
            .flatMap { it.tabs }.filter { it.id in action.ids }
        if (moved.isEmpty()) return this
        return copy(spaces = spaces.map {
            if (it.id == action.spaceId) it.withTabs(moved + it.tabs)
            else it.withTabs(it.tabs.filterNot { tab -> tab.id in action.ids })
        })
    }

    fun reduce(state: BrowserState, a: Action): BrowserState = with(state) {
        when (a) {
            is Activate -> activate(a.id)
            is Commit -> commit(a)
            is Restore -> {
                val item = closed.firstOrNull { a.tabId == null || it.tab.id == a.tabId } ?: return this
                val home = spaces.find { it.id == item.spaceId } ?: space
                edit(home.id) { withTabs(listOf(item.tab) + tabs) }
                    .copy(closed = closed - item).activate(item.tab.id)
            }
            is NewTab -> {
                val tab = Tab(next++, pageFor(a.url.ifBlank { START }))
                edit(spaceId) {
                    val items = tabs.toMutableList()
                    items.add(items.indexOf(current) + 1, tab)
                    val order = mru.toMutableList()
                    order.add(if (a.background) 1 else 0, tab.id)
                    withTabs(items, order)
                }.let { if (recordNewTab) it.visit(tab.page) else it }
            }
            is Go, Back, Forward, Reload -> error("Navigation must be handled by the browser")
            is SwitchSpace -> if (spaces.any { it.id == a.id }) copy(spaceId = a.id) else this
            NewSpace -> {
                if (spaces.size >= MAX_SPACES) return this
                val emoji = listOf("😋", "🧑‍💻", "🌙", "🌿", "🎧", "✈️")
                    .first { icon -> spaces.none { it.emoji == icon } }
                val made = Space(next++, emoji, "空间 ${spaces.size + 1}", emptyList(), emptyList())
                    .withTabs(emptyList())
                copy(spaces = spaces + made, spaceId = made.id)
            }
            is EditSpace -> edit(a.id) {
                copy(name = a.name ?: name, emoji = a.emoji ?: emoji)
            }
            is MoveSpace -> {
                val from = spaces.indexOfFirst { it.id == a.id }
                val to = from + a.by
                if (from < 0 || to !in spaces.indices) return this
                copy(spaces = spaces.toMutableList().apply { add(to, removeAt(from)) })
            }
            is DeleteSpace -> {
                if (spaces.size == 1) return this
                val home = spaces.find { it.id == a.id } ?: return this
                val rest = spaces - home
                val gone = home.tabs.filter { it.page.url != START }.map { Closed(home.id, it) }
                copy(spaces = rest, spaceId = if (spaceId == a.id) rest.first().id else spaceId,
                    closed = (gone + closed).take(25))
            }
            is MoveTab -> {
                val home = spaces.find { a.id in it.mru } ?: return this
                edit(home.id) {
                    val items = tabs.toMutableList()
                    val tab = items.removeAt(items.indexOfFirst { it.id == a.id })
                    items.add(a.to.coerceIn(0, items.size), tab)
                    copy(tabs = items)
                }
            }
            is MoveTabs -> move(a)
            is ShowBookmark -> {
                if (a.spaceId != spaceId || bookmarks.none { it.url == a.url }) return this
                edit(spaceId) { copy(frontBookmark = a.url) }
            }
            is Bookmark -> {
                val page = pageFor(a.url)
                if (!page.canBookmark) return this
                val removing = bookmarks.any { it.url == a.url }
                val updated = if (removing) bookmarks.filterNot { it.url == a.url } else listOf(page) + bookmarks
                copy(bookmarks = updated).edit(spaceId) {
                    if (removing && frontBookmark != a.url) this else copy(frontBookmark = updated.firstOrNull()?.url)
                }
            }
            is BookmarkAdd -> copy(bookmarks = a.urls.distinct().map(pageFor)
                .filter { p -> p.canBookmark && bookmarks.none { it.url == p.url } } + bookmarks)
            is RemoveHistory -> copy(history = history.filterNot { it.page.url == a.url })
            ClearHistory -> copy(history = emptyList())
            ClearData -> copy(history = emptyList(), closed = emptyList())
            is UpdateSettings -> copy(settings = a.value)
            FinishGuide -> copy(guideSeen = true)
        }
    }
}
