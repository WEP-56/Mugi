package dev.mugi.browser.ui

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.mugi.browser.R
import dev.mugi.browser.update.DownloadState
import dev.mugi.browser.update.UpdateManager
import dev.mugi.browser.update.UpdateStatus
import kotlinx.coroutines.launch

internal const val PROJECT_URL = "https://github.com/WEP-56/Mugi"
internal const val ANDROID_RELEASES_URL = "https://github.com/WEP-56/Mugi/releases?q=android"

@Composable
internal fun AboutContent(
    palette: MugiPalette,
    updater: UpdateManager,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val status by updater.status.collectAsState()
    val dl by updater.download.collectAsState()
    val versionName = remember {
        runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: "0.1.0"
    }

    // Hero brand block
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier.size(72.dp).clip(RoundedCornerShape(16.dp)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painter = painterResource(R.drawable.mugi_icon),
                contentDescription = "Mugi 图标",
                tint = Color.Unspecified,
                modifier = Modifier.size(72.dp),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(
                    painter = painterResource(R.drawable.ic_mugi_wordmark),
                    contentDescription = "Mugi",
                    tint = palette.ink,
                    modifier = Modifier.width(66.dp).height(26.dp),
                )
                Box(Modifier.size(8.dp).background(Color(0xFFFF693B)))
            }
            Text(
                text = "v$versionName  ·  Android",
                color = palette.ink,
                fontSize = 15.sp,
                fontWeight = FontWeight.Medium,
            )
            Text(
                text = "由 WEP-56 与社区共同开发",
                color = palette.mute,
                fontSize = 13.sp,
            )
        }
    }

    SectionLabel("版本与更新", palette)
    Column(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(palette.fill).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            val statusText = when (val s = status) {
                is UpdateStatus.Idle -> "尚未检查更新"
                is UpdateStatus.Checking -> "正在检查更新…"
                is UpdateStatus.UpToDate -> "当前已是最新版本"
                is UpdateStatus.Available -> "发现新版本 v${s.release.versionText()}"
                is UpdateStatus.Failed -> "检查失败：${s.message}"
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Icon(
                    painter = painterResource(
                        when (status) {
                            is UpdateStatus.Available -> R.drawable.ic_ui_download
                            is UpdateStatus.UpToDate -> R.drawable.ic_ui_check
                            else -> R.drawable.ic_ui_rotate_ccw
                        }
                    ),
                    contentDescription = null,
                    tint = palette.ink,
                    modifier = Modifier.size(18.dp),
                )
                Text(statusText, color = palette.ink, fontSize = 17.sp, fontWeight = FontWeight.Medium)
            }

            if (status is UpdateStatus.Available) {
                val rel = (status as UpdateStatus.Available).release
                Text(
                    text = "适配包：${(status as UpdateStatus.Available).apk.name}\n更新不会自动安装，下载校验后由你确认。",
                    color = palette.mute,
                    fontSize = 13.sp,
                    lineHeight = 19.sp,
                )
                ReleaseNotes(notes = rel.notes, palette = palette)
            }

            if (dl is DownloadState.Downloading) {
                Text((dl as DownloadState.Downloading).message, color = palette.ink, fontSize = 14.sp)
            }
            if (dl is DownloadState.Failed) {
                Text("下载未完成：${(dl as DownloadState.Failed).reason}", color = palette.mute, fontSize = 14.sp)
            }

            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                when (status) {
                    is UpdateStatus.Available -> {
                        val d = dl
                        val label = when (d) {
                            is DownloadState.Downloading -> "下载中…"
                            is DownloadState.Ready -> "安装 APK"
                            is DownloadState.Failed -> "重新下载"
                            else -> "下载并安装"
                        }
                        DarkPillButton(
                            text = label,
                            palette = palette,
                            enabled = d !is DownloadState.Downloading,
                            onClick = {
                                if (d is DownloadState.Ready) {
                                    updater.promptInstall(d.file)?.let { updater.openReleasePage() }
                                } else {
                                    scope.launch { updater.downloadAndInstall() }
                                }
                            },
                        )
                        if (d is DownloadState.Downloading) {
                            PlainPillButton(text = "取消", palette = palette, onClick = updater::cancelDownload)
                        } else {
                            PlainPillButton(text = "发布页", palette = palette, onClick = updater::openReleasePage)
                        }
                    }
                    else -> {
                        DarkPillButton(
                            text = if (status == UpdateStatus.Checking) "检查中…" else "检查更新",
                            palette = palette,
                            enabled = status != UpdateStatus.Checking,
                            onClick = { scope.launch { updater.check() } },
                        )
                    }
                }
            }
            Text(
                text = "仅查询 Mugi Android 独立发布（android-v*），不会误识别 Windows 版本。下载失败时会自动尝试镜像源。",
                color = palette.mute,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
        }
    }

    SectionLabel("项目与反馈", palette)
    LinkRow("项目主页（GitHub）", "github.com/WEP-56/Mugi", palette) { updater.openUrl(PROJECT_URL) }
    LinkRow("Android 发布记录", "按 android-v* 标签查看", palette) { updater.openUrl(ANDROID_RELEASES_URL) }
    LinkRow("反馈问题或建议", "提交 Issue 给开发者", palette) { updater.openUrl("$PROJECT_URL/issues") }
    LinkRow("许可协议（仓库 LICENSE）", "MIT License", palette) { updater.openUrl("$PROJECT_URL/blob/main/LICENSE") }

    SectionLabel("开源许可与第三方声明", palette)
    Text(
        text = "Mugi Android 基于 MIT License 开源。\nCopyright (c) 2026 WEP-56",
        color = palette.mute,
        fontSize = 13.sp,
        lineHeight = 20.sp,
        modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
    )
    LicenseExpandable(
        title = "Mugi 与图标许可（MIT / ISC）",
        body = MIT_TEXT,
        palette = palette,
    )
    LicenseExpandable(
        title = "开源组件声明（Apache 2.0）",
        body = APACHE_COMPONENTS,
        palette = palette,
    )
    LicenseExpandable(
        title = "书签卡面素材来源与商标声明",
        body = CARDS_NOTICES,
        palette = palette,
    )
    Text(
        text = "设备信息：Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}) · ${Build.SUPPORTED_ABIS.firstOrNull() ?: "unknown"}",
        color = palette.mute,
        fontSize = 12.sp,
        modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 20.dp),
    )
}

@Composable
internal fun DarkPillButton(text: String, palette: MugiPalette, enabled: Boolean = true, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(if (enabled) palette.ink else palette.mute.copy(alpha = 0.35f))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = palette.paper, fontSize = 15.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
internal fun PlainPillButton(text: String, palette: MugiPalette, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(palette.paper)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
internal fun LinkRow(title: String, subtitle: String, palette: MugiPalette, onClick: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 24.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = palette.ink, fontSize = 17.sp)
            Text(subtitle, color = palette.mute, fontSize = 13.sp)
        }
        Icon(
            painter = painterResource(R.drawable.ic_ui_external),
            contentDescription = null,
            tint = palette.mute,
            modifier = Modifier.size(17.dp),
        )
    }
}

@Composable
private fun ReleaseNotes(notes: String, palette: MugiPalette) {
    var expanded by remember { mutableStateOf(false) }
    val preview = remember(notes) {
        notes.lineSequence().filter { it.isNotBlank() }.take(8).joinToString("\n")
    }
    Column(
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(palette.paper)
            .clickable { expanded = !expanded }.padding(12.dp)
    ) {
        Text(
            text = (if (expanded) notes else preview).ifBlank { "详见发布页说明" },
            color = palette.ink,
            fontSize = 13.sp,
            lineHeight = 19.sp,
        )
        Text(
            text = if (expanded) "收起" else "展开完整更新说明",
            color = palette.mute,
            fontSize = 12.sp,
            modifier = Modifier.padding(top = 6.dp),
        )
    }
}

@Composable
private fun LicenseExpandable(title: String, body: String, palette: MugiPalette) {
    var open by remember { mutableStateOf(false) }
    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 2.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth().clickable { open = !open }.padding(vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(title, color = palette.ink, fontSize = 16.sp)
            Text(if (open) "−" else "+", color = palette.mute, fontSize = 18.sp)
        }
        if (open) {
            Text(body, color = palette.mute, fontSize = 12.sp, lineHeight = 18.sp, modifier = Modifier.padding(bottom = 12.dp))
        }
    }
}

private const val MIT_TEXT = """Mugi 项目代码采用 MIT License：
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions: The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND.

界面线性图标参考 Lucide Icons（ISC License，https://lucide.dev/license）。"""

private const val APACHE_COMPONENTS = """以下组件均采用 Apache License 2.0：
• Android Jetpack / AndroidX（WebKit、Compose、Activity、Lifecycle、Core）— Google Inc.
• Kotlin 与 Kotlinx Coroutines — JetBrains
• Gson 2.11.0 — Google Inc.（JSON 序列化）
• AndroidSVG 1.4 — Copyright 2013 Paul LeBeau, Cave Rock Software Ltd.（书签艺术卡面 SVG 渲染）

许可全文：https://www.apache.org/licenses/LICENSE-2.0"""

private const val CARDS_NOTICES = """书签卡面为 Mugi 设计的非官方收藏卡，与各网站品牌方无关；商标与标识权利归原权利人所有。
• Simple Icons — CC0 1.0（品牌识别参考）
• LobeHub icons-static-svg — MIT License
• Iconify Logos 与部分 Wikimedia / 官方图标 — 各项目原始开源许可
• CodePen 等品牌标识参考 Font Awesome Free（CC BY 4.0）
• Wikipedia 标识基于 Wikimedia（CC BY-SA 3.0）

数据迁移中的浏览器图标（Chrome / Edge / Firefox）来自 alrra/browser-logos，商标权归 Google、Microsoft、Mozilla 所有。"""
