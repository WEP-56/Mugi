package dev.mugi.browser.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.*
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import androidx.compose.ui.zIndex
import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.Space
import dev.mugi.browser.live.SiteIcons
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.abs

internal fun deckIndices(count: Int, front: Int): List<Int> =
    List(minOf(4, count)) { (front + it) % count }

internal fun pageDomain(page: Page) = cardHost(page.url).removePrefix("www.")
    .ifEmpty { if (page.url.startsWith("search:")) "搜索" else page.label }

@Composable
internal fun SiteBadge(space: Long, page: Page, side: Dp, ink: Color) {
    val host = remember(page.url) { cardHost(page.url) }
    val favicon = remember(space, host) { SiteIcons.get(space, host) }
    if (favicon != null) {
        Image(favicon.asImageBitmap(), null, Modifier.size(side))
    } else {
        Box(Modifier.size(side).clip(RoundedCornerShape(30)).background(ink.copy(alpha = .11f)),
            contentAlignment = Alignment.Center) {
            Text(pageDomain(page).take(1).uppercase(), color = ink, fontSize = (side.value * .65f).sp,
                fontWeight = FontWeight.Bold, maxLines = 1)
        }
    }
}

@Composable
internal fun BookmarkDeck(
    space: Space, pages: List<Page>, select: (String) -> Unit,
    onGo: (String) -> Unit, onHold: (String, androidx.compose.ui.geometry.Offset) -> Unit,
) {
    val front = pages.indexOfFirst { it.url == space.frontBookmark }.coerceAtLeast(0)
    val visible = deckIndices(pages.size, front)
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val quiet = LocalQuietMotion.current
    val drag = rememberSpringFloat(0f)
    val threshold = with(density) { 36.dp.toPx() }
    fun choose(index: Int) {
        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        select(pages[index].url)
    }
    BoxWithConstraints(
        Modifier.widthIn(max = 520.dp).fillMaxWidth()
            .draggable(rememberDraggableState { delta ->
                drag.snap((drag.value + delta).coerceIn(-threshold * 2, threshold * 2))
            }, Orientation.Vertical, enabled = pages.size > 1,
                onDragStopped = { velocity ->
                    val distance = drag.value
                    if (abs(distance) >= threshold || abs(velocity) > threshold * 16) {
                        val direction = if ((if (abs(distance) >= threshold) distance else velocity) < 0) 1 else -1
                        choose(Math.floorMod(front + direction, pages.size))
                    }
                    drag.go(0f, Motion.Move, quiet)
                })
    ) {
        val height = maxWidth * (9f / 16f)
        val step = (height * .19f).coerceIn(29.dp, 43.dp)
        val top = step * visible.lastIndex
        val cardWidth = maxWidth
        Spacer(Modifier.height(height + top))
        visible.forEachIndexed { depth, index ->
            val page = pages[index]
            key(space.id, page.url) {
                val level = rememberSpringTo(depth.toFloat(), Motion.Move)
                val shape = RoundedCornerShape(12.dp)
                val card = Modifier.fillMaxWidth().height(height)
                    .zIndex(4f - depth)
                    .graphicsLayer {
                        val d = level.value
                        val shift = drag.value * if (depth == 0) .56f else .08f
                        translationY = top.toPx() - step.toPx() * d + shift
                        transformOrigin = TransformOrigin(.5f, 0f)
                        val scale = 1f - d * .067f - (if (depth == 0) abs(drag.value / threshold) * .023f else 0f)
                        scaleX = scale
                        scaleY = scale
                        rotationZ = if (depth == 0) drag.value / threshold * .9f else 0f
                    }
                    .shadow(if (depth == 0) 12.dp else 4.dp, shape)
                    .clip(shape)
                HoldLink(page.url, { if (depth == 0) onGo(it) else choose(index) }, onHold, card) {
                    CardFace(space.id, page, index, pages.size, cardWidth, level)
                }
            }
        }
    }
}

@Composable
private fun CardFace(space: Long, page: Page, index: Int, count: Int, width: Dp, level: SpringFloat) {
    val assets = LocalContext.current.assets
    val host = remember(page.url) { cardHost(page.url) }
    val icon = remember(space, host) { SiteIcons.get(space, host) }
    val art by produceState<CardArt?>(null, page.url, icon) {
        value = withContext(Dispatchers.Default) { CardCovers.load(assets, page.url, icon) }
    }
    val ink = art?.let { Color(it.foreground) } ?: Color.White
    val secondary = art?.let { Color(it.secondary) } ?: ink
    val domain = remember(page) { pageDomain(page) }
    val title = art?.title ?: remember(page) {
        val brand = domain.substringBefore('.')
        val first = page.title.substringBefore(" · ").substringBefore(" - ").substringBefore(": ").trim()
        when {
            first.equals(domain, true) || first.startsWith("http") || first.length > 18 ->
                brand.replaceFirstChar { it.uppercase() }
            else -> first.ifEmpty { brand }
        }
    }
    val pad = width / 16
    val size = (width.value * .119f).coerceIn(26f, 54f)
    Box(Modifier.fillMaxSize().background(Color(0xff27282b))) {
        art?.let { Image(it.image.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds) }
        Column(Modifier.padding(start = pad, top = pad).width(width * .3375f)
            .graphicsLayer { alpha = (1f - level.value * 2f).coerceIn(0f, 1f) }) {
            BasicText(title, style = androidx.compose.ui.text.TextStyle(color = ink,
                fontWeight = FontWeight.ExtraBold, letterSpacing = (-.7f).sp),
                autoSize = TextAutoSize.StepBased(14.sp, size.sp, 1.sp),
                maxLines = if (' ' in title) 2 else 1, overflow = TextOverflow.Ellipsis)
            BasicText(domain, style = androidx.compose.ui.text.TextStyle(color = secondary),
                autoSize = TextAutoSize.StepBased(10.sp, (size * .39f).sp, .5.sp),
                maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text((index + 1).toString().padStart(2, '0') + " / " + count.toString().padStart(2, '0'),
            color = secondary, fontSize = 11.sp, letterSpacing = .6.sp,
            modifier = Modifier.align(Alignment.BottomStart).padding(start = pad, bottom = pad))
        Row(Modifier.padding(horizontal = pad).height((width * .114f).coerceIn(34.dp, 50.dp))
            .graphicsLayer { alpha = level.value.coerceIn(0f, 1f) },
            horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
            SiteBadge(space, page, 18.dp, ink)
            Text(title, color = ink, fontSize = 15.sp, fontWeight = FontWeight.SemiBold,
                maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Box(Modifier.matchParentSize().border(1.dp, Color.White.copy(alpha = .19f), RoundedCornerShape(12.dp)))
    }
}
