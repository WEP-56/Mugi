package dev.mugi.browser.contract

import kotlinx.coroutines.flow.StateFlow

const val MAX_SPACES = 6
const val START = "start"

enum class Theme { SYSTEM, LIGHT, DARK }

data class Settings(
    val theme: Theme = Theme.LIGHT,
    val zoom: Int = 100,
    val left: Boolean = false,
    val immersive: Boolean = true,
    val pullNew: Boolean = true,
    val doubleTap: Boolean = false,
    val cruise: Boolean = true,
    val quiet: Boolean = false,
    val engine: String = "Google",
    val adblock: Boolean = true,
    val desktop: Boolean = false,
)

data class Page(
    val url: String,
    val title: String,
    val label: String = url,
    val dark: Boolean? = null,
) {
    val canBookmark get() = url != START && !url.startsWith("search:")
}

enum class PageLoad { IDLE, LOADING, COMPLETE, FAILED, INTERRUPTED }

data class Tab(
    val id: Long,
    val page: Page,
    val previous: Page? = null,
    val next: Page? = null,
    val revision: Long = 0,
    val load: PageLoad = PageLoad.IDLE,
) {
    val canGoBack get() = previous != null
    val canGoForward get() = next != null
}

data class Space(
    val id: Long,
    val emoji: String,
    val name: String,
    val tabs: List<Tab>,
    val mru: List<Long>,
    val frontBookmark: String? = null,
) {
    val current get() = tabs.first { it.id == mru.first() }
    val recent: List<Tab> get() {
        val byId = tabs.associateBy(Tab::id)
        return mru.map(byId::getValue)
    }
}

data class Visit(val page: Page, val atMillis: Long)
data class Closed(val spaceId: Long, val tab: Tab)

data class BrowserState(
    val spaces: List<Space>,
    val spaceId: Long,
    val closed: List<Closed> = emptyList(),
    val history: List<Visit> = emptyList(),
    val bookmarks: List<Page> = emptyList(),
    val settings: Settings = Settings(),
    val guideSeen: Boolean = false,
    val spaceLimit: Int = MAX_SPACES,
) {
    val space get() = spaces.first { it.id == spaceId }
    val current get() = space.current
}

sealed interface Action {
    data class Activate(val id: Long) : Action
    /** One atomic release, including all pending throws and the final selection. */
    data class Commit(val close: Set<Long> = emptySet(), val pick: Long? = null) : Action
    data class Restore(val tabId: Long? = null) : Action
    data class NewTab(val url: String = START, val background: Boolean = false) : Action
    data class Go(val url: String) : Action
    data object Back : Action
    data object Forward : Action
    data object Reload : Action
    data class SwitchSpace(val id: Long) : Action
    data object NewSpace : Action
    data class EditSpace(val id: Long, val name: String? = null, val emoji: String? = null) : Action
    data class MoveSpace(val id: Long, val by: Int) : Action
    data class DeleteSpace(val id: Long) : Action
    data class MoveTab(val id: Long, val to: Int) : Action
    data class MoveTabs(val ids: Set<Long>, val spaceId: Long) : Action
    data class Bookmark(val url: String) : Action
    data class ShowBookmark(val spaceId: Long, val url: String) : Action
    data class BookmarkAdd(val urls: List<String>) : Action
    data class RemoveHistory(val url: String) : Action
    data object ClearHistory : Action
    data object ClearData : Action
    data class UpdateSettings(val value: Settings) : Action
    data object FinishGuide : Action
}

interface Browser {
    val state: StateFlow<BrowserState>
    /** Dispatch on the main thread. UI animation state stays in Compose. */
    fun dispatch(action: Action)
    fun openInSpace(target: Long, url: String) {
        val before = state.value
        if (before.spaceLimit == 1 || before.spaces.none { it.id == target }) return
        dispatch(Action.SwitchSpace(target))
        if (state.value.spaceId == target) dispatch(Action.NewTab(url))
    }

    fun resolve(input: String): String?
    fun suggestions(input: String): List<Page>
}
