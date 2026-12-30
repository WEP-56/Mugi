package dev.mugi.browser.live

import android.app.ActivityManager
import android.content.ComponentCallbacks2
import android.graphics.Bitmap
import android.os.Bundle
import android.os.Handler
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.util.Consumer
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.webkit.ProfileStore
import dev.mugi.browser.contract.*
import dev.mugi.browser.ui.CardCovers
import dev.mugi.browser.ui.LocalMugiPalette
import dev.mugi.browser.ui.StartPageView

internal class WebContent(
    private val activity: ComponentActivity,
    private val browser: LiveBrowser,
    private val actions: WebActions,
) : BrowserContent, WebHost, DefaultLifecycleObserver {
    private val views = linkedMapOf<Long, WebTab>()
    private val frozen = linkedMapOf<Long, Bundle>()
    private val progress = mutableStateMapOf<Long, Int>()
    private val images = mutableStateMapOf<Long, ImageBitmap>()
    private var appliedSettings: Settings? = null
    private val previewOrder = linkedSetOf<Long>()
    private var owners = emptyMap<Long, Long>()
    private var generation by mutableIntStateOf(0)

    private val handler = Handler(activity.mainLooper)
    private val sleepers = mutableMapOf<Long, Runnable>()
    private var foreground by mutableStateOf(false)
    private val lowRam = activity.getSystemService(ActivityManager::class.java).isLowRamDevice
    private val viewLimit = if (lowRam) 2 else 3
    private val previewLimit = if (lowRam) 6 else 18
    private val lastCrash = mutableMapOf<Long, Long>()
    private val trimListener = Consumer<Int> { level ->
        if (level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN) {
            trimPreviews(if (level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) 0 else 2)
            CardCovers.trim()
        }
        if (level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) {
            val current = browser.state.value.current
            views.values.toList().filter { it.id != current.id || current.page.url == START }.forEach(::freeze)
        }
    }
    private var lastReload: Pair<Long, Long>? = null

    override fun saveImage(tab: Tab, url: String) {
        val view = views[tab.id]?.view ?: return
        actions.download(url, null, null, view.settings.userAgentString)
    }

    override fun find(tab: Tab, query: String, result: (Int, Int) -> Unit) {
        val view = views[tab.id]?.view ?: return
        view.setFindListener { index, count, done ->
            if (done) result(if (count == 0) 0 else index + 1, count)
        }
        view.findAllAsync(query)
    }

    override fun nextMatch(tab: Tab, forward: Boolean) {
        views[tab.id]?.view?.findNext(forward)
    }

    override fun clearFind(tab: Tab) {
        views[tab.id]?.view?.apply {
            setFindListener(null)
            clearMatches()
        }
    }

    override fun usesWebView(tab: Tab) = tab.page.url != START
    override fun loadingProgress(tab: Tab) = progress[tab.id]
    override fun preview(tab: Tab) = images[tab.id]
    private var previewInset: Int? = null
    override fun setPreviewBottomInset(px: Int?) {
        if (previewInset == px) return
        previewInset = px
        if (px != null) views[browser.state.value.current.id]?.schedulePreview()
    }

    fun attach() {
        browser.host = this
        activity.addOnTrimMemoryListener(trimListener)
        activity.lifecycle.addObserver(this)
        sync(browser.state.value)
    }

    // Timers are process-wide. Never pause them for an individual tab or a transient dialog.
    override fun onStop(owner: LifecycleOwner) {
        if (!activity.isFinishing) views.values.firstOrNull()?.view?.pauseTimers()
    }

    override fun onStart(owner: LifecycleOwner) {
        views.values.firstOrNull()?.view?.resumeTimers()
    }

    override fun onPause(owner: LifecycleOwner) {
        foreground = false
        updateActivity(browser.state.value.current)
    }

    override fun onResume(owner: LifecycleOwner) {
        foreground = true
        updateActivity(browser.state.value.current)
    }

    private fun updateActivity(current: Tab) {
        for ((id, page) in views) {
            val selected = id == current.id && current.page.url != START
            page.setRunning(selected && foreground)
            if (selected) {
                cancelSleep(id)
            } else if (id !in sleepers) {
                val sleep = Runnable {
                    sleepers.remove(id)
                    val now = browser.state.value.current
                    if (views[id] === page && (now.id != id || now.page.url == START)) freeze(page)
                }
                sleepers[id] = sleep
                handler.postDelayed(sleep, 60_000)
            }
        }
    }

    private fun cancelSleep(id: Long) {
        sleepers.remove(id)?.let(handler::removeCallbacks)
    }

    private fun freeze(page: WebTab) {
        cancelSleep(page.id)
        val bundle = Bundle()
        if (page.view.saveState(bundle) != null) {
            frozen[page.id] = bundle
            if (frozen.size > 12) frozen.remove(frozen.keys.first())
        }
        progress.remove(page.id)
        views.remove(page.id)
        page.release()
    }

    fun dispose() {
        activity.removeOnTrimMemoryListener(trimListener)
        activity.lifecycle.removeObserver(this)
        views.values.firstOrNull()?.view?.resumeTimers()
        handler.removeCallbacksAndMessages(null)
        sleepers.clear()
        browser.host = null
        actions.dispose()
        views.values.forEach { it.release() }
        views.clear()
        images.clear()
        progress.clear()
        frozen.clear()
    }

    private fun cache(id: Long, bitmap: Bitmap) {
        images[id] = bitmap.asImageBitmap().also { it.prepareToDraw() }
        previewOrder.remove(id)
        previewOrder.add(id)
        trimPreviews(previewLimit)
    }

    private fun trimPreviews(limit: Int) {
        while (previewOrder.size > limit) {
            val oldest = previewOrder.first()
            images.remove(oldest)
            previewOrder.remove(oldest)
        }
    }

    override fun discard(id: Long) {
        lastCrash.remove(id)
        cancelSleep(id)
        views.remove(id)?.release()
        progress.remove(id)
        images.remove(id)
        previewOrder.remove(id)
        frozen.remove(id)
    }

    override fun sync(state: BrowserState) {
        val spaces = state.spaces.associateBy { it.id }
        val updated = state.spaces.flatMap { space -> space.tabs.map { it.id to space.id } }.toMap()
        for ((id, home) in owners) {
            if (updated[id] == home) continue
            discard(id)
        }
        for (home in owners.values.distinct()) {
            if (home !in spaces) SiteIcons.clear(home)
            if (home != 1L && home !in spaces && state.spaceLimit > 1) {
                activity.window.decorView.post { runCatching { ProfileStore.getInstance().deleteProfile("mugi-$home") } }
            }
        }
        owners = updated
        updateActivity(state.current)
        if (appliedSettings != state.settings) {
            views.values.forEach { it.settings(state.settings) }
            appliedSettings = state.settings
        }
    }

    private fun acquire(tab: Tab, space: Long): WebTab {
        cancelSleep(tab.id)
        views.remove(tab.id)?.let {
            views[tab.id] = it
            it.setRunning(foreground)
            it.resumePage()
            return it
        }
        while (views.size >= viewLimit) freeze(views.values.first())
        val instance = WebTab(activity, space, tab.id, browser, actions, ::cache, { previewInset },
            crashed = { didCrash -> rendererGone(tab.id, didCrash) },
            progress = { value ->
                if (value == null) progress.remove(tab.id) else progress[tab.id] = value
            },
        )
        // The last renderer may have exited while the whole app was stopped.
        if (views.isEmpty() && foreground) instance.view.resumeTimers()
        views[tab.id] = instance
        updateActivity(tab)
        val saved = frozen.remove(tab.id)
        if (saved == null || instance.view.restoreState(saved) == null) {
            instance.view.loadUrl(tab.page.url)
        }
        return instance
    }

    private fun rendererGone(id: Long, didCrash: Boolean) {
        val previous = lastCrash[id]
        discard(id)
        val current = browser.state.value.current
        if (current.id != id || current.page.url == START) return
        actions.exitFullscreen()
        val now = SystemClock.elapsedRealtime()
        val repeat = previous != null && now - previous < 15_000
        android.util.Log.w("MugiWebView", "Renderer lost: crash=$didCrash foreground=$foreground repeat=$repeat")
        if (repeat) {
            browser.interruptPage(id)
        } else {
            lastCrash[id] = now
            generation++
        }
    }

    override fun navigate(id: Long, action: Action) {
        val view = views[id]?.view
        if (action == Action.Reload) {
            val now = SystemClock.elapsedRealtime()
            val previous = lastReload
            if (view == null || previous != null && previous.first == id && now - previous.second < 5000) {
                lastReload = null
                discard(id)
                generation++
                return
            }
            lastReload = id to now
        } else lastReload = null
        if (view == null) return
        when (action) {
            is Action.Go -> view.loadUrl(action.url)
            Action.Back -> view.goBack()
            Action.Forward -> view.goForward()
            Action.Reload -> view.reload()
            else -> Unit
        }
    }

    @OptIn(ExperimentalLayoutApi::class)
    @Composable
    override fun Viewport(tab: Tab, modifier: Modifier, onScroll: (Int, Int, Boolean) -> Unit,
                          onImageHold: OnImageHold, onLinkHold: (String, Offset) -> Unit) {
        val state by browser.state.collectAsState()
        val palette = LocalMugiPalette.current
        val top = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
        if (tab.page.url == START) {
            val scroll = key(tab.id) { rememberScrollState() }
            val notify by rememberUpdatedState(onScroll)
            LaunchedEffect(scroll) {
                var last = scroll.value
                snapshotFlow { scroll.value }.collect {
                    notify(it, it - last, !scroll.canScrollForward)
                    last = it
                }
            }
            StartPageView(state = state, dark = palette.dark, topPad = top, scroll = scroll, modifier = modifier,
                onGo = { browser.dispatch(Action.Go(it)) },
                onRestore = { browser.dispatch(Action.Restore(it)) }, onHold = onLinkHold)
            return
        }
        if (state.spaceId != 1L && state.spaceLimit == 1) {
            Box(modifier, contentAlignment = Alignment.Center) {
                BasicText("请更新系统 WebView 以访问独立空间", style = TextStyle(palette.ink, 16.sp))
            }
            return
        }
        if (tab.load == PageLoad.INTERRUPTED) {
            Column(modifier.background(palette.paper), verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally) {
                BasicText("网页多次停止响应", style = TextStyle(palette.ink, 18.sp))
                Spacer(Modifier.height(16.dp))
                BasicText("重新加载", Modifier.clickable { browser.dispatch(Action.Reload) }.padding(16.dp),
                    style = TextStyle(palette.ink, 16.sp))
            }
            return
        }
        // Do not spin up a replacement renderer until the Activity is visible again.
        if (!foreground && tab.id !in views) return
        key(state.spaceId, generation) {
            AndroidView(
                // Keep the underlay at its normal size while WebChromeClient owns fullscreen.
                modifier = modifier.windowInsetsPadding(WindowInsets.systemBarsIgnoringVisibility),
                factory = { FrameLayout(it) },
                update = { host ->
                    val previous = host.tag as? WebTab
                    val owner = if (previous?.id == tab.id && previous.view.parent === host) previous
                    else {
                        val next = acquire(tab, state.spaceId)
                        // Keep the last page attached for Alt-Tab. Bound the host to two
                        // children, even when the user cycles through many live tabs.
                        previous?.scroll = null
                        previous?.hold = null
                        previous?.imageHold = null
                        previous?.view?.visibility = View.INVISIBLE
                        for (i in host.childCount - 1 downTo 0) {
                            val child = host.getChildAt(i)
                            if (child !== next.view && child !== previous?.view) host.removeViewAt(i)
                        }
                        if (next.view.parent !== host) {
                            (next.view.parent as? ViewGroup)?.removeView(next.view)
                            host.addView(next.view, FrameLayout.LayoutParams(-1, -1))
                        }
                        next.view.visibility = View.VISIBLE
                        host.tag = next
                        next
                    }
                    owner.scroll = onScroll
                    owner.hold = onLinkHold
                    owner.imageHold = onImageHold
                },
                onRelease = {
                    val owner = it.tag as? WebTab
                    if (owner != null && owner.view.parent === it) {
                        owner.scroll = null
                        owner.hold = null
                        owner.imageHold = null
                    }
                    it.removeAllViews()
                },
            )
        }
    }

    @Composable
    override fun Thumbnail(tab: Tab, modifier: Modifier) {
        val palette = LocalMugiPalette.current
        val image = images[tab.id]
        if (image != null && tab.page.url != START) {
            Image(image, null, modifier, contentScale = ContentScale.Crop, alignment = Alignment.TopCenter)
        } else {
            Box(modifier.background(palette.paper).padding(12.dp), contentAlignment = Alignment.Center) {
                BasicText(tab.page.label, style = TextStyle(palette.ink, 15.sp), maxLines = 2)
            }
        }
    }
}
