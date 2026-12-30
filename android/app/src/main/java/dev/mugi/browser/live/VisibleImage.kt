package dev.mugi.browser.live

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Rect
import android.webkit.WebView
import androidx.compose.ui.geometry.Offset
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import kotlin.coroutines.resume
import kotlin.math.roundToInt

// The page supplies geometry only. Never fetch an image URL or read across origins.
internal suspend fun WebView.visibleImage(point: Offset): Bitmap? {
    if (width <= 0 || height <= 0) return null
    val pos = IntArray(2)
    getLocationInWindow(pos)
    val x = (point.x - pos[0]) / width
    val y = (point.y - pos[1]) / height
    val script = """
        (() => {
          const v = visualViewport, w = v.width, h = v.height;
          const el = document.elementFromPoint($x*w, $y*h);
          if (!el || el.tagName !== 'IMG') return null;
          const r = el.getBoundingClientRect();
          return [r.left/w, r.top/h, r.right/w, r.bottom/h];
        })()
    """.trimIndent()
    val bounds = withTimeoutOrNull(1000) {
        suspendCancellableCoroutine<String> { cont ->
            evaluateJavascript(script) { if (cont.isActive) cont.resume(it) }
        }
    } ?: return null
    if (!isAttachedToWindow || !isShown || bounds.length > 256) return null
    val values = runCatching { JSONArray(bounds) }.getOrNull() ?: return null
    if (values.length() != 4) return null
    // Do not silently copy or share a cropped image.
    if (values.optDouble(0) * width < -1 || values.optDouble(1) * height < -1 ||
        values.optDouble(2) * width > width + 1 || values.optDouble(3) * height > height + 1) return null
    fun px(i: Int, size: Int) = (values.getDouble(i).coerceIn(0.0, 1.0) * size).roundToInt()
    val rect = Rect(px(0, width), px(1, height), px(2, width), px(3, height))
    if (!rect.contains((x * width).toInt(), (y * height).toInt())) return null
    val scale = minOf(1f, 1600f / maxOf(rect.width(), rect.height()))
    val bitmap = Bitmap.createBitmap((rect.width() * scale).roundToInt().coerceAtLeast(1),
        (rect.height() * scale).roundToInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
    // One explicit scan, independent of the floating menu and camera dialog.
    val canvas = Canvas(bitmap)
    canvas.scale(scale, scale)
    canvas.translate(-rect.left.toFloat() - scrollX, -rect.top.toFloat() - scrollY)
    draw(canvas)
    return bitmap
}
