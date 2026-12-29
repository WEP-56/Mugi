package dev.mugi.browser.live

import android.app.AlertDialog
import android.app.DownloadManager
import android.net.Uri
import android.os.Environment
import android.view.View
import android.view.ViewGroup
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

/** Activity-scoped system UI. No picker, file permission or download runs during the guide. */
internal class WebActions(private val activity: ComponentActivity) {
    private var upload: ValueCallback<Array<Uri>>? = null
    private val single = activity.registerForActivityResult(ActivityResultContracts.OpenDocument()) {
        finishPick(listOfNotNull(it))
    }
    private val multiple = activity.registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments(), ::finishPick)

    private fun finishPick(files: List<Uri>) {
        val selected = files.filter { it.scheme == "content" }
        val callback = upload
        upload = null
        callback?.onReceiveValue(if (selected.isEmpty()) null else selected.toTypedArray())
    }

    fun choose(callback: ValueCallback<Array<Uri>>, params: WebChromeClient.FileChooserParams): Boolean {
        if (upload != null || params.mode !in listOf(
                WebChromeClient.FileChooserParams.MODE_OPEN,
                WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE,
            )) return false
        val types = params.acceptTypes.flatMap { it.split(',') }.map { it.trim() }
            .filter { '/' in it }.ifEmpty { listOf("*/*") }
        val picker = if (params.mode == WebChromeClient.FileChooserParams.MODE_OPEN) single else multiple
        upload = callback
        runCatching { picker.launch(types.toTypedArray()) }.onFailure { cancelUpload() }
        return true
    }

    private fun cancelUpload() {
        val callback = upload
        upload = null
        callback?.onReceiveValue(null)
    }

    private var fullView: View? = null
    val isFullscreen get() = fullView != null
    private var barBehavior = WindowInsetsControllerCompat.BEHAVIOR_DEFAULT
    private var onExit: WebChromeClient.CustomViewCallback? = null
    private val back = object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() = exitFullscreen()
    }

    fun fullscreen(view: View, callback: WebChromeClient.CustomViewCallback) {
        if (fullView != null) return callback.onCustomViewHidden()
        fullView = view
        onExit = callback
        view.setBackgroundColor(android.graphics.Color.BLACK)
        activity.addContentView(view, ViewGroup.LayoutParams(-1, -1))
        view.requestFocus()
        activity.onBackPressedDispatcher.addCallback(back)
        WindowCompat.getInsetsController(activity.window, view).apply {
            barBehavior = systemBarsBehavior
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }
    }

    fun exitFullscreen() {
        val view = fullView ?: return
        fullView = null
        back.remove()
        WindowCompat.getInsetsController(activity.window, view).apply {
            systemBarsBehavior = barBehavior
            show(WindowInsetsCompat.Type.systemBars())
        }
        (view.parent as? ViewGroup)?.removeView(view)
        val callback = onExit
        onExit = null
        callback?.onCustomViewHidden()
    }

    private var prompt: AlertDialog? = null
    fun dispose() {
        prompt?.dismiss()
        cancelUpload()
        exitFullscreen()
    }

    fun download(raw: String, disposition: String?, mime: String?, ua: String?) {
        if (prompt != null || activity.isFinishing || activity.isDestroyed) return
        val url = Addresses.webUrl(raw)
        if (url == null) {
            Toast.makeText(activity, "仅支持 HTTP 和 HTTPS 下载链接", Toast.LENGTH_SHORT).show()
            return
        }
        val uri = Uri.parse(url)
        val name = URLUtil.guessFileName(url, disposition, mime)
            .replace(Regex("""[\\/\p{C}]"""), "_").trim(' ', '.').take(80).ifBlank { "download" }
        prompt = AlertDialog.Builder(activity)
            .setTitle("下载文件？")
            .setMessage("$name\n\n来自 ${uri.scheme}://${uri.authority}")
            .setNegativeButton("取消", null)
            .setPositiveButton("下载") { _, _ ->
                // System downloads only receive the public URL, never WebView profile cookies.
                val result = runCatching {
                    val request = DownloadManager.Request(uri)
                        .setTitle(name)
                        .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
                        .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                    if (!ua.isNullOrBlank()) request.addRequestHeader("User-Agent", ua)
                    activity.getSystemService(DownloadManager::class.java).enqueue(request)
                }
                Toast.makeText(activity, if (result.isSuccess) "已交给系统下载" else "无法开始下载", Toast.LENGTH_SHORT).show()
            }.setOnDismissListener { prompt = null }.show()
    }
}
