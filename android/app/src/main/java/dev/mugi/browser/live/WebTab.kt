package dev.mugi.browser.live

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.widget.Toast
import android.graphics.Bitmap
import android.graphics.Rect
import android.view.PixelCopy
import android.view.MotionEvent
import android.net.Uri
import android.view.View
import android.webkit.*
import androidx.compose.ui.geometry.Offset
import androidx.webkit.WebViewCompat
import dev.mugi.browser.contract.*
import java.io.ByteArrayInputStream

internal class WebTab(
    private val activity: Activity,
    val space: Long,
    val id: Long,
    private val browser: LiveBrowser,
    private val actions: WebActions,
    private val capture: (Long, Bitmap) -> Unit,
    private val previewInset: () -> Int?,
    private val crashed: (Boolean) -> Unit,
    private val progress: (Int?) -> Unit = {},
) {
    val view = WebView(activity)
    private var released = false
    private var failed = false
    private var lastVisit: String? = null
    private var touch = Offset.Zero
    var imageHold: OnImageHold? = null
    var hold: ((String, Offset) -> Unit)? = null
    var scroll: ((Int, Int, Boolean) -> Unit)? = null
    private val mobileUA: String

    @SuppressLint("SetJavaScriptEnabled", "ClickableViewAccessibility")
    private fun configure() {
        with(view.settings) {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            setSupportZoom(true)
            builtInZoomControls = true
            displayZoomControls = false
            useWideViewPort = true
            loadWithOverviewMode = true
        }
        view.setOnTouchListener { _, event ->
            if (event.actionMasked == MotionEvent.ACTION_DOWN) {
                val location = IntArray(2)
                view.getLocationInWindow(location)
                touch = Offset(location[0] + event.x, location[1] + event.y)
            }
            false
        }
        view.setOnLongClickListener {
            val hit = view.hitTestResult
            val image = hit.type == WebView.HitTestResult.IMAGE_TYPE ||
                hit.type == WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE
            val link = if (hit.type == WebView.HitTestResult.IMAGE_TYPE) null else hit.extra?.let(Addresses::webUrl)
            if (image && imageHold != null) {
                val point = touch
                val url = view.url
                // Linked images have two distinct targets. The hit test alone can return the href.
                val handler = android.os.Handler(view.context.mainLooper) { message ->
                    if (active() && view.url == url) {
                        val data = message.data
                        val href = data.getString("url")?.let(Addresses::webUrl) ?: link
                        val src = data.getString("src")?.let(Addresses::webUrl)
                            ?: if (hit.type == WebView.HitTestResult.IMAGE_TYPE) hit.extra?.let(Addresses::webUrl) else null
                        imageHold?.invoke(point, href, HeldImage(src) {
                            if (active() && url == view.url) view.visibleImage(point) else null
                        })
                    }
                    true
                }
                view.requestFocusNodeHref(handler.obtainMessage())
                return@setOnLongClickListener true
            }
            if (hit.type == WebView.HitTestResult.SRC_ANCHOR_TYPE && link != null && hold != null) {
                hold?.invoke(link, touch)
                true
            } else false
        }
        view.setOnScrollChangeListener { _, _, y, _, old ->
            scroll?.invoke(y, y - old, !view.canScrollVertically(1))
            schedulePreview()
        }
        view.setDownloadListener { url, ua, disposition, mime, _ ->
            if (active()) actions.download(url, disposition, mime, ua)
        }
        view.webViewClient = Client()
        view.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView, newProgress: Int) {
                if (!released && !failed) progress(newProgress)
            }

            override fun onReceivedIcon(view: WebView, icon: Bitmap?) {
                if (!released && icon != null) view.url?.let { SiteIcons.put(space, it, icon) }
            }

            override fun onShowFileChooser(
                webView: WebView, callback: ValueCallback<Array<Uri>>, params: FileChooserParams,
            ): Boolean = active() && actions.choose(callback, params)

            override fun onShowCustomView(custom: View, callback: CustomViewCallback) {
                if (active()) actions.fullscreen(custom, callback) else callback.onCustomViewHidden()
            }

            override fun onHideCustomView() = actions.exitFullscreen()

            override fun onReceivedTitle(view: WebView, title: String?) {
                if (running && !released && !failed && view.progress == 100 && !titleQueued) {
                    titleQueued = true
                    view.postDelayed(refreshTitle, 500)
                }
            }
        }
        settings(browser.state.value.settings)
    }

    init {
        if (space != 1L) WebViewCompat.setProfile(view, "mugi-$space")
        mobileUA = view.settings.userAgentString
        configure()
    }

    private fun active() = !released && running && view.isShown && browser.state.value.current.id == id

    fun settings(prefs: Settings) {
        val ua = if (prefs.desktop) mobileUA.replace(Regex("Linux; Android[^)]*"), "X11; Linux x86_64")
            .replace(" Mobile", "") else mobileUA
        if (view.settings.userAgentString != ua) view.settings.userAgentString = ua
        if (view.settings.textZoom != prefs.zoom) view.settings.textZoom = prefs.zoom
    }

    private var titleQueued = false
    private val refreshTitle = Runnable {
        titleQueued = false
        if (!released && running && !failed && view.progress == 100) {
            val url = view.url?.let(Addresses::webUrl) ?: return@Runnable
            browser.updateTitle(space, id, url, view.title)
        }
    }

    private fun cancelTitle() {
        view.removeCallbacks(refreshTitle)
        titleQueued = false
    }

    private var running = true

    fun setRunning(value: Boolean) {
        if (running == value || released) return
        running = value
        if (value) {
            view.onResume()
            schedulePreview()
        } else {
            view.removeCallbacks(preview)
            cancelTitle()
            view.onPause()
        }
    }

    fun resumePage() {
        schedulePreview()
        view.post {
            if (!released && view.progress == 100) report(if (failed) PageLoad.FAILED else PageLoad.COMPLETE)
        }
    }

    private fun report(load: PageLoad, record: Boolean = false) {
        if (released) return
        val url = view.url?.let(Addresses::webUrl) ?: return
        val stack = view.copyBackForwardList()
        fun entry(delta: Int): Page? {
            val at = stack.currentIndex + delta
            if (at !in 0 until stack.size) return null
            val item = stack.getItemAtIndex(at) ?: return null
            return item.url?.let(Addresses::webUrl)?.let { Addresses.page(it, item.title) }
        }
        val visit = record && lastVisit != url
        browser.report(space, id, url, if (load == PageLoad.COMPLETE) view.title else null,
            load, entry(-1), entry(1), visit)
        if (visit) lastVisit = url
    }

    private fun openApp(uri: Uri) {
        val parsed = if (uri.scheme == "intent") {
            runCatching { Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME) }.getOrNull() ?: return
        } else Intent(Intent.ACTION_VIEW, uri)
        val target = parsed.data ?: return
        if (!appSchemeAllowed(target.scheme, parsed.`package` != null) ||
            parsed.`package` == activity.packageName) return
        // Never forward flags, components, selectors or extras supplied by a site.
        val safe = Intent(Intent.ACTION_VIEW, target).addCategory(Intent.CATEGORY_BROWSABLE)
            .setPackage(parsed.`package`)
        if (runCatching { activity.startActivity(safe) }.isFailure) {
            val fallback = parsed.getStringExtra("browser_fallback_url")?.let(Addresses::webUrl)
            if (fallback != null) view.loadUrl(fallback)
            else Toast.makeText(activity, "没有可打开此链接的应用", Toast.LENGTH_SHORT).show()
        }
    }

    private inner class Client : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            if (!request.isForMainFrame || Addresses.webUrl(request.url.toString()) != null) return false
            if (active() && request.hasGesture()) openApp(request.url)
            return true
        }

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            previewVersion++
            view.removeCallbacks(preview)
            cancelTitle()
            failed = false
            progress(view.progress)
            lastVisit = null
            report(PageLoad.LOADING)
        }

        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
            if (!failed) report(if (view.progress == 100) PageLoad.COMPLETE else PageLoad.LOADING, view.progress == 100)
        }

        override fun onPageFinished(view: WebView, url: String) {
            if (released || url != view.url || failed) return
            progress(100)
            report(PageLoad.COMPLETE, true)
            schedulePreview()
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame) {
                failed = true
                if (!released) progress(null)
                report(PageLoad.FAILED)
            }
        }

        override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, response: WebResourceResponse) {
            if (request.isForMainFrame && response.statusCode >= 400) {
                failed = true
                if (!released) progress(null)
                report(PageLoad.FAILED)
            }
        }

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            if (!released) crashed(detail.didCrash())
            return true
        }

        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            if (request.isForMainFrame || !browser.state.value.settings.adblock) return null
            val host = request.url.host?.lowercase() ?: return null
            if (blocked.none { host == it || host.endsWith(".$it") }) return null
            return WebResourceResponse("text/plain", "UTF-8", ByteArrayInputStream(byteArrayOf()))
        }
    }

    private val preview = Runnable { snapshot() }
    private var previewVersion = 0L
    fun schedulePreview() {
        if (released || !running) return
        previewVersion++
        view.removeCallbacks(preview)
        view.postDelayed(preview, 420)
    }

    private fun snapshot() {
        val inset = previewInset() ?: return
        if (!active() || actions.isFullscreen || !view.hasWindowFocus()) return
        // Copy the already composed frame above the floating dock. Calling
        // WebView.draw(bitmapCanvas) forces a second, software render after scroll.
        val window = activity.window
        val pos = IntArray(2)
        view.getLocationInWindow(pos)
        val rect = Rect(pos[0], pos[1], pos[0] + view.width, pos[1] + view.height)
        if (!rect.intersect(0, 0, window.decorView.width, window.decorView.height - inset)) return
        val scale = minOf(360f / rect.width(), 720f / rect.height(), 1f)
        val bitmap = Bitmap.createBitmap((rect.width() * scale).toInt().coerceAtLeast(1),
            (rect.height() * scale).toInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
        val version = previewVersion
        try {
            PixelCopy.request(window, rect, bitmap, { result ->
                if (result == PixelCopy.SUCCESS && version == previewVersion && active() &&
                    previewInset() == inset && !actions.isFullscreen) capture(id, bitmap)
            }, view.handler)
        } catch (_: IllegalArgumentException) {
            // The window surface may have been destroyed while going to background.
        }
    }

    fun release() {
        released = true
        cancelTitle()
        view.removeCallbacks(preview)
        hold = null
        imageHold = null
        scroll = null
        (view.parent as? android.view.ViewGroup)?.removeView(view)
        view.postDelayedDestroy()
    }

    private fun WebView.postDelayedDestroy() {
        if (!isAttachedToWindow) destroy()
        else addOnAttachStateChangeListener(object : android.view.View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: android.view.View) = Unit
            override fun onViewDetachedFromWindow(v: android.view.View) {
                removeOnAttachStateChangeListener(this)
                android.os.Handler(context.mainLooper).post { destroy() }
            }
        })
    }

    companion object {
        private val blocked = setOf("doubleclick.net", "googlesyndication.com", "google-analytics.com",
            "googletagmanager.com", "googleadservices.com", "adservice.google.com", "adsystem.com",
            "amazon-adsystem.com", "criteo.com", "scorecardresearch.com", "hm.baidu.com", "pos.baidu.com")
    }
}
