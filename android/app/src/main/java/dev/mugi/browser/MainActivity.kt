package dev.mugi.browser

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.*
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.webkit.WebViewFeature
import dev.mugi.browser.live.*
import dev.mugi.browser.mock.MockBrowser
import dev.mugi.browser.mock.MockContent
import dev.mugi.browser.ui.BrowserScreen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal sealed interface ExternalEvent {
    val id: Long
    data class OpenUrl(val url: String, override val id: Long) : ExternalEvent
    /** Shared HTML / bookmark / archive / text document handed over by another app. */
    data class ScanImage(val uri: Uri, override val id: Long) : ExternalEvent
    data class ImportFile(val uri: Uri, val label: String, override val id: Long) : ExternalEvent
}

internal class BrowserModel(app: Application) : AndroidViewModel(app) {
    private val store = SessionStore(app, viewModelScope)
    var guide by mutableStateOf(if (store.guideSeen) null else MockBrowser(scope = viewModelScope))
        private set
    var live by mutableStateOf<LiveBrowser?>(null)
        private set

    private var eventSeq = 1L
    private var lastViewKey: String? = null
    private var lastViewAt = 0L
    private val mutablePending = MutableStateFlow<ExternalEvent?>(null)
    val pendingEvent = mutablePending.asStateFlow()
    private val mutableOpenImport = MutableStateFlow<String?>(null)
    val openImportText = mutableOpenImport.asStateFlow()

    init {
        viewModelScope.launch {
            val saved = withContext(Dispatchers.IO) { store.read() }
            val profiles = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
            live = LiveBrowser(saved, profiles, store::save)
        }
    }

    fun replay() { guide = MockBrowser(scope = viewModelScope) }
    fun finish() {
        store.finishGuide()
        guide = null
    }

    /** Handle ACTION_VIEW, ACTION_SEND (URL text or file) from system/other apps. */
    fun handleIntent(intent: Intent?) {
        intent ?: return
        val now = System.currentTimeMillis()
        when (intent.action) {
            Intent.ACTION_VIEW -> {
                val raw = intent.dataString
                val url = ExternalLinks.fromViewData(raw) ?: return
                val key = "view:$url"
                // Ignore duplicate delivery (rotation / repeated onNewIntent within 4s).
                if (key == lastViewKey && now - lastViewAt < 4000) return
                lastViewKey = key
                lastViewAt = now
                if (guide != null) finish()
                mutablePending.value = ExternalEvent.OpenUrl(url, eventSeq++)
            }
            Intent.ACTION_SEND -> {
                val stream = intent.streamUri()
                if (stream != null) {
                    val label = stream.lastPathSegment ?: "共享文件"
                    if (guide != null) finish()
                    mutablePending.value = if (intent.type?.startsWith("image/") == true) {
                        if (stream.scheme != "content") return
                        ExternalEvent.ScanImage(stream, eventSeq++)
                    } else ExternalEvent.ImportFile(stream, label, eventSeq++)
                } else {
                    val text = intent.getStringExtra(Intent.EXTRA_TEXT)
                    val urls = ExternalLinks.fromSharedText(text)
                    if (urls.isNotEmpty()) {
                        val key = "send:${urls.first()}"
                        if (key == lastViewKey && now - lastViewAt < 4000) return
                        lastViewKey = key
                        lastViewAt = now
                        if (guide != null) finish()
                        mutablePending.value = ExternalEvent.OpenUrl(urls.first(), eventSeq++)
                    } else if (!text.isNullOrBlank()) {
                        // Plain text bookmark snippets / CSV shared via text
                        if (guide != null) finish()
                        mutableOpenImport.value = text.take(1024 * 1024)
                    }
                }
            }
        }
        intent.data = null
        intent.removeExtra(Intent.EXTRA_STREAM)
        intent.removeExtra(Intent.EXTRA_TEXT)
    }

    @Suppress("DEPRECATION")
    private fun Intent.streamUri(): Uri? {
        val direct = if (android.os.Build.VERSION.SDK_INT >= 33) {
            getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        } else {
            getParcelableExtra(Intent.EXTRA_STREAM)
        }
        if (direct != null) return direct
        if (action == Intent.ACTION_SEND_MULTIPLE) {
            val list = if (android.os.Build.VERSION.SDK_INT >= 33) {
                getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("UNCHECKED_CAST")
                getSerializableExtra(Intent.EXTRA_STREAM) as? ArrayList<Uri>
            }
            return list?.firstOrNull()
        }
        return null
    }

    fun consumePending() { mutablePending.value = null }
    fun consumeImportText() { mutableOpenImport.value = null }

    /**
     * Open external URL sensibly into existing tabs/space:
     *  - Reuse an existing tab with the exact URL in any space (activates its space too).
     *  - Reuse the current tab if it is still on the empty new-tab page.
     *  - Otherwise open a foreground tab next to the current one (never clobber current page).
     */
    fun openExternalUrl(browser: LiveBrowser, url: String) {
        val clean = ExternalLinks.fromViewData(url) ?: return
        val s = browser.state.value
        val existing = s.spaces.firstNotNullOfOrNull { sp -> sp.tabs.firstOrNull { it.page.url == clean } }
        when {
            existing != null -> browser.dispatch(dev.mugi.browser.contract.Action.Activate(existing.id))
            s.current.page.url == dev.mugi.browser.contract.START -> browser.dispatch(dev.mugi.browser.contract.Action.Go(clean))
            else -> browser.dispatch(dev.mugi.browser.contract.Action.NewTab(clean))
        }
    }
}

class MainActivity : ComponentActivity() {
    private val model by viewModels<BrowserModel>()
    private lateinit var webActions: WebActions

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Must be created right after super.onCreate(): base context is attached and
        // lifecycle is still CREATED, so WebActions can register ActivityResult launchers.
        webActions = WebActions(this)
        enableEdgeToEdge()
        model.handleIntent(intent)
        setContent {
            val live = model.live
            val pages = live?.let { remember(it) { WebContent(this, it, webActions) } }
            DisposableEffect(pages) {
                pages?.attach()
                onDispose { pages?.dispose() }
            }
            val demo = model.guide
            if (demo != null) {
                val state by demo.state.collectAsStateWithLifecycle()
                val content = remember(demo) { MockContent(demo) }
                LaunchedEffect(state.guideSeen) { if (state.guideSeen) model.finish() }
                BrowserScreen(state, demo, content, model::replay)
            } else if (live != null && pages != null) {
                val state by live.state.collectAsStateWithLifecycle()
                val pending by model.pendingEvent.collectAsStateWithLifecycle()
                val importText by model.openImportText.collectAsStateWithLifecycle()
                BrowserScreen(
                    state, live, pages, model::replay,
                    externalEvent = pending,
                    onConsumeExternal = model::consumePending,
                    sharedImportText = importText,
                    onConsumeSharedImportText = model::consumeImportText,
                    onOpenExternalUrl = { url -> model.openExternalUrl(live, url) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        model.handleIntent(intent)
    }
}
