package dev.mugi.browser.live

import android.os.Bundle
import android.util.Log
import android.view.MotionEvent
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.activity.ComponentActivity

/** Manual device checks using production WebTab callbacks with a local document. */
class SmokeActivity : ComponentActivity() {
    private val actions = WebActions(this)
    private lateinit var tab: WebTab

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val browser = LiveBrowser(Session.fresh(), false) {}
        val state = browser.state.value
        tab = WebTab(this, state.spaceId, state.current.id, browser, actions, { _, _ -> }, { null }, { finish() })
        // Match the real viewport, which leaves the system bars outside the WebView.
        val host = FrameLayout(this)
        host.addView(tab.view, FrameLayout.LayoutParams(-1, -1))
        ViewCompat.setOnApplyWindowInsetsListener(host) { container, insets ->
            val bars = insets.getInsetsIgnoringVisibility(WindowInsetsCompat.Type.systemBars())
            container.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }
        setContentView(host)
        val html = """
            <meta name="viewport" content="width=device-width">
            <style>
              body{font:18px sans-serif;padding:16px}
              button,a,input{display:block;font:inherit;max-width:100%;margin:20px 0;padding:8px}
              section:fullscreen{background:#124;color:white;padding:48px}
            </style>
            <h2>Mugi · WebView</h2>
            <input type=file accept="image/*">
            <input type=file multiple>
            <a href="/test.txt">Download prompt</a>
            <button onclick="document.querySelector('section').requestFullscreen()">Fullscreen</button>
            <section>Web content</section>
            <script>
              document.addEventListener("fullscreenchange", () => {
                document.querySelector("section").textContent = document.fullscreenElement
                  ? "Fullscreen active" : "Fullscreen closed";
              });
            </script>
        """.trimIndent()
        // Serve both documents in process. The attachment response exercises the download listener.
        tab.view.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse {
                if (request.url.path == "/test.txt") {
                    Log.i("MugiSmoke", "Serving attachment")
                    return WebResourceResponse("application/octet-stream", null, 200, "OK",
                        mapOf("Content-Disposition" to "attachment; filename=test.txt"),
                        "offline".byteInputStream())
                }
                return WebResourceResponse("text/html", "UTF-8", html.byteInputStream())
            }
        }
        tab.view.loadUrl("https://mugi.invalid/")
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_UP) {
            tab.view.postDelayed({
                if (!isDestroyed) tab.view.evaluateJavascript("document.querySelector('section').textContent") {
                    Log.i("MugiSmoke", it.orEmpty())
                }
            }, 600)
        }
        return super.dispatchTouchEvent(event)
    }

    override fun onDestroy() {
        actions.dispose()
        tab.release()
        super.onDestroy()
    }
}
