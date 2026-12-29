package dev.mugi.browser.ui

import android.content.res.AssetManager
import android.graphics.*
import android.util.LruCache
import com.caverock.androidsvg.SVG
import org.json.JSONObject
import java.net.URI
import kotlin.math.*
import kotlin.random.Random

internal fun cardHost(url: String): String =
    runCatching { URI(if ("://" in url) url else "https://$url").host?.lowercase() }.getOrNull().orEmpty()

internal fun cardFile(host: String, files: Set<String>): String? {
    var domain = host
    while ('.' in domain) {
        for (ext in listOf("svg", "webp")) {
            val file = "$domain.$ext"
            if (file in files) return file
        }
        domain = domain.substringAfter('.')
    }
    return null
}

internal data class CardArt(val image: Bitmap, val title: String?, val foreground: Int, val secondary: Int)

/** Immutable bundled art. Decode off the UI thread and bound memory to a few visible decks. */
internal object CardCovers {
    private const val W = 960
    private const val H = 540
    private val cache = LruCache<String, CardArt>(8)
    fun trim() = cache.trimToSize(2)

    private var files: Set<String>? = null
    private var catalog = CardCatalog(emptyList())
    private var ink = JSONObject()
    private val paper by lazy {
        val random = Random(73)
        val pixels = IntArray(W * H) {
            val noise = random.nextInt(-18, 19)
            val value = if (noise > 0) 255 else 0
            Color.argb(abs(noise), value, value, value)
        }
        Bitmap.createBitmap(pixels, W, H, Bitmap.Config.ARGB_8888)
    }

    @Synchronized
    fun load(assets: AssetManager, url: String, icon: Bitmap?): CardArt {
        if (files == null) {
            files = assets.list("cards").orEmpty().toSet()
            catalog = runCatching {
                assets.open("cards/manifest.json").bufferedReader().use { CardCatalog.read(it) }
            }.getOrDefault(CardCatalog(emptyList()))
            ink = runCatching {
                assets.open("cards/ink.json").bufferedReader().use { JSONObject(it.readText()) }
            }.getOrDefault(JSONObject())
        }
        val host = cardHost(url)
        val design = catalog.find(url)
        val file = design?.artwork ?: cardFile(host, files.orEmpty())
        val accent by lazy { accent(host, icon) }
        val key = file ?: "$host:$accent"
        cache.get(key)?.let { return it }
        val art = Bitmap.createBitmap(W, H, Bitmap.Config.ARGB_8888)
        val drawn = file != null && runCatching {
            val canvas = Canvas(art)
            assets.open("cards/$file").use { stream ->
                if (file.endsWith(".svg")) {
                    val svg = SVG.getFromInputStream(stream)
                    // Absolute root dimensions otherwise override the bitmap viewport.
                    svg.setDocumentWidth(W.toFloat())
                    svg.setDocumentHeight(H.toFloat())
                    svg.renderToCanvas(canvas)
                } else {
                    val bitmap = requireNotNull(BitmapFactory.decodeStream(stream))
                    canvas.drawBitmap(bitmap, null, Rect(0, 0, W, H), Paint(Paint.FILTER_BITMAP_FLAG))
                }
            }
        }.isSuccess
        val canvas = Canvas(art)
        if (!drawn) generate(canvas, host, accent)
        val palette = design?.takeIf { drawn }
        val foreground = when {
            palette != null -> Color.parseColor(palette.foreground)
            drawn && ink.optString(file!!.substringBeforeLast('.')) == "light" -> Color.WHITE
            drawn && ink.optString(file!!.substringBeforeLast('.')) == "dark" -> Color.rgb(19, 19, 21)
            Color.luminance(art.getPixel(110, 100)) < .22f -> Color.WHITE
            else -> Color.rgb(19, 19, 21)
        }
        val secondary = palette?.let { Color.parseColor(it.secondary) }
            ?: Color.argb(222, Color.red(foreground), Color.green(foreground), Color.blue(foreground))
        canvas.drawBitmap(paper, 0f, 0f, null)
        art.prepareToDraw()
        return CardArt(art, design?.name, foreground, secondary).also { cache.put(key, it) }
    }

    private fun accent(host: String, icon: Bitmap?): Int {
        var best = 0f
        var color = Color.HSVToColor(floatArrayOf(Math.floorMod(host.hashCode(), 360).toFloat(), .56f, .78f))
        if (icon != null) {
            val hsv = FloatArray(3)
            for (x in 0 until icon.width step 2) for (y in 0 until icon.height step 2) {
                val pixel = icon.getPixel(x, y)
                if (Color.alpha(pixel) < 160) continue
                Color.colorToHSV(pixel, hsv)
                val score = .1f + hsv[1] * hsv[2] - hsv[2] * .08f
                if (score > best) {
                    best = score
                    color = pixel
                }
            }
        }
        return color
    }

    private fun generate(canvas: Canvas, host: String, accent: Int) {
        val hsv = FloatArray(3)
        Color.colorToHSV(accent, hsv)
        val pale = host.hashCode() and 1 == 0 && hsv[2] > .32f
        fun tone(s: Float, v: Float) = Color.HSVToColor(floatArrayOf(hsv[0], hsv[1] * s, v))
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.shader = LinearGradient(0f, 0f, 940f, 540f,
            if (pale) tone(.09f, 1f) else tone(.66f, .18f),
            if (pale) tone(.48f, .94f) else tone(.92f, .53f), Shader.TileMode.CLAMP)
        canvas.drawPaint(paint)
        paint.shader = null
        paint.color = if (pale) tone(.94f, .47f) else tone(.15f, 1f)
        val initial = host.removePrefix("www.").take(1).uppercase().ifEmpty { "M" }
        paint.typeface = Typeface.create("sans-serif-black", Typeface.BOLD)
        paint.textAlign = Paint.Align.CENTER
        paint.textSize = 634f
        paint.textScaleX = min(1f, 520f / paint.measureText(initial))
        canvas.save()
        canvas.clipRect(410, 100, W, H)
        canvas.rotate(-12f, 747f, 355f)
        val glyph = Path()
        paint.getTextPath(initial, 0, initial.length, 740f, 600f, glyph)
        canvas.clipPath(glyph)
        for (y in 70..620 step 8) for (x in 372..1030 step 8) {
            val r = 2.6f + 1.4f * sin(x * .012f + y * .009f)
            canvas.drawCircle(x.toFloat(), y.toFloat(), r, paint)
        }
        canvas.restore()
    }
}
