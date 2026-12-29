package dev.mugi.browser.ui

import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.caverock.androidsvg.SVG
import dev.mugi.browser.R
import dev.mugi.browser.contract.BrowserState
import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.Visit
import dev.mugi.browser.migrate.ImportPreview
import dev.mugi.browser.migrate.MigrationParser
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
private fun browserIconPainter(resId: Int, dark: Boolean): BitmapPainter? {
    val context = LocalContext.current
    val bmp by produceState<Bitmap?>(initialValue = null, resId) {
        value = withContext(Dispatchers.IO) {
            runCatching {
                val b = Bitmap.createBitmap(120, 120, Bitmap.Config.ARGB_8888)
                val canvas = android.graphics.Canvas(b)
                context.resources.openRawResource(resId).use { stream ->
                    SVG.getFromInputStream(stream).renderToCanvas(canvas, android.graphics.RectF(0f, 0f, 120f, 120f))
                }
                b
            }.getOrNull()
        }
    }
    return bmp?.let { remember(it) { BitmapPainter(it.asImageBitmap()) } }
}

internal sealed interface ImportSource {
    data class UriSource(val uri: Uri, val label: String) : ImportSource
    data class TextSource(val text: String, val label: String) : ImportSource
}

@Composable
internal fun MigrationContent(
    state: BrowserState,
    palette: MugiPalette,
    sharedFile: Uri?,
    sharedText: String?,
    onConsumeShared: () -> Unit,
    getLibrary: (Long) -> Pair<List<Page>, List<Visit>>,
    onImport: (Long, List<Page>, List<Visit>) -> Pair<Int, Int>,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var targetSpaceId by remember(state.spaceId) { mutableStateOf(state.spaceId) }
    var selectedName by remember { mutableStateOf<String?>(null) }
    var pendingSource by remember { mutableStateOf<ImportSource?>(null) }
    var preview by remember { mutableStateOf<ImportPreview?>(null) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var resultMsg by remember { mutableStateOf<String?>(null) }
    var showPaste by remember { mutableStateOf(false) }
    var pasteText by remember { mutableStateOf("") }
    var showGuide by remember { mutableStateOf(false) }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val label = runCatching {
                context.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                }
            }.getOrNull() ?: uri.lastPathSegment ?: "导入文件"
            selectedName = label
            preview = null
            resultMsg = null
            error = null
            pendingSource = ImportSource.UriSource(uri, label)
        }
    }

    // Handle files/text shared from other apps (ACTION_SEND) or opened from external links to HTML files.
    LaunchedEffect(sharedFile, sharedText) {
        when {
            sharedFile != null -> {
                selectedName = sharedFile.lastPathSegment ?: "共享文件"
                preview = null
                resultMsg = null
                error = null
                pendingSource = ImportSource.UriSource(sharedFile, selectedName!!)
                onConsumeShared()
            }
            !sharedText.isNullOrBlank() -> {
                selectedName = "分享文本"
                preview = null
                resultMsg = null
                error = null
                pendingSource = ImportSource.TextSource(sharedText, "分享文本")
                onConsumeShared()
            }
        }
    }

    LaunchedEffect(pendingSource, targetSpaceId) {
        val src = pendingSource ?: return@LaunchedEffect
        loading = true
        error = null
        // Parse without pre-filtering against a specific space; target-space dedup happens in memory below.
        val parsed = withContext(Dispatchers.IO) {
            runCatching {
                when (src) {
                    is ImportSource.UriSource -> MigrationParser.parseFile(
                        src.label,
                        { context.contentResolver.openInputStream(src.uri) ?: throw IllegalArgumentException("无法读取所选文件") },
                        emptyList(), emptyList(),
                    )
                    is ImportSource.TextSource -> {
                        val rawBytes = src.text.toByteArray(Charsets.UTF_8)
                        MigrationParser.parseFile(
                            src.label.ifEndsWithKnownExt() ?: "paste.html",
                            { java.io.ByteArrayInputStream(rawBytes) },
                            emptyList(), emptyList(),
                        )
                    }
                }
            }
        }
        loading = false
        pendingSource = null
        parsed.onSuccess { p ->
            preview = p
            if (p.isEmpty && p.duplicatesSkipped == 0 && p.invalidSkipped == 0) {
                error = "文件中没有找到可导入的书签或历史网址。请确认选择的是 HTML、JSON、CSV、ZIP 或 URL 文本文件。"
            }
        }.onFailure { e ->
            preview = null
            error = e.message ?: "文件解析失败，格式可能不受支持"
        }
    }

    Text(
        text = "由于 Android 系统沙箱保护，Mugi 无法直接读取其他浏览器的内部数据。请从其他浏览器导出文件（或 Google Takeout 压缩包），再在这里选择导入。整个过程在本机完成，不会上传到任何服务器。",
        color = palette.mute,
        fontSize = 15.sp,
        lineHeight = 22.sp,
        modifier = Modifier.padding(horizontal = 24.dp),
    )

    // Browser source cards (branding icons from repo assets)
    SpacerBlock(20)
    Column(modifier = Modifier.padding(horizontal = 20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        BrowserHintCard(R.raw.browser_chrome, "Chrome", "Android 版本身无导出按钮；手机端推荐 Google Takeout 导出 ZIP。", palette, dark = palette.dark)
        BrowserHintCard(R.raw.browser_edge, "Microsoft Edge", "可尝试「收藏夹」导出 HTML（部分版本需同步到电脑端导出）。", palette, dark = palette.dark)
        BrowserHintCard(R.raw.browser_firefox, "Firefox", "桌面端导出 HTML / JSON 备份，或使用扩展、Sync 后导出。", palette, dark = palette.dark)
    }

    SpacerBlock(12)
    Column(modifier = Modifier.padding(horizontal = 20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            DarkPillButton(
                text = "选择导出文件",
                palette = palette,
                onClick = { filePicker.launch(arrayOf("*/*")) },
            )
            PlainPillButton(
                text = if (showPaste) "收起粘贴" else "粘贴文本",
                palette = palette,
            ) { showPaste = !showPaste }
        }
        PlainPillButton(
            text = if (showGuide) "收起各浏览器导出教程" else "查看各浏览器导出教程",
            palette = palette,
        ) { showGuide = !showGuide }

        if (showGuide) {
            Column(
                modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(palette.fill).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("方式一：仅用 Android 手机（Google Takeout）", color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                Text("1. 在浏览器中打开 takeout.google.com 并登录 Google 账号\n2. 点「取消全选」，仅勾选「Chrome」\n3. 导出方式选「通过电子邮件发送下载链接」或直接下载，导出后下载 ZIP 到手机\n4. 在下方点「选择导出文件」选中该 ZIP（也可在文件管理器里长按分享 → Mugi）", color = palette.mute, fontSize = 13.sp, lineHeight = 20.sp)
                Text("方式二：借助电脑（支持 Chrome / Edge / Firefox）", color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                Text("1. 先在电脑浏览器登录同一账号同步书签\n2. Chrome / Edge：书签管理器 → 右上角 ⋮ → 导出书签（生成 .html）\n   Firefox：书签 → 管理书签 → 导入和备份 → 将书签备份为 HTML\n3. 把 HTML 文件发到手机（文件传输助手等）保存到本地\n4. 在 Mugi 选择该 HTML 文件，预览确认后导入", color = palette.mute, fontSize = 13.sp, lineHeight = 20.sp)
                Text("支持的格式：Netscape 书签 HTML、Google Takeout ZIP / BrowserHistory.json / Bookmarks.html、Chrome Bookmarks JSON、Firefox JSON 书签备份、通用 CSV / JSON、纯文本 URL 列表。暂不支持密码和 Cookie 迁移。", color = palette.mute, fontSize = 12.sp, lineHeight = 18.sp)
            }
        }

        if (showPaste) {
            Column(
                modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(palette.fill).padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                BasicTextField(
                    value = pasteText,
                    onValueChange = { pasteText = it },
                    textStyle = TextStyle(color = palette.ink, fontSize = 13.sp),
                    modifier = Modifier.fillMaxWidth().height(120.dp).verticalScroll(rememberScrollState()),
                )
                DarkPillButton(
                    text = "解析剪贴板 / 文本",
                    palette = palette,
                    enabled = pasteText.isNotBlank(),
                    onClick = {
                        selectedName = "粘贴的内容"
                        preview = null
                        resultMsg = null
                        pendingSource = ImportSource.TextSource(pasteText, "paste")
                    },
                )
            }
        }
    }

    if (loading) {
        Text("正在后台解析文件…", color = palette.ink, fontSize = 15.sp, modifier = Modifier.padding(horizontal = 24.dp, vertical = 16.dp))
    }
    if (error != null) {
        Text(error!!, color = palette.ink, fontSize = 14.sp, lineHeight = 20.sp, modifier = Modifier.padding(horizontal = 24.dp, vertical = 14.dp))
    }
    if (resultMsg != null) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp)
                .clip(RoundedCornerShape(12.dp)).background(palette.ink).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(painter = androidx.compose.ui.res.painterResource(R.drawable.ic_ui_check), contentDescription = null, tint = palette.paper, modifier = Modifier.size(18.dp))
                Text("导入完成", color = palette.paper, fontSize = 17.sp, fontWeight = FontWeight.Medium)
            }
            Text(resultMsg!!, color = palette.paper, fontSize = 14.sp, lineHeight = 20.sp)
        }
    }

    val rawPreview = preview
    val p: ImportPreview? = remember(rawPreview, targetSpaceId) {
        rawPreview?.let { raw ->
            val existing = getLibrary(targetSpaceId)
            val eb = existing.first.map { it.url.trimEnd('/') }.toHashSet()
            val eh = existing.second.associate { it.page.url.trimEnd('/') to it.atMillis }
            val keptB = raw.bookmarks.filterNot { it.url.trimEnd('/') in eb }
            val skippedB = raw.bookmarks.size - keptB.size
            val keptH = raw.history.filter { item ->
                val prev = eh[item.url.trimEnd('/')]
                prev == null || item.atMillis == null || prev < item.atMillis
            }
            val skippedH = raw.history.size - keptH.size
            raw.copy(bookmarks = keptB, history = keptH, duplicatesSkipped = raw.duplicatesSkipped + skippedB + skippedH)
        }
    }
    if (p != null) {
        SectionLabel("导入预览与目标空间", palette)
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp)
                .clip(RoundedCornerShape(14.dp)).background(palette.fill).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(selectedName ?: p.fileName, color = palette.mute, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                StatNum(p.bookmarks.size, "个书签", palette)
                StatNum(p.history.size, "条历史", palette)
                StatNum(p.duplicatesSkipped, "重复跳过", palette)
                if (p.invalidSkipped > 0) StatNum(p.invalidSkipped, "无效跳过", palette)
            }

            // Target Space selector
            Text("导入到空间", color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
            Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                state.spaces.forEach { sp ->
                    val sel = sp.id == targetSpaceId
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(10.dp))
                            .background(if (sel) palette.ink else palette.paper)
                            .clickable { targetSpaceId = sp.id }
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Text(sp.emoji, fontSize = 15.sp)
                        Text(sp.name, color = if (sel) palette.paper else palette.ink, fontSize = 14.sp, maxLines = 1)
                    }
                }
            }

            // Sample items
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                (p.bookmarks.take(5).map { "书签" to it } + p.history.take(5).map { "历史" to it }).forEach { (kind, item) ->
                    Column {
                        Text("[$kind] ${item.title}", color = palette.ink, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(item.url, color = palette.mute, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                if (p.totalNew > 10) Text("…共 ${p.totalNew} 条新内容", color = palette.mute, fontSize = 12.sp)
            }

            val spaceName = state.spaces.firstOrNull { it.id == targetSpaceId }?.name ?: ""
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                DarkPillButton(
                    text = if (p.isEmpty) "无新内容可导入" else "导入到「$spaceName」",
                    palette = palette,
                    enabled = !p.isEmpty,
                    onClick = {
                        val bPages = p.bookmarks.map { Page(it.url, it.title) }
                        val hVisits = p.history.map { Visit(Page(it.url, it.title), it.atMillis ?: 0L) }
                        val (ab, ah) = onImport(targetSpaceId, bPages, hVisits)
                        resultMsg = "已向「$spaceName」写入 $ab 个书签、$ah 条历史。书签已自动适配艺术卡包，切换空间即可在卡包中看到。"
                        preview = null
                    },
                )
                PlainPillButton(text = "取消", palette = palette) { preview = null; selectedName = null }
            }
        }
    }

    SpacerBlock(20)
}

private fun String.ifEndsWithKnownExt(): String? {
    val l = lowercase()
    return when {
        l.endsWith(".html") || l.endsWith(".htm") -> this
        l.endsWith(".json") -> this
        l.endsWith(".csv") -> this
        else -> null
    }
}

@Composable
private fun StatNum(n: Int, label: String, palette: MugiPalette) {
    Column {
        Text(n.toString(), color = palette.ink, fontSize = 24.sp, fontWeight = FontWeight.SemiBold)
        Text(label, color = palette.mute, fontSize = 12.sp)
    }
}

@Composable
private fun BrowserHintCard(resId: Int, name: String, hint: String, palette: MugiPalette, dark: Boolean) {
    val painter = browserIconPainter(resId, dark)
    Row(
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(palette.fill).padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (painter != null) {
            androidx.compose.foundation.Image(painter = painter, contentDescription = name, modifier = Modifier.size(30.dp))
        } else {
            Box(Modifier.size(30.dp).clip(RoundedCornerShape(8.dp)).background(palette.mute))
        }
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(name, color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Medium)
            Text(hint, color = palette.mute, fontSize = 13.sp, lineHeight = 18.sp)
        }
    }
}

@Composable
private fun SpacerBlock(dp: Int) {
    Box(Modifier.height(dp.dp).fillMaxWidth())
}
