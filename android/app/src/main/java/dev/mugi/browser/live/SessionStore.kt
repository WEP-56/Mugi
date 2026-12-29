package dev.mugi.browser.live

import android.content.Context
import com.google.gson.Gson
import dev.mugi.browser.contract.*
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel

/** One serialized writer. Never persist WebView instances, screenshots or pending load events. */
internal class SessionStore(context: Context, scope: CoroutineScope) {
    private val prefs = context.getSharedPreferences("mugi", Context.MODE_PRIVATE)
    private val gson = Gson()
    private val writes = Channel<Session>(Channel.CONFLATED)
    val guideSeen get() = prefs.getBoolean("guided", false)
    fun finishGuide() = prefs.edit().putBoolean("guided", true).apply()

    init {
        scope.launch(Dispatchers.IO) {
            for (session in writes) {
                prefs.edit().putString("session-v1", gson.toJson(session)).commit()
            }
        }
    }

    fun save(session: Session) { writes.trySend(session) }

    fun read(): Session {
        val json = prefs.getString("session-v1", null) ?: return Session.fresh()
        return runCatching {
            val session = gson.fromJson(json, Session::class.java)
            val spaces = session.state.spaces.map { space ->
                require(space.tabs.isNotEmpty() && space.mru.toSet() == space.tabs.map { it.id }.toSet())
                space.copy(tabs = space.tabs.map { tab ->
                    require(tab.page.url == START || Addresses.webUrl(tab.page.url) != null)
                    Tab(tab.id, tab.page, previous = if (tab.page.url == START) null else Addresses.home)
                })
            }
            require(spaces.any { it.id == session.state.spaceId })
            session.copy(state = session.state.copy(spaces = spaces))
        }.getOrElse { Session.fresh() }
    }
}
