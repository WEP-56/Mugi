package dev.mugi.browser.live

import android.graphics.Bitmap
import android.net.Uri
import android.util.LruCache

/** WebView-provided icons only. Never fetch favicons outside the current profile. */
internal object SiteIcons {
    private val icons = LruCache<Pair<Long, String>, Bitmap>(128)

    fun put(space: Long, url: String, icon: Bitmap) {
        val host = Uri.parse(url).host?.lowercase() ?: return
        if (icon.isRecycled) return
        val side = minOf(96, icon.width, icon.height)
        val scaled = Bitmap.createScaledBitmap(icon, side, side, true)
        icons.put(space to host, scaled.copy(Bitmap.Config.ARGB_8888, false) ?: return)
    }

    fun get(space: Long, host: String) = icons.get(space to host)

    fun clear(space: Long) {
        icons.snapshot().keys.filter { it.first == space }.forEach { icons.remove(it) }
    }
}
