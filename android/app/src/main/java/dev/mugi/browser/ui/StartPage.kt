package dev.mugi.browser.ui

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.Canvas
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.mugi.browser.R
import dev.mugi.browser.contract.BrowserState
import dev.mugi.browser.contract.Page

/* ---------- Hold-to-Preview Link Wrapper ---------- */

@Composable
internal fun HoldLink(
    url: String,
    onGo: (String) -> Unit,
    onHold: (String, Offset) -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    val latestGo by rememberUpdatedState(onGo)
    val latestHold by rememberUpdatedState(onHold)
    var origin by remember(url) { mutableStateOf(Offset.Zero) }

    Box(
        modifier = modifier
            .onGloballyPositioned { coords ->
                if (coords.isAttached) origin = coords.positionInWindow()
            }
            .pointerInput(url) {
                detectTapGestures(
                    onTap = { latestGo(url) },
                    onLongPress = { pos ->
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        latestHold(url, origin + pos)
                    },
                )
            }
    ) {
        content()
    }
}

internal const val HOME_ADDRESS_TOP = 92f

@Composable
internal fun HomeSearch(color: Color, open: () -> Unit) {
    Row(Modifier.fillMaxSize().clickable(onClick = open).padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        Canvas(Modifier.size(18.dp)) {
            drawCircle(color, size.width * .35f, Offset(size.width * .41f, size.height * .41f),
                style = Stroke(1.8.dp.toPx()))
            drawLine(color, Offset(size.width * .67f, size.height * .67f),
                Offset(size.width * .94f, size.height * .94f), 1.8.dp.toPx(), StrokeCap.Round)
        }
        BasicText("搜索或输入网址", style = TextStyle(color = color, fontSize = 16.sp), maxLines = 1)
    }
}

internal class StartActions(
    val settings: () -> Unit, val bookmarks: () -> Unit, val history: () -> Unit,
    val address: () -> Unit, val select: (String) -> Unit,
    val scan: () -> Unit,
    val downloads: () -> Unit = {},
)

internal val LocalStartActions = staticCompositionLocalOf<StartActions> { error("Missing start page actions") }

@Composable
internal fun StartPageView(
    state: BrowserState,
    dark: Boolean,
    topPad: Dp,
    scroll: ScrollState,
    modifier: Modifier,
    onGo: (String) -> Unit,
    onRestore: (Long) -> Unit,
    onHold: (String, Offset) -> Unit,
) {
    val paper = if (dark) Color(0xFF161616) else Color.White
    val ink = if (dark) Color(0xFFF4F4F4) else Color(0xFF101012)
    val mute = ink.copy(alpha = .62f)
    val actions = LocalStartActions.current
    val recent = remember(state.history, state.bookmarks) {
        val saved = state.bookmarks.map(Page::url).toSet()
        state.history.filterNot { it.page.url in saved }.take(4)
    }

    @Composable
    fun Heading(text: String, open: () -> Unit) {
        BasicText(text, style = TextStyle(color = mute, fontSize = 16.sp, fontWeight = FontWeight.SemiBold),
            modifier = Modifier.fillMaxWidth().clickable(onClick = open).padding(vertical = 14.dp))
    }

    @Composable
    fun Entry(page: Page) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            SiteBadge(state.spaceId, page, 26.dp, ink)
            Column {
                BasicText(page.title, style = TextStyle(color = ink, fontSize = 16.sp, fontWeight = FontWeight.Medium),
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
                BasicText(pageDomain(page), style = TextStyle(color = mute, fontSize = 14.sp),
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }

    Column(modifier.fillMaxSize().background(paper).verticalScroll(scroll)
        .padding(start = EDGE_DP.dp, end = EDGE_DP.dp, top = topPad, bottom = 128.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().height(HOME_ADDRESS_TOP.dp), verticalAlignment = Alignment.CenterVertically) {
            BasicText(state.space.emoji, style = TextStyle(fontSize = 35.sp))
            BasicText(state.space.name, modifier = Modifier.weight(1f).padding(horizontal = 8.dp),
                style = TextStyle(color = ink, fontSize = 36.sp, fontWeight = FontWeight.Bold),
                maxLines = 1, overflow = TextOverflow.Ellipsis)
            Box(Modifier.size(44.dp).clip(RoundedCornerShape(16.dp)).clickable(onClick = actions.scan),
                contentAlignment = Alignment.Center) {
                Icon(MugiIcons.Scan, "扫一扫", tint = ink, modifier = Modifier.size(21.dp))
            }
            Box(Modifier.size(44.dp).clip(RoundedCornerShape(16.dp)).clickable(onClick = actions.downloads),
                contentAlignment = Alignment.Center) {
                Icon(MugiIcons.Download, "下载", tint = ink, modifier = Modifier.size(21.dp))
            }
            Box(Modifier.size(44.dp).clip(RoundedCornerShape(16.dp)).clickable(onClick = actions.settings),
                contentAlignment = Alignment.Center) {
                Icon(MugiIcons.Settings2, "设置", tint = ink, modifier = Modifier.size(21.dp))
            }
        }
        // BrowserScreen places the single shared address control in this slot.
        Spacer(Modifier.height((KEY_DP + 16).dp))
        Heading("书签", actions.bookmarks)
        if (state.bookmarks.isEmpty()) {
            Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
                .background(ink.copy(alpha = .045f)).clickable(onClick = actions.address).padding(20.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Icon(MugiIcons.Bookmark, null, tint = mute)
                BasicText("打开网页，点「更多」收藏到卡包", style = TextStyle(color = mute, fontSize = 14.sp))
            }
        } else {
            BookmarkDeck(state.space, state.bookmarks, actions.select, onGo, onHold)
        }
        if (state.closed.isNotEmpty()) {
            Spacer(Modifier.height(22.dp))
            Heading("最近关闭", actions.history)
            state.closed.take(3).forEach { closed ->
                Box(Modifier.fillMaxWidth().clickable { onRestore(closed.tab.id) }) { Entry(closed.tab.page) }
            }
        }
        if (recent.isNotEmpty()) {
            Spacer(Modifier.height(18.dp))
            Heading("最近浏览", actions.history)
            recent.forEach { visit ->
                HoldLink(visit.page.url, onGo, onHold, Modifier.fillMaxWidth()) { Entry(visit.page) }
            }
        }
    }
}


