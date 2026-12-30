package dev.mugi.browser.mock

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.mugi.browser.R
import dev.mugi.browser.ui.StartPageView
import dev.mugi.browser.ui.HoldLink
import dev.mugi.browser.contract.Action
import dev.mugi.browser.contract.Browser
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.BrowserState
import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.START
import dev.mugi.browser.contract.Tab
import dev.mugi.browser.contract.Theme
import kotlinx.coroutines.launch

private data class SiteMeta(
    val url: String,
    val name: String,
    val dark: Boolean,
    val bg: Color,
    val fg: Color,
    val logoSerif: Boolean,
    val logoWeight: FontWeight,
    val bodySerif: Boolean,
    val caption: String,
    val links: List<String>,
)

private val SITE_META = linkedMapOf(
    "forma.site" to SiteMeta(
        url = "forma.site", name = "Forma", dark = false,
        bg = Color(0xFFFFFFFF), fg = Color(0xFF0B0B0B),
        logoSerif = false, logoWeight = FontWeight.Bold, bodySerif = true,
        caption = "A house in quiet dialogue",
        links = listOf("arkmag.jp", "alpes.photo", "index.design"),
    ),
    "index.design" to SiteMeta(
        url = "index.design", name = "Index", dark = false,
        bg = Color(0xFFFFFFFF), fg = Color(0xFF0B0B0B),
        logoSerif = true, logoWeight = FontWeight.Bold, bodySerif = false,
        caption = "A platform for contemporary graphic culture",
        links = listOf("glyph.type", "forma.site"),
    ),
    "arkmag.jp" to SiteMeta(
        url = "arkmag.jp", name = "Ark", dark = false,
        bg = Color(0xFFF4F4F2), fg = Color(0xFF111111),
        logoSerif = true, logoWeight = FontWeight.Bold, bodySerif = true,
        caption = "The architecture of everyday life",
        links = listOf("forma.site", "yehang.cc"),
    ),
    "alpes.photo" to SiteMeta(
        url = "alpes.photo", name = "Alpes", dark = false,
        bg = Color(0xFFFFFFFF), fg = Color(0xFF0B0B0B),
        logoSerif = true, logoWeight = FontWeight.Bold, bodySerif = true,
        caption = "High places in monochrome",
        links = listOf("halfmoon.photo", "forma.site"),
    ),
    "glyph.type" to SiteMeta(
        url = "glyph.type", name = "Glyph", dark = false,
        bg = Color(0xFFECECEC), fg = Color(0xFF0B0B0B),
        logoSerif = false, logoWeight = FontWeight.SemiBold, bodySerif = false,
        caption = "Letters, seen slowly",
        links = listOf("index.design", "tide.report"),
    ),
    "tide.report" to SiteMeta(
        url = "tide.report", name = "Tide", dark = false,
        bg = Color(0xFFDFE5E6), fg = Color(0xFF0B0B0B),
        logoSerif = false, logoWeight = FontWeight.SemiBold, bodySerif = false,
        caption = "High water at one o’clock",
        links = listOf("alpes.photo", "glyph.type"),
    ),
    "yehang.cc" to SiteMeta(
        url = "yehang.cc", name = "夜航", dark = true,
        bg = Color(0xFF141414), fg = Color(0xFFDEDEDE),
        logoSerif = true, logoWeight = FontWeight.Bold, bodySerif = true,
        caption = "灯熄以后，船还在走",
        links = listOf("halfmoon.photo", "arkmag.jp"),
    ),
    "halfmoon.photo" to SiteMeta(
        url = "halfmoon.photo", name = "Half Moon", dark = true,
        bg = Color(0xFF000000), fg = Color(0xFFE6E6E6),
        logoSerif = false, logoWeight = FontWeight.Medium, bodySerif = false,
        caption = "Seven days old, one exposure",
        links = listOf("alpes.photo", "yehang.cc"),
    ),
)

private val TIDE_BARS = listOf(62, 74, 81, 79, 66, 47, 30, 19, 17, 26, 42, 60, 75, 83, 80, 67)

/** High-fidelity offline mock pages and thumbnails matching minimalist-android-browser-preview/src/lib/sites.tsx. */
class MockContent(private val browser: Browser) : BrowserContent {
    private val offsets = mutableMapOf<Long, Pair<Long, Int>>()

    @Composable
    override fun Viewport(
        tab: Tab,
        modifier: Modifier,
        onScroll: (Int, Int, Boolean) -> Unit,
        onImageHold: dev.mugi.browser.contract.OnImageHold,
        onLinkHold: (String, Offset) -> Unit,
    ) = key(tab.id, tab.revision) {
        val state by browser.state.collectAsState()
        val sysDark = isSystemInDarkTheme()
        val appDark = state.settings.theme == Theme.DARK || (state.settings.theme == Theme.SYSTEM && sysDark)
        val topPad = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()

        val initial = offsets[tab.id]?.takeIf { it.first == tab.revision }?.second ?: 0
        val scroll = rememberScrollState(initial)
        val notifyScroll by rememberUpdatedState(onScroll)
        val hold by rememberUpdatedState(onLinkHold)

        LaunchedEffect(scroll) {
            offsets.keys.retainAll(browser.state.value.spaces.flatMap { it.mru }.toSet())
            var last = scroll.value
            snapshotFlow { scroll.value to scroll.maxValue }.collect { (y, max) ->
                offsets[tab.id] = tab.revision to y
                notifyScroll(y, y - last, max > 0 && y >= max - 48)
                last = y
            }
        }

        val url = tab.page.url
        val site = SITE_META[url]

        when {
            url == START -> StartPageView(
                state = state,
                dark = appDark,
                topPad = topPad,
                scroll = scroll,
                modifier = modifier,
                onGo = { browser.dispatch(Action.Go(it)) },
                onRestore = { browser.dispatch(Action.Restore(it)) },
                onHold = hold,
            )

            site == null -> SearchOrOfflinePageView(
                page = tab.page,
                engine = state.settings.engine,
                dark = appDark,
                topPad = topPad,
                scroll = scroll,
                modifier = modifier,
                suggestions = browser.suggestions(tab.page.url.substringAfter("search:", "")),
                onGo = { browser.dispatch(Action.Go(it)) },
                onHold = hold,
            )

            else -> {
                val baseDensity = LocalDensity.current
                val zoom = state.settings.zoom / 100f
                CompositionLocalProvider(
                    LocalDensity provides Density(baseDensity.density, baseDensity.fontScale * zoom)
                ) {
                    EditorialSiteView(
                        site = site,
                        topPad = topPad,
                        scroll = scroll,
                        modifier = modifier,
                        onGo = { browser.dispatch(Action.Go(it)) },
                        onHold = hold,
                    )
                }
            }
        }
    }

    @Composable
    override fun Thumbnail(tab: Tab, modifier: Modifier) {
        val state by browser.state.collectAsState()
        val sysDark = isSystemInDarkTheme()
        val appDark = state.settings.theme == Theme.DARK || (state.settings.theme == Theme.SYSTEM && sysDark)
        val url = tab.page.url
        val site = SITE_META[url]

        if (site == null) {
            val fill = if (appDark) Color(0xFF2B2B2B) else Color(0xFFECECEC)
            val ink = if (appDark) Color(0xFFF4F4F4) else Color(0xFF0B0B0B)
            val mute = if (appDark) Color(0xFFA3A3A3) else Color(0xFF666666)
            Column(
                modifier = modifier.background(fill).padding(12.dp),
                verticalArrangement = Arrangement.Bottom,
            ) {
                if (url.startsWith("search:")) {
                    BasicText(
                        text = "搜索",
                        style = TextStyle(color = mute, fontSize = 11.sp, fontWeight = FontWeight.Medium),
                        modifier = Modifier.padding(bottom = 4.dp),
                    )
                }
                BasicText(
                    text = if (url == START) "新标签页" else tab.page.label,
                    style = TextStyle(
                        color = ink,
                        fontSize = 19.sp,
                        fontWeight = FontWeight.SemiBold,
                        lineHeight = 22.sp,
                        letterSpacing = (-0.4).sp,
                    ),
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            return
        }

        Column(modifier = modifier.background(site.bg)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(34.dp)
                    .padding(horizontal = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText(
                    text = site.name,
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 15.sp,
                        fontFamily = if (site.logoSerif) FontFamily.Serif else FontFamily.SansSerif,
                        fontWeight = site.logoWeight,
                        letterSpacing = (-0.4).sp,
                    ),
                    maxLines = 1,
                )
                HamburgerMark(color = site.fg, sizeDp = 11f)
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
            ) {
                SiteCover(site.url, Modifier.fillMaxSize())
            }
            BasicText(
                text = site.caption,
                style = TextStyle(
                    color = site.fg,
                    fontSize = 12.sp,
                    lineHeight = 14.5.sp,
                    fontFamily = if (site.bodySerif) FontFamily.Serif else FontFamily.SansSerif,
                ),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
            )
        }
    }
}

/* ---------- Shared Editorial Artwork ---------- */

@Composable
private fun HamburgerMark(color: Color, sizeDp: Float = 24f) {
    Canvas(modifier = Modifier.size(sizeDp.dp)) {
        val h = size.height * (1.8f / 24f)
        drawRect(color, Offset(0f, size.height * (4f / 24f)), Size(size.width, h))
        drawRect(color, Offset(0f, size.height * (11.1f / 24f)), Size(size.width, h))
        drawRect(color, Offset(0f, size.height * (18.2f / 24f)), Size(size.width, h))
    }
}

@Composable
private fun ShapesArtwork(modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        val w = size.width
        val h = size.height
        val s = minOf(w, h)
        drawRect(Color(0xFFF7F5EF))
        val orange = Color(0xFFE2682F)
        val p1 = Path().apply {
            val ox = w * 0.10f
            val oy = h * 0.06f
            val r = s * 0.52f
            moveTo(ox, oy)
            lineTo(ox + r, oy)
            arcTo(Rect(ox - r, oy - r, ox + r, oy + r), 0f, 90f, false)
            close()
        }
        drawPath(p1, orange)
        val p2 = Path().apply {
            val ox = w * 0.90f
            val oy = h * 0.94f
            val r = s * 0.52f
            moveTo(ox, oy)
            lineTo(ox - r, oy)
            arcTo(Rect(ox - r, oy - r, ox + r, oy + r), 180f, 90f, false)
            close()
        }
        drawPath(p2, orange)
    }
}

@Composable
private fun PosterArtwork(kind: Int, modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        val w = size.width
        val h = size.height
        val bg = when (kind) {
            0 -> Color(0xFFE2682F)
            1 -> Color(0xFF111111)
            else -> Color(0xFFF7F5EF)
        }
        drawRect(bg)
        when (kind) {
            0 -> {
                val cream = Color(0xFFF7F5EF)
                drawArc(cream, 180f, 180f, true, Offset(0f, h * 0.5f), Size(w, h))
                drawArc(cream, 180f, 180f, true, Offset(0f, 0f), Size(w, h))
            }
            1 -> {
                val cream = Color(0xFFF7F5EF)
                for (i in 0..3) {
                    val cx = w * (0.20f + i * 0.20f)
                    val r = w * ((4f + i * 7f) / 100f)
                    drawCircle(cream.copy(alpha = 0.35f + i * 0.15f), r, Offset(cx, h * 0.5f))
                }
            }
            else -> {
                val black = Color(0xFF111111)
                for (i in 0..4) {
                    val left = w * (i * 0.20f)
                    val top = h * ((80f - i * 18f) / 100f)
                    drawRect(black, Offset(left, top), Size(w * 0.20f + 1f, h - top))
                }
            }
        }
    }
}

@Composable
private fun GlyphArtwork(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier.background(Color(0xFFECECEC)),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            text = "g",
            style = TextStyle(
                color = Color(0xFF0B0B0B),
                fontSize = 112.sp,
                fontFamily = FontFamily.Serif,
            ),
        )
    }
}

@Composable
private fun TideArtwork(modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        drawRect(Color(0xFFDFE5E6))
        val w = size.width
        val h = size.height
        TIDE_BARS.forEachIndexed { i, v ->
            val x = w * ((8f + i * 5.35f) / 100f)
            val bw = w * (3.7f / 100f)
            val bh = h * (v / 100f)
            val top = h * ((92f - v) / 100f)
            drawRect(
                color = if (v == 83) Color(0xFF0B0B0B) else Color(0xFF7F9296),
                topLeft = Offset(x, top),
                size = Size(bw, bh),
            )
        }
    }
}

@Composable
private fun SiteCover(url: String, modifier: Modifier = Modifier) {
    when (url) {
        "forma.site" -> Image(painterResource(R.drawable.mock_forma), null, modifier, contentScale = ContentScale.Crop)
        "index.design" -> ShapesArtwork(modifier)
        "arkmag.jp" -> Image(painterResource(R.drawable.mock_ark), null, modifier, contentScale = ContentScale.Crop)
        "alpes.photo" -> Image(painterResource(R.drawable.mock_alpes), null, modifier, contentScale = ContentScale.Crop)
        "glyph.type" -> GlyphArtwork(modifier)
        "tide.report" -> TideArtwork(modifier)
        "yehang.cc" -> Box(modifier.background(Color(0xFF222222)), contentAlignment = Alignment.Center) {
            BasicText("夜", style = TextStyle(color = Color(0xFFDEDEDE), fontSize = 56.sp, fontFamily = FontFamily.Serif))
        }
        "halfmoon.photo" -> Image(painterResource(R.drawable.mock_moon), null, modifier, contentScale = ContentScale.Crop)
        else -> Box(modifier.background(Color(0xFFECECEC)))
    }
}

/* ---------- Editorial Site View ---------- */

@Composable
private fun EditorialSiteView(
    site: SiteMeta,
    topPad: Dp,
    scroll: ScrollState,
    modifier: Modifier,
    onGo: (String) -> Unit,
    onHold: (String, Offset) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val bodyFamily = if (site.bodySerif) FontFamily.Serif else FontFamily.SansSerif
    val logoFamily = if (site.logoSerif) FontFamily.Serif else FontFamily.SansSerif

    @Composable
    fun P(text: String, chineseEssay: Boolean = false) {
        BasicText(
            text = text,
            style = TextStyle(
                color = site.fg,
                fontSize = if (chineseEssay) 19.sp else 18.sp,
                lineHeight = if (chineseEssay) 37.sp else 28.sp,
                fontFamily = bodyFamily,
            ),
            modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp),
        )
    }

    @Composable
    fun H1(text: String, modifier: Modifier = Modifier) {
        BasicText(
            text = text,
            style = TextStyle(
                color = site.fg,
                fontSize = 44.sp,
                lineHeight = 46.sp,
                letterSpacing = (-1.1).sp,
                fontFamily = FontFamily.Serif,
            ),
            modifier = modifier.padding(start = 24.dp, end = 24.dp, top = 28.dp),
        )
    }

    @Composable
    fun Q(text: String) {
        BasicText(
            text = text,
            style = TextStyle(
                color = site.fg,
                fontSize = 31.sp,
                lineHeight = 36.sp,
                letterSpacing = (-0.5).sp,
                fontFamily = FontFamily.Serif,
            ),
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 52.dp),
        )
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(site.bg)
            .verticalScroll(scroll)
            .padding(top = topPad, bottom = 148.dp)
    ) {
        // Masthead
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(68.dp)
                .padding(start = 24.dp, end = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicText(
                text = site.name,
                style = TextStyle(
                    color = site.fg,
                    fontSize = 31.sp,
                    fontFamily = logoFamily,
                    fontWeight = site.logoWeight,
                    letterSpacing = (-0.9).sp,
                ),
            )
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clickable {
                        scope.launch { scroll.animateScrollTo(scroll.maxValue) }
                    },
                contentAlignment = Alignment.Center,
            ) {
                HamburgerMark(color = site.fg, sizeDp = 24f)
            }
        }

        when (site.url) {
            "forma.site" -> {
                Image(
                    painterResource(R.drawable.mock_forma), null,
                    Modifier.fillMaxWidth().aspectRatio(1f / 0.9f),
                    contentScale = ContentScale.Crop,
                )
                H1("A house in quiet dialogue")
                P("On the outskirts of Kyoto, a concrete house mediates between architecture and landscape. Defined by a restrained material palette and a sensitive response to its site, it offers a contemporary interpretation of Japan’s enduring spatial traditions of enclosure, transition, and light.")
                P("The approach is slow by design. A gravel path bends once around a boulder that was already there, then slips beneath a wall that seems to have no door until you are standing at it.")
                Q("Nothing was added that the garden had not already suggested.")
                Image(
                    painterResource(R.drawable.mock_forma_in), null,
                    Modifier.fillMaxWidth().aspectRatio(4f / 5f),
                    contentScale = ContentScale.Crop,
                )
                P("Inside, a single opening does the work of many windows. By mid-morning the light reaches the bench, by noon the floor, and by late afternoon it has left the room entirely.")
                P("The architects speak of the house as an instrument for noticing. There is little to look at, so you begin to look properly.")
            }

            "index.design" -> {
                ShapesArtwork(Modifier.fillMaxWidth().aspectRatio(1f))
                BasicText(
                    text = "A platform for contemporary graphic culture",
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 36.sp,
                        fontWeight = FontWeight.Medium,
                        lineHeight = 38.sp,
                        letterSpacing = (-1.2).sp,
                    ),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 32.dp),
                )
                P("Index collects posters, identities and printed matter from studios that still cut, fold and overprint. Every entry is shown whole, at size, and without commentary.")
                Spacer(Modifier.height(48.dp))
                Row(Modifier.fillMaxWidth()) {
                    PosterArtwork(0, Modifier.weight(1f).aspectRatio(1f))
                    PosterArtwork(1, Modifier.weight(1f).aspectRatio(1f))
                }
                Row(Modifier.fillMaxWidth()) {
                    PosterArtwork(2, Modifier.weight(1f).aspectRatio(1f))
                    PosterArtwork(0, Modifier.weight(1f).aspectRatio(1f))
                }
                P("This week’s selection looks at the quarter circle: the simplest shape that still knows which way it is facing.")
                Spacer(Modifier.height(24.dp))
                PosterArtwork(2, Modifier.fillMaxWidth().aspectRatio(1f))
            }

            "arkmag.jp" -> {
                H1("The architecture of everyday life", Modifier.padding(bottom = 32.dp))
                Image(
                    painterResource(R.drawable.mock_ark), null,
                    Modifier.fillMaxWidth().aspectRatio(1f),
                    contentScale = ContentScale.Crop,
                )
                P("The house on the corner has one large window and no opinion about it. Children pass on the way to school. The grass is cut twice a year.")
                P("We spent a week with the family who live here, recording where the shoes collect, which stair creaks, and how the kitchen fills with people who only came in for water.")
                Q("A plan is a guess about breakfast.")
                P("Good houses forgive. They let a desk become a table, a landing become a library, and a window become the place where someone always stands to take a call.")
                P("None of this appears in the drawings. All of it was made possible by them.")
            }

            "alpes.photo" -> {
                Image(
                    painterResource(R.drawable.mock_alpes), null,
                    Modifier.fillMaxWidth().aspectRatio(4f / 5f),
                    contentScale = ContentScale.Crop,
                )
                H1("High places in monochrome")
                P("Above the cloud line there is no colour to lose. Rock, snow and sky settle into a handful of greys, and the eye begins to sort them by weight.")
                P("These plates were made over four winters, always before sunrise, always from the same hut. The mountain did not move. Everything else did.")
                Image(
                    painterResource(R.drawable.mock_alpes), null,
                    Modifier
                        .padding(top = 48.dp)
                        .fillMaxWidth()
                        .aspectRatio(2f / 1f)
                        .graphicsLayer { scaleX = -1f },
                    contentScale = ContentScale.Crop,
                )
                P("Prints are made by hand on cotton paper, one size only.")
            }

            "glyph.type" -> {
                GlyphArtwork(Modifier.fillMaxWidth().aspectRatio(1f))
                BasicText(
                    text = "Letters, seen slowly",
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 42.sp,
                        fontWeight = FontWeight.SemiBold,
                        lineHeight = 42.sp,
                        letterSpacing = (-1.6).sp,
                    ),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 16.dp),
                )
                P("A lowercase g has more decisions in it than most logos. Two bowls, one link, one ear. Change any of them and the word sounds different.")
                Column(modifier = Modifier.padding(horizontal = 24.dp, vertical = 52.dp)) {
                    BasicText("Rags", style = TextStyle(site.fg, 76.sp, FontWeight.Light, fontFamily = FontFamily.Serif, lineHeight = 74.sp, letterSpacing = (-2.5).sp))
                    BasicText("Rags", style = TextStyle(site.fg, 76.sp, FontWeight.Normal, FontStyle.Italic, fontFamily = FontFamily.Serif, lineHeight = 74.sp, letterSpacing = (-2.5).sp))
                    BasicText("Rags", style = TextStyle(site.fg, 76.sp, FontWeight.Bold, fontFamily = FontFamily.Serif, lineHeight = 74.sp, letterSpacing = (-2.5).sp))
                }
                P("Set it large, step back, and read the white shapes first.")
                BasicText(
                    text = "ABCDEFGHIJKLMN OPQRSTUVWXYZ 0123456789 &?!",
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 38.sp,
                        fontWeight = FontWeight.Medium,
                        lineHeight = 44.sp,
                        letterSpacing = (-0.8).sp,
                    ),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 48.dp),
                )
            }

            "tide.report" -> {
                BasicText(
                    text = "High water at one o’clock",
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 42.sp,
                        fontWeight = FontWeight.SemiBold,
                        lineHeight = 42.sp,
                        letterSpacing = (-1.6).sp,
                    ),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp),
                )
                TideArtwork(Modifier.fillMaxWidth().aspectRatio(1f))
                P("The harbour fills twice today. The second high is the larger, arriving just after lunch and holding for most of an hour.")
                P("Boats drawing more than two metres should leave before four. After that the channel narrows quickly, and the next chance is after dark.")
                Q("Low water is when the harbour shows its drawing.")
                P("Wind stays light from the west. Expect a calm surface at slack water and a short chop on the ebb.")
            }

            "yehang.cc" -> {
                BasicText(
                    text = "灯熄以后，\n船还在走",
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 44.sp,
                        lineHeight = 56.sp,
                        fontFamily = FontFamily.Serif,
                    ),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 92.dp, bottom = 36.dp),
                )
                P("夜里十一点，船上的灯一盏一盏熄掉。发动机的声音原来一直都在，只是白天没有人听见。", chineseEssay = true)
                P("我靠着舷窗坐着。外面什么也看不清，只有水面偶尔亮一下，像有人在很远的地方翻过一页书。", chineseEssay = true)
                P("邻座的老人说，他年轻时坐这条线，要走两天一夜。那时候大家带着饭盒、毛线和没写完的信。现在三个小时就到了，反而没有人说话。", chineseEssay = true)
                Q("快，并不总能让人更早抵达。")
                P("后来他睡着了，手里还握着那张船票。我把窗帘拉上一半，留一半给月亮。", chineseEssay = true)
                P("靠岸时天还没亮。码头上有人举着一盏小灯，不知道在等谁。我从他身边走过去，他对我点了点头，好像我也是他等的人之一。", chineseEssay = true)
            }

            "halfmoon.photo" -> {
                Image(
                    painterResource(R.drawable.mock_moon), null,
                    Modifier.padding(top = 40.dp).fillMaxWidth().aspectRatio(1f),
                    contentScale = ContentScale.Crop,
                )
                BasicText(
                    text = "Seven days old, one exposure",
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 36.sp,
                        fontWeight = FontWeight.Medium,
                        lineHeight = 38.sp,
                        letterSpacing = (-1.2).sp,
                    ),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 64.dp),
                )
                P("Along the line between day and night the craters stand up. An hour later they have gone flat again.")
                Image(
                    painterResource(R.drawable.mock_moon), null,
                    Modifier.padding(top = 24.dp).fillMaxWidth().aspectRatio(4f / 5f),
                    contentScale = ContentScale.Crop,
                )
                P("Photographed from a rooftop with a borrowed telescope and a very patient neighbour.")
            }
        }

        Spacer(Modifier.height(72.dp))
        site.links.forEach { targetUrl ->
            val target = SITE_META[targetUrl] ?: return@forEach
            HoldLink(
                url = targetUrl,
                onGo = onGo,
                onHold = onHold,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp),
            ) {
                BasicText(
                    text = target.name,
                    style = TextStyle(
                        color = site.fg,
                        fontSize = 30.sp,
                        fontFamily = if (target.logoSerif) FontFamily.Serif else FontFamily.SansSerif,
                        fontWeight = target.logoWeight,
                        letterSpacing = (-0.8).sp,
                    ),
                )
            }
        }
    }
}

/* ---------- Search / Offline Fallback Page ---------- */

@Composable
private fun SearchOrOfflinePageView(
    page: Page,
    engine: String,
    dark: Boolean,
    topPad: Dp,
    scroll: ScrollState,
    modifier: Modifier,
    suggestions: List<Page>,
    onGo: (String) -> Unit,
    onHold: (String, Offset) -> Unit,
) {
    val paper = if (dark) Color(0xFF161616) else Color(0xFFFFFFFF)
    val ink = if (dark) Color(0xFFF4F4F4) else Color(0xFF0B0B0B)
    val mute = if (dark) Color(0xFFA3A3A3) else Color(0xFF666666)
    val isSearch = page.url.startsWith("search:")

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(paper)
            .verticalScroll(scroll)
            .padding(top = topPad + 40.dp, bottom = 144.dp)
    ) {
        if (isSearch) {
            val engineIcon = when (engine) {
                "Google" -> R.drawable.ic_engine_google
                "Bing" -> R.drawable.ic_engine_bing
                "DuckDuckGo" -> R.drawable.ic_engine_ddg
                "百度" -> R.drawable.ic_engine_baidu
                else -> null
            }
            Row(
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (engineIcon != null) {
                    Icon(
                        painter = painterResource(engineIcon),
                        contentDescription = null,
                        tint = mute,
                        modifier = Modifier.size(16.dp),
                    )
                }
                BasicText(
                    text = engine,
                    style = TextStyle(color = mute, fontSize = 15.sp, fontWeight = FontWeight.Medium),
                )
            }
        }

        BasicText(
            text = page.label,
            style = TextStyle(
                color = ink,
                fontSize = 40.sp,
                fontWeight = FontWeight.SemiBold,
                lineHeight = 44.sp,
                letterSpacing = (-1.2).sp,
            ),
            modifier = Modifier.padding(start = 24.dp, end = 24.dp, bottom = 32.dp),
        )

        if (isSearch) {
            if (suggestions.isNotEmpty()) {
                suggestions.forEach { hit ->
                    HoldLink(
                        url = hit.url,
                        onGo = onGo,
                        onHold = onHold,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 16.dp),
                    ) {
                        Column {
                            BasicText(
                                text = hit.title,
                                style = TextStyle(color = ink, fontSize = 20.sp, fontWeight = FontWeight.Medium, lineHeight = 26.sp),
                            )
                            BasicText(
                                text = hit.url,
                                style = TextStyle(color = ink.copy(alpha = 0.65f), fontSize = 15.sp),
                                modifier = Modifier.padding(top = 4.dp),
                            )
                        }
                    }
                }
            } else {
                BasicText(
                    text = "没有找到结果。换个词试试，例如 house。",
                    style = TextStyle(color = ink, fontSize = 18.sp, lineHeight = 28.sp),
                    modifier = Modifier.padding(horizontal = 24.dp),
                )
            }
        } else {
            BasicText(
                text = "无法打开这个网址。预览未连接网络，只能访问内置的示例网页。",
                style = TextStyle(color = ink, fontSize = 18.sp, lineHeight = 28.sp),
                modifier = Modifier.padding(horizontal = 24.dp),
            )
        }
    }
}
