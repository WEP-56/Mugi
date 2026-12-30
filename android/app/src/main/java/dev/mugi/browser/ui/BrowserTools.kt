package dev.mugi.browser.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.Settings
import dev.mugi.browser.contract.Tab
import kotlinx.coroutines.delay

internal enum class Tool { DRAWER, FIND, QR, SCAN }

internal fun Context.copyText(value: String) {
    getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Mugi", value))
    if (android.os.Build.VERSION.SDK_INT < 33) Toast.makeText(this, "已复制", Toast.LENGTH_SHORT).show()
}

@Composable
internal fun BrowserTools(
    tool: Tool?, tab: Tab, content: BrowserContent, page: GraphicsLayer,
    dark: Boolean, settings: Settings, sharedImage: ScanSource?,
    onTool: (Tool?) -> Unit, onSettings: (Settings) -> Unit,
    onHand: () -> Unit, onOpen: (String) -> Unit,
) {
    val context = LocalContext.current
    val url = tab.page.url
    val web = content.usesWebView(tab)
    val close = { onTool(null) }
    var picked by remember { mutableStateOf<Uri?>(null) }
    val album = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) {
            picked = uri
            onTool(Tool.SCAN)
        }
    }
    LaunchedEffect(tool) { if (tool != Tool.SCAN) picked = null }
    val duration = if (settings.quiet) 0 else 195
    Box(Modifier.fillMaxSize().zIndex(38f), contentAlignment = Alignment.BottomCenter) {
        AnimatedVisibility(tool == Tool.DRAWER, enter = fadeIn(tween(duration)), exit = fadeOut(tween(duration))) {
            Box(Modifier.fillMaxSize().background(Color.Black.copy(.23f))
                .clickable(remember { MutableInteractionSource() }, indication = null, onClick = close))
        }
        AnimatedVisibility(tool == Tool.DRAWER, enter = slideInVertically(tween(duration)) { it },
            exit = slideOutVertically(tween(duration)) { it }) {
            val palette = paletteOf(dark)
            val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding().value + 12f
            Box(Modifier.padding(start = 10.dp, end = 10.dp, bottom = bottom.dp)
                .fillMaxWidth().clip(RoundedCornerShape(28.dp))
                .background(palette.paper.copy(.52f))
                .pointerInput(Unit) {
                    var offset = 0f
                    detectVerticalDragGestures(onDragStart = { offset = 0f },
                        onDragEnd = { if (offset > 36.dp.toPx()) close() }) { _, dy -> offset += dy }
                }) {
                Box(Modifier.matchParentSize()) { KeyGlass(page, dark, 28f, 1f, { 10f }, { bottom }) }
                Box(Modifier.matchParentSize().background(palette.paper.copy(.68f)))
                Column(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 10.dp),
                    horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.size(34.dp, 4.dp).background(palette.ink.copy(.22f), RoundedCornerShape(2.dp)))
                    Spacer(Modifier.height(8.dp))
                    Row(Modifier.fillMaxWidth()) {
                        Cell("页内查找", MugiIcons.Find, palette, web) { onTool(Tool.FIND) }
                        Cell("分享", MugiIcons.Share, palette, web) {
                            close()
                            context.shareLink(url, tab.page.title)
                        }
                        Cell("复制网址", MugiIcons.Copy, palette, web) { close(); context.copyText(url) }
                        Cell("二维码", MugiIcons.Qr, palette, web) { onTool(Tool.QR) }
                        Cell("扫一扫", MugiIcons.Scan, palette) { onTool(Tool.SCAN) }
                    }
                    Row(Modifier.fillMaxWidth()) {
                        Cell("桌面版", MugiIcons.Monitor, palette, active = settings.desktop) {
                            onSettings(settings.copy(desktop = !settings.desktop))
                            close()
                        }
                        Cell("广告过滤", MugiIcons.Shield, palette, active = settings.adblock) {
                            onSettings(settings.copy(adblock = !settings.adblock))
                        }
                        Cell("自动收起", MugiIcons.Expand, palette, active = settings.immersive) {
                            onSettings(settings.copy(immersive = !settings.immersive))
                        }
                        Cell(if (settings.left) "换到右手" else "换到左手", MugiIcons.ArrowLeftRight, palette) {
                            close()
                            onHand()
                        }
                        Cell("相册识码", MugiIcons.Album, palette) { album.launch("image/*") }
                    }
                }
            }
        }
        when (tool) {
            Tool.FIND -> key(tab.id, url) { FindBar(content, tab, dark, close) }
            Tool.QR -> PageQr(url, close)
            Tool.SCAN -> Scanner(sharedImage ?: picked?.let { ScanSource.Photo(it) }, { album.launch("image/*") }, onOpen, close)
            else -> Unit
        }
    }
}

@Composable
private fun RowScope.Cell(
    label: String, icon: ImageVector, palette: MugiPalette, enabled: Boolean = true,
    active: Boolean? = null, click: () -> Unit,
) {
    val tint = when {
        !enabled -> palette.ink.copy(.32f)
        active == true -> if (palette.dark) Color(0xff82baff) else Color(0xff085ccc)
        else -> palette.ink
    }
    Column(Modifier.weight(1f).heightIn(min = 76.dp).clip(RoundedCornerShape(16.dp))
        .semantics { if (active != null) stateDescription = if (active) "全局已开启" else "全局已关闭" }
        .clickable(enabled = enabled, onClick = click).padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Icon(icon, null, Modifier.size(23.dp), tint)
        Spacer(Modifier.height(7.dp))
        Text(label, color = tint, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun FindBar(content: BrowserContent, tab: Tab, dark: Boolean, close: () -> Unit) {
    var term by remember { mutableStateOf("") }
    var count by remember { mutableIntStateOf(0) }
    var index by remember { mutableIntStateOf(0) }
    val focus = remember { FocusRequester() }
    val p = paletteOf(dark)
    LaunchedEffect(Unit) { focus.requestFocus() }
    DisposableEffect(content, tab.id) { onDispose { content.clearFind(tab) } }
    LaunchedEffect(term) {
        count = 0
        index = 0
        content.clearFind(tab)
        if (term.isNotEmpty()) {
            delay(125)
            content.find(tab, term) { i, n -> index = i; count = n }
        }
    }
    Row(Modifier.imePadding().navigationBarsPadding().padding(10.dp).fillMaxWidth()
        .border(1.dp, p.ink.copy(.14f), RoundedCornerShape(26.dp))
        .background(p.paper, RoundedCornerShape(26.dp)).padding(start = 16.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically) {
        BasicTextField(term, { term = it }, Modifier.weight(1f).focusRequester(focus),
            singleLine = true, textStyle = TextStyle(color = p.ink, fontSize = 16.sp),
            cursorBrush = SolidColor(p.ink), keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { if (count > 0) content.nextMatch(tab, true) }),
            decorationBox = { field ->
                Box {
                    if (term.isEmpty()) Text("页内查找", color = p.mute, maxLines = 1)
                    field()
                }
            })
        if (term.isNotEmpty()) Text("$index/$count", color = p.mute, fontSize = 12.sp)
        for (forward in listOf(false, true)) {
            Box(Modifier.size(44.dp, 50.dp).clickable(count > 0) { content.nextMatch(tab, forward) },
                contentAlignment = Alignment.Center) {
                Icon(if (forward) MugiIcons.ArrowDown else MugiIcons.ArrowUp,
                    if (forward) "下一处" else "上一处", Modifier.size(20.dp), if (count > 0) p.ink else p.mute)
            }
        }
        Box(Modifier.size(44.dp, 50.dp).clickable(onClick = close), contentAlignment = Alignment.Center) {
            Icon(MugiIcons.X, "关闭查找", Modifier.size(20.dp), p.ink)
        }
    }
}
