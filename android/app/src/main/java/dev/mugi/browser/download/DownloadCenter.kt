package dev.mugi.browser.download

import android.app.DownloadManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Environment
import android.webkit.URLUtil
import androidx.core.content.FileProvider
import com.google.gson.Gson
import com.google.gson.reflect.TypeToken
import dev.mugi.browser.live.Addresses
import java.io.File

internal data class DownloadRecord(
    val id: Long,
    val url: String,
    val name: String,
    val mimeType: String? = null,
    val startedAt: Long = System.currentTimeMillis(),
    val deletedLocalFile: Boolean = false,
)

internal enum class DownloadUiStatus {
    PENDING, RUNNING, PAUSED, SUCCESSFUL, FAILED, UNKNOWN
}

internal data class DownloadEntry(
    val record: DownloadRecord,
    val status: DownloadUiStatus,
    val downloadedBytes: Long,
    val totalBytes: Long,
    val reason: Int = 0,
    val localUri: String? = null, // content:// URI from DownloadManager or file:// via FileProvider
    val localFileExists: Boolean,
)

/**
 * Tracks downloads enqueued by Mugi (plus merges system DownloadManager rows owned by Mugi).
 * Downloads themselves run inside the system DownloadManager, which also shows system notifications
 * when `setNotificationVisibility(VISIBILITY_VISIBLE_NOTIFY_COMPLETED)` is used.
 */
internal class DownloadCenter(private val context: Context) {
    private val prefs = context.getSharedPreferences("mugi-downloads", Context.MODE_PRIVATE)
    private val dm = context.getSystemService(DownloadManager::class.java)
    private val gson = Gson()

    fun records(): List<DownloadRecord> {
        val json = prefs.getString("records", null) ?: return emptyList()
        return runCatching {
            val type = object : TypeToken<List<DownloadRecord>>() {}.type
            val list: List<DownloadRecord> = gson.fromJson(json, type)
            list.filter { it.id != -1L }.distinctBy { it.id }
        }.getOrDefault(emptyList())
    }

    private fun writeRecords(list: List<DownloadRecord>) {
        prefs.edit().putString("records", gson.toJson(list.take(300))).apply()
    }

    var notifyOnComplete: Boolean
        get() = prefs.getBoolean("notify_on_complete", true)
        set(value) { prefs.edit().putBoolean("notify_on_complete", value).apply() }

    fun canPostNotifications(): Boolean {
        return android.os.Build.VERSION.SDK_INT < 33 ||
            androidx.core.content.ContextCompat.checkSelfPermission(context, android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED
    }

    fun enqueue(rawUrl: String, disposition: String?, mime: String?, ua: String?): Result<Long> {
        val url = Addresses.webUrl(rawUrl) ?: return Result.failure(IllegalArgumentException("仅支持 HTTP / HTTPS 下载链接"))
        val uri = Uri.parse(url)
        val name = URLUtil.guessFileName(url, disposition, mime)
            .replace(Regex("""[\\/\p{C}]"""), "_").trim(' ', '.').take(100).ifBlank { "download" }
        val useSystemNotification = notifyOnComplete && canPostNotifications()
        return runCatching {
            val req = DownloadManager.Request(uri)
                .setTitle(name)
                .setDescription("Mugi 下载")
                .apply { if (!mime.isNullOrBlank()) setMimeType(mime) }
                .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
                .setNotificationVisibility(
                    if (useSystemNotification) DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED
                    else DownloadManager.Request.VISIBILITY_HIDDEN
                )
                .setAllowedOverMetered(true)
                .setAllowedOverRoaming(true)
            if (!ua.isNullOrBlank()) req.addRequestHeader("User-Agent", ua)
            val id = dm.enqueue(req)
            writeRecords(listOf(DownloadRecord(id, url, name, mime)) + records().filterNot { it.id == id })
            id
        }
    }

    fun snapshot(): List<DownloadEntry> {
        val allRecords = records().toMutableList()
        val knownIds = allRecords.map { it.id }.toSet()
        // Also discover downloads owned by this app that survived process restart or cleared prefs.
        runCatching {
            val q = DownloadManager.Query()
            dm.query(q)?.use { cursor ->
                while (cursor.moveToNext()) {
                    val id = cursor.getLong(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_ID))
                    if (id in knownIds) continue
                    val localUri = cursor.getString(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_LOCAL_URI))
                    val title = cursor.getString(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_TITLE))
                    val mime = cursor.getString(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_MEDIA_TYPE))
                    val uri = cursor.getString(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_URI)) ?: ""
                    if (uri.isBlank()) continue
                    val cleanUrl = Addresses.webUrl(uri) ?: continue
                    allRecords += DownloadRecord(id, cleanUrl, title ?: URLUtil.guessFileName(cleanUrl, null, mime), mime, System.currentTimeMillis())
                }
            }
        }
        val merged = allRecords.distinctBy { it.id }
        val queryIds = merged.map { it.id }.toLongArray()
        val system = HashMap<Long, DownloadEntry>()
        if (queryIds.isNotEmpty()) {
            runCatching {
                val q = DownloadManager.Query().setFilterById(*queryIds)
                dm.query(q)?.use { cursor ->
                    while (cursor.moveToNext()) {
                        val id = cursor.getLong(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_ID))
                        val rec = merged.firstOrNull { it.id == id } ?: continue
                        val state = cursor.getInt(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS))
                        val downloaded = cursor.getLong(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR))
                        val total = cursor.getLong(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES))
                        val reason = cursor.getInt(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_REASON))
                        val localUri = cursor.getString(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_LOCAL_URI))
                        val status = when (state) {
                            DownloadManager.STATUS_PENDING -> DownloadUiStatus.PENDING
                            DownloadManager.STATUS_RUNNING -> DownloadUiStatus.RUNNING
                            DownloadManager.STATUS_PAUSED -> DownloadUiStatus.PAUSED
                            DownloadManager.STATUS_SUCCESSFUL -> DownloadUiStatus.SUCCESSFUL
                            DownloadManager.STATUS_FAILED -> DownloadUiStatus.FAILED
                            else -> DownloadUiStatus.UNKNOWN
                        }
                        val exists = if (status == DownloadUiStatus.SUCCESSFUL && !rec.deletedLocalFile) {
                            resolveOpenUri(localUri) != null
                        } else false
                        system[id] = DownloadEntry(rec, status, downloaded, total.coerceAtLeast(0L), reason, localUri, exists)
                    }
                }
            }
        }
        return merged.map { rec ->
            system[rec.id] ?: DownloadEntry(rec, DownloadUiStatus.UNKNOWN, 0L, 0L, localUri = null, localFileExists = false)
        }.sortedByDescending { it.record.startedAt }
    }

    fun remove(id: Long, deleteFile: Boolean) {
        val updated = records().filterNot { it.id == id }
        if (deleteFile) deleteDownloadedFile(id)
        runCatching { dm.remove(id) }
        writeRecords(updated)
    }

    private fun deleteDownloadedFile(id: Long) {
        runCatching {
            dm.query(DownloadManager.Query().setFilterById(id))?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val uriStr = cursor.getString(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_LOCAL_URI)) ?: return@use
                    val uri = Uri.parse(uriStr)
                    if (uri.scheme == "file") {
                        File(uri.path ?: return@use).delete()
                    } else {
                        runCatching { context.contentResolver.delete(uri, null, null) }
                    }
                }
            }
        }
    }

    fun retry(entry: DownloadEntry) {
        val idx = records().indexOfFirst { it.id == entry.record.id }
        if (idx >= 0) {
            runCatching { dm.remove(entry.record.id) }
            writeRecords(records().filterNot { it.id == entry.record.id })
        }
        enqueue(entry.record.url, null, entry.record.mimeType, null)
    }

    fun openUri(entry: DownloadEntry): Uri? {
        val raw = entry.localUri
        if (!entry.localFileExists) return null
        if (raw != null && raw.startsWith("file://")) {
            val f = File(Uri.parse(raw).path ?: return null)
            if (!f.exists()) return null
            return FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", f)
        }
        // content:// uri from DownloadManager: try querying resolved path or use directly
        if (raw != null && raw.startsWith("content://downloads")) {
            runCatching {
                dm.query(DownloadManager.Query().setFilterById(entry.record.id))?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val col = cursor.getColumnIndex(DownloadManager.COLUMN_LOCAL_FILENAME)
                        if (col >= 0) {
                            val path = cursor.getString(col)
                            if (!path.isNullOrBlank()) {
                                val f = File(path)
                                if (f.exists()) return FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", f)
                            }
                        }
                    }
                }
            }
        }
        return raw?.let { Uri.parse(it) }
    }

    private fun resolveOpenUri(localUri: String?): Boolean {
        if (localUri == null) return false
        return try {
            if (localUri.startsWith("file://")) File(Uri.parse(localUri).path ?: return false).isFile
            else context.contentResolver.openInputStream(Uri.parse(localUri))?.use { true } ?: false
        } catch (_: Exception) {
            false
        }
    }

    fun openInSystem(entry: DownloadEntry) {
        val uri = openUri(entry) ?: return
        val mime = entry.record.mimeType?.takeIf { it.isNotBlank() }
            ?: context.contentResolver.getType(uri)
            ?: "*/*"
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, mime)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(Intent.createChooser(intent, "打开下载的文件").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    fun share(entry: DownloadEntry) {
        val uri = openUri(entry) ?: return
        val mime = entry.record.mimeType?.takeIf { it.isNotBlank() }
            ?: context.contentResolver.getType(uri) ?: "*/*"
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mime
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        context.startActivity(Intent.createChooser(send, "分享文件").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    fun registerCompletionReceiver(onChange: () -> Unit): () -> Unit {
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(ctx: Context?, intent: Intent?) {
                if (intent?.action == DownloadManager.ACTION_DOWNLOAD_COMPLETE) onChange()
            }
        }
        val filter = IntentFilter(DownloadManager.ACTION_DOWNLOAD_COMPLETE)
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            context.registerReceiver(receiver, filter, Context.RECEIVER_EXPORTED)
        } else {
            @Suppress("UnspecifiedRegisterReceiverFlag")
            context.registerReceiver(receiver, filter)
        }
        return { runCatching { context.unregisterReceiver(receiver) } }
    }

    companion object {
        fun formatSize(bytes: Long): String = when {
            bytes < 0 -> "未知大小"
            bytes < 1024 -> "$bytes B"
            bytes < 1024 * 1024 -> "%.1f KB".format(bytes / 1024f)
            bytes < 1024L * 1024 * 1024 -> "%.1f MB".format(bytes / (1024f * 1024f))
            else -> "%.2f GB".format(bytes / (1024f * 1024f * 1024f))
        }
    }
}
