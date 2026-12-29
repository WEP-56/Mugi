package dev.mugi.browser.mock

import dev.mugi.browser.contract.*
import dev.mugi.browser.contract.Action.*
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

class MockBrowser(
    private val scope: CoroutineScope? = null,
    private val now: () -> Long = System::currentTimeMillis,
) : Browser {
    private val mutable = MutableStateFlow(Catalog.seed(now()))
    override val state = mutable.asStateFlow()
    private val actions = SessionActions(200L, Catalog::page, now, recordNewTab = true)

    // Only the mock owns navigation stacks. WebView will report the two capability flags.
    private data class Stack(val urls: List<String>, val pos: Int)
    private val stacks = mutableMapOf(1L to Stack(listOf("search:house", "forma.site"), 1))

    override fun resolve(input: String) = Catalog.resolve(input)
    override fun suggestions(input: String) = Catalog.suggestions(input)

    override fun dispatch(action: Action) {
        val result = when (action) {
            is Go, Back, Forward, Reload -> mutable.value.navigate(action)
            else -> actions.reduce(mutable.value, action)
        }
        if (result === mutable.value) return
        if (action is Commit || action is DeleteSpace || action == ClearData) {
            val kept = result.spaces.flatMap { it.mru } + result.closed.map { it.tab.id }
            stacks.keys.retainAll(kept.toSet())
        }
        val tab = result.current
        val navigated = tab.id == mutable.value.current.id && tab.revision != mutable.value.current.revision
        if (scope == null || tab.page.url == START || !(navigated || action is NewTab && !action.background)) {
            mutable.value = result
            return
        }
        mutable.value = result.withLoad(tab, PageLoad.LOADING)
        scope.launch {
            delay(1450)
            // Reserved .invalid names give the offline preview a reproducible failure path.
            val failed = tab.page.url.substringBefore('/').endsWith(".invalid", ignoreCase = true)
            mutable.value = mutable.value.withLoad(tab, if (failed) PageLoad.FAILED else PageLoad.COMPLETE)
        }
    }

    private fun BrowserState.withLoad(tab: Tab, load: PageLoad): BrowserState {
        fun update(item: Tab) = if (item.id == tab.id && item.revision == tab.revision)
            item.copy(load = load) else item
        return copy(
            spaces = spaces.map { home ->
                if (tab.id in home.mru) home.copy(tabs = home.tabs.map(::update)) else home
            },
            closed = closed.map { it.copy(tab = update(it.tab)) },
        )
    }

    private fun BrowserState.navigate(action: Action): BrowserState {
        val tab = current
        val old = stacks[tab.id] ?: Stack(listOf(tab.page.url), 0)
        val stack = when (action) {
            is Go -> {
                if (action.url.isBlank() || action.url == tab.page.url) return this
                Stack(old.urls.take(old.pos + 1) + action.url, old.pos + 1)
            }
            Back -> old.copy(pos = old.pos - 1)
            Forward -> old.copy(pos = old.pos + 1)
            else -> old
        }
        val page = Catalog.page(stack.urls.getOrNull(stack.pos) ?: return this)
        stacks[tab.id] = stack
        val updated = tab.copy(
            page = page,
            previous = stack.urls.getOrNull(stack.pos - 1)?.let(Catalog::page),
            next = stack.urls.getOrNull(stack.pos + 1)?.let(Catalog::page),
            revision = tab.revision + 1,
        )
        val result = copy(spaces = spaces.map { home ->
            if (home.id != spaceId) home else home.copy(tabs = home.tabs.map { if (it.id == tab.id) updated else it })
        })
        return if (action is Go) with(actions) { result.visit(page) } else result
    }

}
