package dev.mugi.browser.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import dev.mugi.browser.R
import dev.mugi.browser.contract.Action
import dev.mugi.browser.contract.BrowserState
import dev.mugi.browser.contract.MAX_SPACES
import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.Settings
import dev.mugi.browser.contract.Theme
import dev.mugi.browser.contract.Visit
import kotlinx.coroutines.delay
import java.util.Calendar
import kotlin.math.roundToInt

enum class SheetName(val title: String) {
    HISTORY("历史"),
    BOOKMARKS("书签"),
    SETTINGS("设置"),
    SPACES("空间"),
    MIGRATION("数据迁移"),
    DOWNLOADS("下载"),
    ABOUT("关于 Mugi"),
}

@Composable
internal fun SectionLabel(text: String, palette: MugiPalette) {
    Text(
        text = text,
        color = palette.mute,
        fontSize = 15.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 36.dp, bottom = 4.dp),
    )
}

@Composable
private fun ToggleRow(
    label: String,
    checked: Boolean,
    palette: MugiPalette,
    onChange: (Boolean) -> Unit,
) {
    val density = LocalDensity.current
    val knobX = rememberSpringTo(if (checked) 20f else 0f, Motion.Move, threshold = 0.1f)
    val trackColor by animateColorAsState(
        targetValue = if (checked) palette.ink else Color(
            red = mix(palette.fill.red, palette.mute.red, 0.4f),
            green = mix(palette.fill.green, palette.mute.green, 0.4f),
            blue = mix(palette.fill.blue, palette.mute.blue, 0.4f),
            alpha = 1f,
        ),
        animationSpec = tween(140),
        label = "toggleTrack",
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(60.dp)
            .clickable { onChange(!checked) }
            .padding(horizontal = 24.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            color = palette.ink,
            fontSize = 18.sp,
            modifier = Modifier.weight(1f).padding(end = 12.dp),
        )
        Box(
            modifier = Modifier
                .width(48.dp)
                .height(28.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(trackColor)
                .padding(4.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(
                modifier = Modifier
                    .offset { IntOffset((knobX.value * density.density).roundToInt(), 0) }
                    .size(20.dp)
                    .clip(RoundedCornerShape(5.dp))
                    .background(palette.paper)
            )
        }
    }
}

@Composable
private fun <T> SegControl(
    label: String,
    value: T,
    options: List<Pair<T, String>>,
    palette: MugiPalette,
    iconFor: ((T) -> Int?)? = null,
    onChange: (T) -> Unit,
) {
    val activeIdx = options.indexOfFirst { it.first == value }.coerceAtLeast(0)
    val pos = rememberSpringTo(activeIdx.toFloat(), Motion.Move, threshold = 0.005f)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 24.dp, vertical = 12.dp)
    ) {
        Text(
            text = label,
            color = palette.ink,
            fontSize = 18.sp,
            modifier = Modifier.padding(bottom = 10.dp),
        )
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(palette.fill)
                .padding(4.dp)
        ) {
            val itemW = maxWidth / options.size.coerceAtLeast(1)
            val density = LocalDensity.current
            Box(
                modifier = Modifier
                    .offset { IntOffset((pos.value * with(density) { itemW.toPx() }).roundToInt(), 0) }
                    .width(itemW)
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(7.dp))
                    .background(palette.ink)
            )
            Row(modifier = Modifier.fillMaxSize()) {
                options.forEachIndexed { i, (v, title) ->
                    val fg by animateColorAsState(
                        targetValue = if (i == activeIdx) palette.paper else palette.ink,
                        animationSpec = tween(140),
                        label = "segFg",
                    )
                    val iconRes = iconFor?.invoke(v)
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .clip(RoundedCornerShape(7.dp))
                            .clickable { onChange(v) }
                            .padding(horizontal = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(5.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (iconRes != null) {
                            Icon(
                                painter = painterResource(iconRes),
                                contentDescription = null,
                                tint = fg,
                                modifier = Modifier.size(14.dp),
                            )
                        }
                        Text(
                            text = title,
                            color = fg,
                            fontSize = 15.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ConfirmRow(
    label: String,
    sure: String,
    palette: MugiPalette,
    heightDp: Int = 60,
    fontSizeSp: Int = 18,
    fontWeight: FontWeight = FontWeight.Normal,
    onConfirm: () -> Unit,
) {
    var armed by remember { mutableStateOf(false) }
    LaunchedEffect(armed) {
        if (armed) {
            delay(3200)
            armed = false
        }
    }
    val bg by animateColorAsState(if (armed) palette.ink else Color.Transparent, tween(140), label = "confirmBg")
    val fg by animateColorAsState(if (armed) palette.paper else palette.ink, tween(140), label = "confirmFg")

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(heightDp.dp)
            .background(bg)
            .clickable {
                if (armed) {
                    armed = false
                    onConfirm()
                } else {
                    armed = true
                }
            }
            .padding(horizontal = 24.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(
            text = if (armed) sure else label,
            color = fg,
            fontSize = fontSizeSp.sp,
            fontWeight = fontWeight,
        )
    }
}

@Composable
private fun SearchField(
    value: String,
    placeholder: String,
    palette: MugiPalette,
    onChange: (String) -> Unit,
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 20.dp, end = 20.dp, bottom = 12.dp)
            .height(48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(palette.fill)
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (value.isEmpty()) {
            Text(placeholder, color = palette.mute, fontSize = 16.sp)
        }
        BasicTextField(
            value = value,
            onValueChange = onChange,
            singleLine = true,
            textStyle = TextStyle(color = palette.ink, fontSize = 16.sp),
            cursorBrush = SolidColor(palette.ink),
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

private fun matchesQuery(page: Page, q: String): Boolean {
    val needle = q.trim().lowercase()
    if (needle.isEmpty()) return true
    return "${page.url} ${page.title} ${page.label}".lowercase().contains(needle)
}

@Composable
private fun EntryText(page: Page, palette: MugiPalette, note: String? = null) {
    val sub = buildString {
        append(if (page.url.startsWith("search:")) "搜索" else page.url)
        if (!note.isNullOrEmpty()) append("　$note")
    }
    Column {
        Text(
            text = page.title,
            color = palette.ink,
            fontSize = 18.sp,
            lineHeight = 23.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = sub,
            color = palette.ink.copy(alpha = 0.65f),
            fontSize = 14.sp,
            lineHeight = 19.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = 2.dp),
        )
    }
}

@Composable
private fun HistoryContent(
    state: BrowserState,
    palette: MugiPalette,
    onDispatch: (Action) -> Unit,
    onGo: (String) -> Unit,
) {
    var q by remember { mutableStateOf("") }
    if (state.history.isEmpty()) {
        Text("没有浏览记录", color = palette.mute, fontSize = 18.sp, modifier = Modifier.padding(horizontal = 24.dp))
        return
    }

    val midnight = remember {
        Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }.timeInMillis
    }
    val today = mutableListOf<Visit>()
    val yesterday = mutableListOf<Visit>()
    val earlier = mutableListOf<Visit>()
    for (v in state.history) {
        if (!matchesQuery(v.page, q)) continue
        when {
            v.atMillis >= midnight -> today += v
            v.atMillis >= midnight - 86_400_000L -> yesterday += v
            else -> earlier += v
        }
    }
    val groups = listOf(
        Triple("今天", today, false),
        Triple("昨天", yesterday, false),
        Triple("更早", earlier, true),
    )

    fun formatStamp(ms: Long, old: Boolean): String {
        val c = Calendar.getInstance().apply { timeInMillis = ms }
        return if (old) {
            "${c.get(Calendar.MONTH) + 1}月${c.get(Calendar.DAY_OF_MONTH)}日"
        } else {
            "%02d:%02d".format(c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE))
        }
    }

    SearchField(q, "搜索历史", palette) { q = it }
    if (groups.all { it.second.isEmpty() }) {
        Text("没有匹配的记录", color = palette.mute, fontSize = 18.sp, modifier = Modifier.padding(start = 24.dp, top = 16.dp))
    }
    groups.forEach { (title, list, old) ->
        if (list.isNotEmpty()) {
            SectionLabel(title, palette)
            list.forEach { v ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clickable { onGo(v.page.url) }
                            .padding(horizontal = 24.dp, vertical = 12.dp)
                    ) {
                        EntryText(v.page, palette, note = formatStamp(v.atMillis, old))
                    }
                    Box(
                        modifier = Modifier
                            .padding(end = 12.dp)
                            .size(44.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { onDispatch(Action.RemoveHistory(v.page.url)) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(MugiIcons.X, contentDescription = "删除记录", tint = palette.ink, modifier = Modifier.size(18.dp))
                    }
                }
            }
        }
    }
    Spacer(Modifier.height(32.dp))
    ConfirmRow(
        label = "清空历史",
        sure = "再点一次，清空全部历史",
        palette = palette,
        heightDp = 56,
        fontSizeSp = 17,
        fontWeight = FontWeight.Medium,
        onConfirm = { onDispatch(Action.ClearHistory) },
    )
}

@Composable
private fun BookmarksContent(
    state: BrowserState,
    palette: MugiPalette,
    onDispatch: (Action) -> Unit,
    onGo: (String) -> Unit,
) {
    var q by remember { mutableStateOf("") }
    val curPage = state.current.page
    val list = state.bookmarks.filter { matchesQuery(it, q) }
    val canAdd = curPage.canBookmark && state.bookmarks.none { it.url == curPage.url }

    if (state.bookmarks.isNotEmpty()) {
        SearchField(q, "搜索书签", palette) { q = it }
    }
    if (canAdd) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .clickable { onDispatch(Action.Bookmark(curPage.url)) }
                .padding(horizontal = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(MugiIcons.Plus, contentDescription = null, tint = palette.ink, modifier = Modifier.size(19.dp))
            Text(
                text = "收藏 ${curPage.label}",
                color = palette.ink,
                fontSize = 17.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
    list.forEach { page ->
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clickable { onGo(page.url) }
                    .padding(horizontal = 24.dp, vertical = 12.dp)
            ) {
                EntryText(page, palette)
            }
            Box(
                modifier = Modifier
                    .padding(end = 12.dp)
                    .size(44.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .clickable { onDispatch(Action.Bookmark(page.url)) },
                contentAlignment = Alignment.Center,
            ) {
                Icon(MugiIcons.X, contentDescription = "移除书签", tint = palette.ink, modifier = Modifier.size(18.dp))
            }
        }
    }
    if (list.isEmpty()) {
        Text(
            text = if (state.bookmarks.isNotEmpty()) "没有匹配的书签" else "没有书签",
            color = palette.mute,
            fontSize = 18.sp,
            modifier = Modifier.padding(start = 24.dp, top = 16.dp),
        )
    }
}

@Composable
private fun SpacesContent(
    state: BrowserState,
    palette: MugiPalette,
    onDispatch: (Action) -> Unit,
) {
    var pickerSpaceId by remember { mutableStateOf<Long?>(null) }
    var doomedSpaceId by remember { mutableStateOf<Long?>(null) }

    state.spaces.forEachIndexed { i, sp ->
        val isCurrentSpace = sp.id == state.spaceId
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(if (isCurrentSpace) palette.fill else Color.Transparent)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(64.dp)
                    .padding(start = 16.dp, end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                val pickerOpen = pickerSpaceId == sp.id
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (pickerOpen) palette.ink else Color.Transparent)
                        .clickable {
                            pickerSpaceId = if (pickerOpen) null else sp.id
                            doomedSpaceId = null
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(sp.emoji, fontSize = 24.sp)
                }

                var focused by remember { mutableStateOf(false) }
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (focused) palette.paper else Color.Transparent)
                        .padding(horizontal = 8.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    BasicTextField(
                        value = sp.name,
                        onValueChange = { raw ->
                            val trimmed = if (raw.length > 12) raw.take(12) else raw
                            onDispatch(Action.EditSpace(sp.id, name = trimmed))
                        },
                        singleLine = true,
                        textStyle = TextStyle(color = palette.ink, fontSize = 18.sp),
                        cursorBrush = SolidColor(palette.ink),
                        modifier = Modifier
                            .fillMaxWidth()
                            .onFocusChanged { fs ->
                                val wasFocused = focused
                                focused = fs.isFocused
                                if (wasFocused && !fs.isFocused && sp.name.isBlank()) {
                                    onDispatch(Action.EditSpace(sp.id, name = "空间 ${i + 1}"))
                                }
                            },
                    )
                }

                Text(
                    text = sp.tabs.size.toString(),
                    color = palette.mute,
                    fontSize = 15.sp,
                    style = TextStyle(fontFeatureSettings = "tnum"),
                    modifier = Modifier.padding(horizontal = 4.dp),
                )

                val canUp = i > 0
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .graphicsLayer { alpha = if (canUp) 1f else 0.3f }
                        .clickable(enabled = canUp) { onDispatch(Action.MoveSpace(sp.id, -1)) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(MugiIcons.ArrowUp, contentDescription = "上移", tint = palette.ink, modifier = Modifier.size(18.dp))
                }

                val canDown = i < state.spaces.lastIndex
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .graphicsLayer { alpha = if (canDown) 1f else 0.3f }
                        .clickable(enabled = canDown) { onDispatch(Action.MoveSpace(sp.id, 1)) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(MugiIcons.ArrowDown, contentDescription = "下移", tint = palette.ink, modifier = Modifier.size(18.dp))
                }

                val canDelete = state.spaces.size >= 2
                val isDoomed = doomedSpaceId == sp.id
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (isDoomed) palette.ink else Color.Transparent)
                        .graphicsLayer { alpha = if (canDelete) 1f else 0.3f }
                        .clickable(enabled = canDelete) {
                            doomedSpaceId = if (isDoomed) null else sp.id
                            pickerSpaceId = null
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        MugiIcons.Trash2,
                        contentDescription = "删除",
                        tint = if (isDoomed) palette.paper else palette.ink,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }

            AnimatedVisibility(
                visible = pickerSpaceId == sp.id,
                enter = expandVertically(animationSpec = tween(220, easing = Motion.EaseOut)) + fadeIn(tween(150)),
                exit = shrinkVertically(animationSpec = tween(160, easing = Motion.EaseOut)) + fadeOut(tween(80)),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    EMOJI_LIST.chunked(8).forEach { row ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            row.forEach { emoji ->
                                val selected = emoji == sp.emoji
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .aspectRatio(1f)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(if (selected) palette.ink else Color.Transparent)
                                        .clickable {
                                            onDispatch(Action.EditSpace(sp.id, emoji = emoji))
                                            pickerSpaceId = null
                                        },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(emoji, fontSize = 22.sp)
                                }
                            }
                        }
                    }
                }
            }

            AnimatedVisibility(
                visible = doomedSpaceId == sp.id,
                enter = expandVertically(animationSpec = tween(220, easing = Motion.EaseOut)) + fadeIn(tween(150)),
                exit = shrinkVertically(animationSpec = tween(160, easing = Motion.EaseOut)) + fadeOut(tween(80)),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 24.dp, end = 24.dp, top = 4.dp, bottom = 16.dp),
                ) {
                    Text(
                        text = "删除「${sp.name}」会同时移除其中的 ${sp.tabs.size} 个标签页、历史与书签。",
                        color = palette.ink,
                        fontSize = 16.sp,
                        lineHeight = 24.sp,
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(48.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(palette.ink)
                                .clickable {
                                    onDispatch(Action.DeleteSpace(sp.id))
                                    doomedSpaceId = null
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("删除空间", color = palette.paper, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                        }
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(48.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .clickable { doomedSpaceId = null },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("保留", color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                        }
                    }
                }
            }
        }
    }

    if (state.spaces.size < state.spaceLimit) {
        Row(
            modifier = Modifier
                .padding(top = 16.dp)
                .fillMaxWidth()
                .height(56.dp)
                .clickable { onDispatch(Action.NewSpace) }
                .padding(horizontal = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(MugiIcons.Plus, contentDescription = null, tint = palette.ink, modifier = Modifier.size(19.dp))
            Text("新空间", color = palette.ink, fontSize = 17.sp, fontWeight = FontWeight.Medium)
        }
    } else {
        Text(
            text = if (state.spaceLimit == 1) "当前系统 WebView 不支持独立空间，请更新 WebView" else "最多 $MAX_SPACES 个空间",
            color = palette.mute,
            fontSize = 16.sp,
            modifier = Modifier.padding(start = 24.dp, top = 24.dp),
        )
    }
}

@Composable
private fun SettingsContent(
    settings: Settings,
    palette: MugiPalette,
    onSettings: (Settings) -> Unit,
    onDispatch: (Action) -> Unit,
    onGuide: () -> Unit,
    onOpenSheet: (SheetName) -> Unit,
    updater: dev.mugi.browser.update.UpdateManager,
) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val lifecycleOwner = androidx.lifecycle.compose.LocalLifecycleOwner.current
    var isDefaultBrowser by remember { mutableStateOf(dev.mugi.browser.live.BrowserRole.isDefault(context)) }
    // Refresh default-browser status when returning from system settings.
    androidx.compose.runtime.DisposableEffect(lifecycleOwner) {
        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
            if (event == androidx.lifecycle.Lifecycle.Event.ON_RESUME) {
                isDefaultBrowser = dev.mugi.browser.live.BrowserRole.isDefault(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }
    val roleLauncher = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult()
    ) {
        isDefaultBrowser = dev.mugi.browser.live.BrowserRole.isDefault(context)
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        SectionLabel("默认浏览器", palette)
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp)
                .clip(RoundedCornerShape(14.dp)).background(palette.fill).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(
                    painter = painterResource(if (isDefaultBrowser) R.drawable.ic_ui_check else R.drawable.ic_ui_globe),
                    contentDescription = null, tint = palette.ink, modifier = Modifier.size(18.dp),
                )
                Text(
                    text = if (isDefaultBrowser) "Mugi 是默认浏览器" else "Mugi 当前不是默认浏览器",
                    color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Medium,
                )
            }
            Text(
                text = if (isDefaultBrowser) "外部应用中的网页链接会直接交给 Mugi 处理。"
                    else "设为默认后，点击短信、邮件或聊天软件里的链接会直接使用 Mugi 打开。",
                color = palette.mute, fontSize = 13.sp, lineHeight = 19.sp,
            )
            if (!isDefaultBrowser) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    DarkPillButton(text = "设为默认浏览器", palette = palette, onClick = {
                        runCatching { roleLauncher.launch(dev.mugi.browser.live.BrowserRole.requestIntent(context)) }
                    })
                    PlainPillButton(text = "刷新状态", palette = palette, onClick = {
                        isDefaultBrowser = dev.mugi.browser.live.BrowserRole.isDefault(context)
                    })
                }
            }
        }

        SectionLabel("浏览与数据", palette)
        Row(
            modifier = Modifier.fillMaxWidth().height(56.dp).clickable { onOpenSheet(SheetName.DOWNLOADS) }.padding(horizontal = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text("下载管理", color = palette.ink, fontSize = 18.sp)
            Icon(MugiIcons.Download, contentDescription = null, tint = palette.mute, modifier = Modifier.size(19.dp))
        }
        Row(
            modifier = Modifier.fillMaxWidth().height(56.dp).clickable { onOpenSheet(SheetName.MIGRATION) }.padding(horizontal = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text("从其他浏览器迁移", color = palette.ink, fontSize = 18.sp)
            Icon(painter = painterResource(R.drawable.ic_ui_folder_open), contentDescription = null, tint = palette.mute, modifier = Modifier.size(19.dp))
        }
        Row(
            modifier = Modifier.fillMaxWidth().height(56.dp).clickable { onOpenSheet(SheetName.ABOUT) }.padding(horizontal = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text("关于 Mugi", color = palette.ink, fontSize = 18.sp)
            Text(
                text = runCatching { "v" + context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrDefault(""),
                color = palette.mute, fontSize = 15.sp,
            )
        }

        SectionLabel("外观", palette)
        SegControl(
            label = "主题",
            value = settings.theme,
            options = listOf(Theme.SYSTEM to "跟随系统", Theme.LIGHT to "浅色", Theme.DARK to "深色"),
            palette = palette,
            onChange = { onSettings(settings.copy(theme = it)) },
        )
        SegControl(
            label = "网页文字大小",
            value = settings.zoom,
            options = listOf(85 to "85%", 100 to "100%", 115 to "115%", 130 to "130%"),
            palette = palette,
            onChange = { onSettings(settings.copy(zoom = it)) },
        )
        ToggleRow("安静模式：动效不回弹", settings.quiet, palette) {
            onSettings(settings.copy(quiet = it))
        }

        SectionLabel("按键", palette)
        ToggleRow("左手操作", settings.left, palette) {
            onSettings(settings.copy(left = it))
        }
        ToggleRow("滚动时收起按键", settings.immersive, palette) {
            onSettings(settings.copy(immersive = it))
        }

        SectionLabel("魔法键", palette)
        ToggleRow("下拉新建标签页", settings.pullNew, palette) {
            onSettings(settings.copy(pullNew = it))
        }
        ToggleRow("拉到边缘自动巡航", settings.cruise, palette) {
            onSettings(settings.copy(cruise = it))
        }
        ToggleRow("双击恢复关闭的标签页", settings.doubleTap, palette) {
            onSettings(settings.copy(doubleTap = it))
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(60.dp)
                .clickable { onGuide() }
                .padding(horizontal = 24.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text("重新练习手势", color = palette.ink, fontSize = 18.sp)
        }

        SectionLabel("搜索", palette)
        SegControl(
            label = "搜索引擎",
            value = settings.engine,
            options = listOf(
                "Google" to "Google",
                "Bing" to "Bing",
                "DuckDuckGo" to "DDG",
                "百度" to "百度",
            ),
            palette = palette,
            iconFor = { eng ->
                when (eng) {
                    "Google" -> R.drawable.ic_engine_google
                    "Bing" -> R.drawable.ic_engine_bing
                    "DuckDuckGo" -> R.drawable.ic_engine_ddg
                    "百度" -> R.drawable.ic_engine_baidu
                    else -> null
                }
            },
            onChange = { onSettings(settings.copy(engine = it)) },
        )

        SectionLabel("网页", palette)
        ToggleRow("拦截广告与跟踪器", settings.adblock, palette) {
            onSettings(settings.copy(adblock = it))
        }
        ToggleRow("请求桌面版网站", settings.desktop, palette) {
            onSettings(settings.copy(desktop = it))
        }

        SectionLabel("隐私", palette)
        ConfirmRow(
            label = "清除历史与最近关闭",
            sure = "再点一次，清除历史与最近关闭",
            palette = palette,
            onConfirm = { onDispatch(Action.ClearData) },
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onOpenSheet(SheetName.ABOUT) }
                .padding(start = 24.dp, end = 24.dp, top = 44.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_mugi_cat),
                contentDescription = "Mugi",
                tint = palette.ink.copy(alpha = 0.72f),
                modifier = Modifier.size(22.dp),
            )
            Icon(
                painter = painterResource(R.drawable.ic_mugi_wordmark),
                contentDescription = null,
                tint = palette.ink.copy(alpha = 0.72f),
                modifier = Modifier.width(52.dp).height(20.dp),
            )
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .background(Color(0xFFFF693B))
            )
            Text(
                text = "ANDROID",
                color = palette.mute,
                fontSize = 11.sp,
                letterSpacing = 1.6.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}

/**
 * Full-screen slide-up Sheet matching Sheet.tsx (History, Bookmarks, Settings, Spaces).
 */
@Composable
internal fun SheetOverlay(
    sheet: SheetName?,
    screenWidthDp: Float,
    screenHeightDp: Float,
    topPadDp: Float,
    bottomDp: Float,
    dark: Boolean,
    state: BrowserState,
    onSettings: (Settings) -> Unit,
    onDispatch: (Action) -> Unit,
    onGo: (String) -> Unit,
    onGuide: () -> Unit,
    onClose: () -> Unit,
    updater: dev.mugi.browser.update.UpdateManager,
    isLiveSession: Boolean,
    getLibrary: (Long) -> Pair<List<Page>, List<dev.mugi.browser.contract.Visit>>,
    onImport: (Long, List<Page>, List<dev.mugi.browser.contract.Visit>) -> Pair<Int, Int>,
    sharedImportFile: android.net.Uri?,
    sharedImportText: String?,
    onConsumeSharedImport: () -> Unit,
    onSwitchSheet: (SheetName) -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val palette = paletteOf(dark)

    var rendered by remember { mutableStateOf<SheetName?>(sheet) }
    val y = rememberSpringFloat(if (sheet != null) 0f else screenHeightDp)

    LaunchedEffect(sheet) {
        if (sheet != null) {
            if (rendered == null) y.snap(screenHeightDp)
            rendered = sheet
            y.go(0f, Motion.Open, quiet, threshold = 0.2f)
        } else if (rendered != null) {
            y.go(screenHeightDp + 10f, Motion.Close, quiet, threshold = 0.5f)
        }
    }

    LaunchedEffect(sheet) {
        if (sheet == null && rendered != null) {
            snapshotFlow { y.value }.collect { v ->
                if (v >= screenHeightDp - 1f) rendered = null
            }
        }
    }

    val active = rendered ?: return
    val contextApp = androidx.compose.ui.platform.LocalContext.current.applicationContext
    val closeX = rememberSpringTo(if (state.settings.left) 20f else screenWidthDp - 68f, Motion.Move, threshold = 0.1f)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(40f)
            .graphicsLayer { translationY = y.value * density.density }
            .background(palette.paper)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
    ) {
        val scroll = rememberScrollState()
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(scroll)
                .padding(top = (topPadDp + 40f).dp, bottom = 144.dp)
        ) {
            Text(
                text = active.title,
                color = palette.ink,
                fontSize = 40.sp,
                fontWeight = FontWeight.SemiBold,
                lineHeight = 46.sp,
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, bottom = 24.dp),
            )
            when (active) {
                SheetName.SETTINGS -> SettingsContent(
                    settings = state.settings,
                    palette = palette,
                    onSettings = onSettings,
                    onDispatch = onDispatch,
                    onGuide = onGuide,
                    onOpenSheet = onSwitchSheet,
                    updater = updater,
                )
                SheetName.HISTORY -> HistoryContent(
                    state = state,
                    palette = palette,
                    onDispatch = onDispatch,
                    onGo = onGo,
                )
                SheetName.BOOKMARKS -> BookmarksContent(
                    state = state,
                    palette = palette,
                    onDispatch = onDispatch,
                    onGo = onGo,
                )
                SheetName.SPACES -> SpacesContent(
                    state = state,
                    palette = palette,
                    onDispatch = onDispatch,
                )
                SheetName.ABOUT -> AboutContent(palette = palette, updater = updater)
                SheetName.DOWNLOADS -> DownloadsContent(
                    palette = palette,
                    center = remember { dev.mugi.browser.download.DownloadCenter(contextApp) },
                )
                SheetName.MIGRATION -> {
                    if (isLiveSession) {
                        MigrationContent(
                            state = state,
                            palette = palette,
                            sharedFile = sharedImportFile,
                            sharedText = sharedImportText,
                            onConsumeShared = onConsumeSharedImport,
                            getLibrary = getLibrary,
                            onImport = onImport,
                        )
                    } else {
                        Text(
                            "请先完成或跳过手势教学，进入日常浏览后再导入数据。",
                            color = palette.mute,
                            fontSize = 16.sp,
                            lineHeight = 24.sp,
                            modifier = Modifier.padding(horizontal = 24.dp),
                        )
                    }
                }
            }
        }

        Box(
            modifier = Modifier
                .offset {
                    IntOffset(
                        (closeX.value * density.density).roundToInt(),
                        ((screenHeightDp - bottomDp - 48f) * density.density).roundToInt(),
                    )
                }
                .size(48.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(palette.ink)
                .clickable { onClose() },
            contentAlignment = Alignment.Center,
        ) {
            Icon(MugiIcons.X, contentDescription = "关闭", tint = palette.paper, modifier = Modifier.size(20.dp))
        }
    }
}
