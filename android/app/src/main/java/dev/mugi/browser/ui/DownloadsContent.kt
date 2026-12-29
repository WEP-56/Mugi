package dev.mugi.browser.ui

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.mugi.browser.R
import dev.mugi.browser.download.DownloadCenter
import dev.mugi.browser.download.DownloadEntry
import dev.mugi.browser.download.DownloadUiStatus
import kotlinx.coroutines.delay
import androidx.compose.runtime.LaunchedEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver

@Composable
internal fun DownloadsContent(
    palette: MugiPalette,
    center: DownloadCenter,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var entries by remember { mutableStateOf(center.snapshot()) }
    var filter by remember { mutableStateOf(0) } // 0 all, 1 active, 2 done, 3 failed
    var refreshTick by remember { mutableIntStateOf(0) }
    var notifyEnabled by remember { mutableStateOf(center.notifyOnComplete) }
    var permissionState by remember { mutableIntStateOf(centerPermissionState(center)) }

    val permLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        permissionState = centerPermissionState(center)
    }

    fun refresh() {
        entries = center.snapshot()
        permissionState = centerPermissionState(center)
        notifyEnabled = center.notifyOnComplete
    }

    DisposableEffect(lifecycleOwner) {
        val unregister = center.registerCompletionReceiver { refresh() }
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) refresh()
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            unregister()
            lifecycleOwner.lifecycle.removeObserver(observer)
        }
    }

    // Poll while any download is active so progress bars update smoothly without burning battery when idle.
    LaunchedEffect(entries.any { it.status in listOf(DownloadUiStatus.PENDING, DownloadUiStatus.RUNNING, DownloadUiStatus.PAUSED) }) {
        val active = entries.any { it.status == DownloadUiStatus.PENDING || it.status == DownloadUiStatus.RUNNING }
        while (active) {
            delay(1000)
            refresh()
        }
    }

    // Notification status card (always shown so user knows why notifications do or don't appear)
    Column(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp)
            .clip(RoundedCornerShape(14.dp)).background(palette.fill).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(painter = painterResource(R.drawable.ic_ui_download), contentDescription = null, tint = palette.ink, modifier = Modifier.size(18.dp))
            Text("下载通知", color = palette.ink, fontSize = 17.sp, fontWeight = FontWeight.Medium)
        }
        Text(
            text = when {
                !notifyEnabled -> "已关闭系统通知。下载在后台静默进行，进度可在本页查看。"
                permissionState != android.content.pm.PackageManager.PERMISSION_GRANTED -> "系统通知权限未授予。当前下载将静默保存到 Download 目录，不会弹出系统通知。"
                else -> "下载中及完成时会在系统通知栏提醒；点通知可直接打开文件。"
            },
            color = palette.mute, fontSize = 13.sp, lineHeight = 19.sp,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            if (!notifyEnabled) {
                PlainPillButton("开启下载通知", palette) {
                    center.notifyOnComplete = true
                    notifyEnabled = true
                    if (Build.VERSION.SDK_INT >= 33 && center.canPostNotifications().not()) {
                        permLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                }
            } else if (permissionState != android.content.pm.PackageManager.PERMISSION_GRANTED && Build.VERSION.SDK_INT >= 33) {
                DarkPillButton("允许通知权限", palette) { permLauncher.launch(Manifest.permission.POST_NOTIFICATIONS) }
                PlainPillButton("关闭通知", palette) { center.notifyOnComplete = false; notifyEnabled = false }
            } else {
                PlainPillButton("关闭系统通知", palette) { center.notifyOnComplete = false; notifyEnabled = false }
            }
            PlainPillButton("系统通知设置", palette) {
                runCatching {
                    val intent = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                    context.startActivity(intent)
                }
            }
        }
    }

    // Filter chips
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp)
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        listOf("全部 (${entries.size})", "进行中 (${entries.count { it.status in activeStates }})", "已完成", "失败").forEachIndexed { i, label ->
            val sel = filter == i
            Box(
                modifier = Modifier.clip(RoundedCornerShape(10.dp))
                    .background(if (sel) palette.ink else palette.fill)
                    .clickable { filter = i }
                    .padding(horizontal = 14.dp, vertical = 9.dp)
            ) {
                Text(label, color = if (sel) palette.paper else palette.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            }
        }
    }

    val filtered = entries.filter {
        when (filter) {
            1 -> it.status in activeStates
            2 -> it.status == DownloadUiStatus.SUCCESSFUL
            3 -> it.status == DownloadUiStatus.FAILED
            else -> true
        }
    }

    if (filtered.isEmpty()) {
        Text(
            text = if (entries.isEmpty()) "还没有下载记录。在网页里点击下载链接后，文件会出现在这里。" else "该分类下没有下载记录。",
            color = palette.mute, fontSize = 15.sp, lineHeight = 22.sp,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 20.dp),
        )
        return
    }

    Column(modifier = Modifier.padding(horizontal = 20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        filtered.forEach { entry ->
            DownloadRow(entry, palette, center, onChange = ::refresh)
        }
    }
}

private val activeStates = listOf(DownloadUiStatus.PENDING, DownloadUiStatus.RUNNING, DownloadUiStatus.PAUSED)

private fun centerPermissionState(center: DownloadCenter): Int =
    if (center.canPostNotifications()) android.content.pm.PackageManager.PERMISSION_GRANTED
    else android.content.pm.PackageManager.PERMISSION_DENIED

@Composable
private fun DownloadRow(entry: DownloadEntry, palette: MugiPalette, center: DownloadCenter, onChange: () -> Unit) {
    var confirmDelete by remember(entry.record.id) { mutableStateOf(false) }
    val pct = if (entry.totalBytes > 0) ((entry.downloadedBytes * 100) / entry.totalBytes).toInt().coerceIn(0, 100) else 0

    Column(
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(palette.fill).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(entry.record.name, color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Text(statusLabel(entry, pct), color = palette.mute, fontSize = 12.sp)
        }
        if (entry.status == DownloadUiStatus.RUNNING || entry.status == DownloadUiStatus.PENDING) {
            Box(modifier = Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(palette.paper)) {
                Box(
                    modifier = Modifier.fillMaxWidth(if (entry.totalBytes > 0) (pct / 100f).coerceIn(0.03f, 1f) else 0.3f).height(4.dp)
                        .background(palette.ink)
                )
            }
        }
        Text(entry.record.url, color = palette.mute, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            when (entry.status) {
                DownloadUiStatus.SUCCESSFUL -> {
                    if (entry.localFileExists) {
                        DarkPillButton("打开", palette) { runCatching { center.openInSystem(entry) } }
                        PlainPillButton("分享", palette) { runCatching { center.share(entry) } }
                    }
                }
                DownloadUiStatus.FAILED -> {
                    DarkPillButton("重试", palette) { center.retry(entry); onChange() }
                }
                in activeStates -> {
                    DarkPillButton("取消下载", palette) { center.remove(entry.record.id, true); onChange() }
                }
                else -> Unit
            }
            if (confirmDelete) {
                PlainPillButton("确认删除", palette) { center.remove(entry.record.id, true); onChange() }
                PlainPillButton("保留文件仅移除记录", palette) {
                    center.remove(entry.record.id, deleteFile = false)
                    onChange()
                }
            } else if (entry.status !in activeStates) {
                PlainPillButton("删除", palette) { confirmDelete = true }
            }
        }
    }
}

private fun statusLabel(entry: DownloadEntry, pct: Int): String = when (entry.status) {
    DownloadUiStatus.PENDING -> "等待中"
    DownloadUiStatus.RUNNING -> if (entry.totalBytes > 0) "$pct% · ${DownloadCenter.formatSize(entry.downloadedBytes)}" else "下载中"
    DownloadUiStatus.PAUSED -> "已暂停"
    DownloadUiStatus.SUCCESSFUL -> "已完成 · ${DownloadCenter.formatSize(entry.totalBytes.coerceAtLeast(0))}"
    DownloadUiStatus.FAILED -> "下载失败（${reasonText(entry.reason)}）"
    DownloadUiStatus.UNKNOWN -> "记录已失效"
}

private fun reasonText(reason: Int): String = when (reason) {
    1000 -> "网络错误"
    1004 -> "存储空间不足"
    1006 -> "找不到文件或链接失效"
    1007 -> "HTTP 错误"
    1008 -> "下载已暂停"
    1001 -> "未知错误"
    else -> "代码 $reason"
}
