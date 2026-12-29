package dev.mugi.browser.live

import android.graphics.Bitmap
import android.os.Bundle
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
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.webkit.ProfileStore
import dev.mugi.browser.contract.*
import dev.mugi.browser.ui.LocalMugiPalette
import dev.mugi.browser.ui.StartPageView

internal class WebContent(
    private val activity: ComponentActivity,
    private val browser: LiveBrowser,
    private val actions: WebActions,
) : BrowserContent, WebHost, DefaultLifecycleObserver {
    private val views = linkedMapOf<Long, WebTab>()
    private val frozen = linkedMapOf<Long, Bundle>()
    private val images = mutableStateMapOf<Long, ImageBitmap>()
    private var appliedSettings: Settings? = null
    private val previewOrder = linkedSetOf<Long>()
    private var owners = emptyMap<Long, Long>()
    private var generation by mutableIntStateOf(0)

    override fun usesWebView(tab: Tab) = tab.page.url != START
    override fun preview(tab: Tab) = images[tab.id]
    private var previewInset: Int? = null
    override fun setPreviewBottomInset(px: Int?) {
        if (previewInset == px) return
        previewInset = px
        if (px != null) views[browser.state.value.current.id]?.schedulePreview()
    }

    fun attach() {
        browser.host = this
        activity.lifecycle.addObserver(this)
        sync(browser.state.value)
    }

    override fun onPause(owner: LifecycleOwner) { views.values.forEach { it.view.onPause() } }
    override fun onResume(owner: LifecycleOwner) { views.values.forEach { it.view.onResume() } }

    fun dispose() {
        activity.lifecycle.removeObserver(this)
        browser.host = null
        actions.dispose()
        views.values.forEach { it.release() }
        views.clear()
        images.clear()
        frozen.clear()
    }

    private fun cache(id: Long, bitmap: Bitmap) {
        images[id] = bitmap.asImageBitmap().also { it.prepareToDraw() }
        previewOrder.remove(id)
        previewOrder.add(id)
        if (previewOrder.size > 18) {
            val oldest = previewOrder.first()
            images.remove(oldest)
            previewOrder.remove(oldest)
        }
    }

    override fun discard(id: Long) {
        views.remove(id)?.release()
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
        if (appliedSettings != state.settings) {
            views.values.forEach { it.settings(state.settings) }
            appliedSettings = state.settings
        }
    }

    private fun acquire(tab: Tab, space: Long): WebTab {
        views.remove(tab.id)?.let {
            views[tab.id] = it
            it.resumePage()
            return it
        }
        while (views.size >= 5) {
            val old = views.values.firstOrNull { !it.view.isAttachedToWindow } ?: break
            val bundle = Bundle()
            if (old.view.saveState(bundle) != null) {
                frozen[old.id] = bundle
                if (frozen.size > 12) frozen.remove(frozen.keys.first())
            }
            views.remove(old.id)
            old.release()
        }
        val instance = WebTab(activity, space, tab.id, browser, actions, ::cache, { previewInset }) {
            views.remove(tab.id)?.release()
            generation++
        }
        views[tab.id] = instance
        val saved = frozen.remove(tab.id)
        if (saved == null || instance.view.restoreState(saved) == null) {
            instance.view.loadUrl(tab.page.url)
        }
        return instance
    }

    override fun navigate(id: Long, action: Action) {
        val view = views[id]?.view ?: return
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
                          onLinkHold: (String, Offset) -> Unit) {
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
                },
                onRelease = {
                    val owner = it.tag as? WebTab
                    if (owner != null && owner.view.parent === it) {
                        owner.scroll = null
                        owner.hold = null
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
