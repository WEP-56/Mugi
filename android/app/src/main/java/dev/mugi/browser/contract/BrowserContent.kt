package dev.mugi.browser.contract

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.ImageBitmap

/** One live viewport. Cards and transitions must always use Thumbnail. */
interface BrowserContent {
    fun usesWebView(tab: Tab): Boolean = false
    /** Transient WebView progress (0..100). Never persisted with session history. */
    fun loadingProgress(tab: Tab): Int? = null
    fun preview(tab: Tab): ImageBitmap? = null
    /** Null blocks window capture while controls cover the page. */
    fun setPreviewBottomInset(px: Int?) {}

    @Composable
    fun Viewport(
        tab: Tab,
        modifier: Modifier = Modifier,
        onScroll: (yPx: Int, deltaPx: Int, atEnd: Boolean) -> Unit = { _, _, _ -> },
        onLinkHold: (url: String, positionInWindow: Offset) -> Unit = { _, _ -> },
    )

    @Composable
    fun Thumbnail(tab: Tab, modifier: Modifier = Modifier)
}
