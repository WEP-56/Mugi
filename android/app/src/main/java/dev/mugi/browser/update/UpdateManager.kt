package dev.mugi.browser.update

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

internal sealed interface DownloadState {
    data object None : DownloadState
    data class Downloading(val progress: Int, val message: String) : DownloadState
    data class Ready(val file: File, val apk: RemoteAsset) : DownloadState
    data class Failed(val reason: String) : DownloadState
}

/**
 * Checks GitHub releases with `android-v*` tags, downloads APK into private cache,
 * verifies SHA-256 (from GitHub asset digest or SHA256SUMS.txt) and hands off to the system installer.
 * Never auto-installs.
 */
internal class UpdateManager(private val context: Context) {
    private val prefs = context.getSharedPreferences("mugi-update", Context.MODE_PRIVATE)
    private val mutableStatus = MutableStateFlow<UpdateStatus>(UpdateStatus.Idle)
    val status = mutableStatus.asStateFlow()
    private val mutableDownload = MutableStateFlow<DownloadState>(DownloadState.None)
    val download = mutableDownload.asStateFlow()

    @Volatile private var cancelled = false

    private val localVersion: String
        get() = runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "0.1.0"
        }.getOrDefault("0.1.0")

    suspend fun check() {
        if (mutableStatus.value == UpdateStatus.Checking) return
        mutableStatus.value = UpdateStatus.Checking
        mutableDownload.value = DownloadState.None
        cancelled = false
        val result = withContext(Dispatchers.IO) { doCheck() }
        mutableStatus.value = result
    }

    fun reset() {
        mutableStatus.value = UpdateStatus.Idle
        mutableDownload.value = DownloadState.None
    }

    private fun doCheck(): UpdateStatus {
        // Official GitHub API first, then GitHub's public Atom feed via mirrors (Atom is not rate-limited like REST).
        val endpoints = listOf(
            "https://api.github.com/repos/WEP-56/Mugi/releases?per_page=30",
            "https://gh-proxy.com/https://api.github.com/repos/WEP-56/Mugi/releases?per_page=30",
            "https://ghfast.top/https://api.github.com/repos/WEP-56/Mugi/releases?per_page=30",
            "https://github.com/WEP-56/Mugi/releases.atom",
            "https://gh-proxy.com/https://github.com/WEP-56/Mugi/releases.atom",
            "https://ghfast.top/https://github.com/WEP-56/Mugi/releases.atom",
        )
        var lastError = "无法连接更新服务器"
        for (endpoint in endpoints) {
            try {
                val body = httpGet(endpoint, maxBytes = 4 * 1024 * 1024) ?: continue
                val text = body.toString(Charsets.UTF_8)
                if (endpoint.endsWith(".atom")) {
                    val atom = AtomReleases.parse(text)
                    // Atom lists newest tags; inspect up to the first few android tags via per-tag API or HTML page.
                    val tag = atom.firstOrNull { it.startsWith("android-v") && SemVer.fromAndroidTag(it) != null }
                    if (tag == null) continue
                    if (SemVer.fromAndroidTag(tag)!! <= SemVer.local(localVersion)) return UpdateStatus.UpToDate
                    // Resolve full release metadata (notes + assets) by tag.
                    val detailUrl = "https://api.github.com/repos/WEP-56/Mugi/releases/tags/$tag"
                    val detail = httpGet(detailUrl, maxBytes = 4 * 1024 * 1024)?.toString(Charsets.UTF_8)
                    val wrapped = detail?.let { "[${it.trim()}]" }
                    val release = wrapped?.let { AndroidRelease.fromReleasesJson(it, localVersion) }
                    if (release != null && release.version > SemVer.local(localVersion)) {
                        val apk = release.bestApk(Build.SUPPORTED_ABIS.toList())
                        if (apk != null) return UpdateStatus.Available(release, apk)
                        lastError = "新版本没有适用于当前设备的安装包"
                    }
                    continue
                }
                val release = AndroidRelease.fromReleasesJson(text, localVersion)
                if (release == null) {
                    // Valid JSON array with zero Android releases means only Windows releases have been published.
                    if (text.trimStart().startsWith("[")) return UpdateStatus.UpToDate
                    lastError = "更新源返回的数据格式无效"
                    continue
                }
                if (!isNewer(release, localVersion)) return UpdateStatus.UpToDate
                val apk = release.bestApk(Build.SUPPORTED_ABIS.toList())
                if (apk == null) {
                    lastError = "新版本没有适用于当前设备的安装包"
                    continue
                }
                return UpdateStatus.Available(release, apk)
            } catch (e: Exception) {
                lastError = e.message ?: lastError
            }
        }
        return UpdateStatus.Failed(lastError)
    }

    suspend fun downloadAndInstall() {
        val current = mutableStatus.value as? UpdateStatus.Available ?: return
        val st = mutableDownload.value
        if (st is DownloadState.Downloading) return
        cancelled = false
        withContext(Dispatchers.IO) {
            try {
                val dir = File(context.cacheDir, "updates").apply { mkdirs() }
                dir.listFiles()?.forEach { it.delete() }
                val target = File(dir, current.apk.name)
                val urls = listOf(
                    current.apk.url,
                    "https://gh-proxy.com/${current.apk.url}",
                    "https://ghfast.top/${current.apk.url}",
                )
                var lastErr = "下载失败"
                var done = false
                for (u in urls) {
                    try {
                        downloadFile(u, target, current.apk.size)
                        verify(target, current.release, current.apk)
                        mutableDownload.value = DownloadState.Ready(target, current.apk)
                        done = true
                        break
                    } catch (e: Exception) {
                        target.delete()
                        if (cancelled) throw e
                        lastErr = e.message ?: "下载失败"
                    }
                }
                if (!done) mutableDownload.value = DownloadState.Failed(lastErr)
            } catch (e: Exception) {
                mutableDownload.value = DownloadState.Failed(e.message ?: "下载已取消")
            }
        }
        val ready = mutableDownload.value as? DownloadState.Ready ?: return
        withContext(Dispatchers.Main) { promptInstall(ready.file) }
    }

    fun cancelDownload() {
        cancelled = true
    }

    private fun verify(file: File, release: AndroidRelease, apk: RemoteAsset) {
        val expected = apk.sha256 ?: run {
            // Fetch SHA256SUMS.txt from the same release for independent verification.
            val sumsAsset = release.assets.firstOrNull { it.name == "SHA256SUMS.txt" }
            val text = sumsAsset?.let {
                runCatching { httpGet(it.url, maxBytes = 1024 * 1024)?.toString(Charsets.UTF_8) }.getOrNull()
            }
            text?.let { release.checksumFrom(it, apk.name) }
        }
        requireNotNull(expected) { "发布包缺少 SHA-256 校验信息，已中止安装" }
        val actual = sha256(file)
        require(actual.equals(expected, ignoreCase = true)) { "APK 校验和不匹配，已中止安装" }
    }

    private fun downloadFile(url: String, target: File, expectedSize: Long) {
        val conn = open(url)
        try {
            if (conn.responseCode !in 200..299) throw IllegalStateException("服务器响应 ${conn.responseCode}")
            val total = if (expectedSize > 0) expectedSize else conn.contentLengthLong
            conn.inputStream.use { input ->
                FileOutputStream(target).use { out ->
                    val buf = ByteArray(64 * 1024)
                    var copied = 0L
                    while (true) {
                        if (cancelled) throw IllegalStateException("下载已取消")
                        val n = input.read(buf)
                        if (n < 0) break
                        out.write(buf, 0, n)
                        copied += n
                        if (total > 0) {
                            val pct = ((copied * 100) / total).toInt().coerceIn(0, 99)
                            mutableDownload.value = DownloadState.Downloading(pct, "正在下载 $pct%")
                        }
                    }
                    if (expectedSize > 0 && copied != expectedSize) throw IllegalStateException("文件大小不匹配")
                }
            }
        } finally {
            conn.disconnect()
        }
    }

    private fun httpGet(url: String, maxBytes: Int): ByteArray? {
        val conn = open(url)
        return try {
            if (conn.responseCode !in 200..299) return null
            conn.inputStream.use { input -> input.readNBytesLimited(maxBytes) }
        } finally {
            conn.disconnect()
        }
    }

    private fun InputStream.readNBytesLimited(max: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(8192)
        var total = 0
        while (true) {
            val n = read(buf)
            if (n < 0) break
            total += n
            require(total <= max) { "响应过大" }
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }

    private fun open(url: String): HttpURLConnection {
        val conn = URL(url).openConnection() as HttpURLConnection
        conn.connectTimeout = 8000
        conn.readTimeout = 15000
        conn.instanceFollowRedirects = true
        conn.setRequestProperty("User-Agent", "Mugi-Android-Update")
        conn.setRequestProperty("Accept", "application/vnd.github+json, application/octet-stream, text/plain, */*")
        return conn
    }

    fun promptInstall(file: File): String? {
        if (!file.isFile) return "安装包不存在"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
            val settings = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(settings)
            return "请在系统设置中允许安装来自 Mugi 的应用，完成后返回再次点击安装"
        }
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
        return null
    }

    fun openReleasePage() {
        val url = (status.value as? UpdateStatus.Available)?.release?.pageUrl
            ?: "https://github.com/WEP-56/Mugi/releases?q=android"
        openUrl(url)
    }

    fun openUrl(url: String) {
        runCatching {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }

    companion object {
        fun sha256(file: File): String {
            val digest = MessageDigest.getInstance("SHA-256")
            file.inputStream().use { input ->
                val buf = ByteArray(64 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    digest.update(buf, 0, n)
                }
            }
            return digest.digest().joinToString("") { "%02x".format(it) }
        }
    }
}
