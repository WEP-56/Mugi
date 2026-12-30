package dev.mugi.browser.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.provider.MediaStore
import android.widget.Toast
import androidx.core.content.FileProvider
import dev.mugi.browser.contract.HeldImage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.OutputStream

internal fun Context.shareLink(url: String, title: String? = null) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url)
    if (title != null) send.putExtra(Intent.EXTRA_SUBJECT, title)
    runCatching { startActivity(Intent.createChooser(send, "分享链接")) }
        .onFailure { Toast.makeText(this, "无法打开分享", Toast.LENGTH_SHORT).show() }
}

internal enum class PictureAction { SAVE, COPY, SHARE }

private fun Bitmap.writePng(out: OutputStream) {
    out.use { check(compress(Bitmap.CompressFormat.PNG, 100, it)) }
}

private fun Context.savePng(image: Bitmap) {
    val fields = ContentValues().apply {
        put(MediaStore.Images.Media.DISPLAY_NAME, "Mugi-${System.currentTimeMillis()}.png")
        put(MediaStore.Images.Media.MIME_TYPE, "image/png")
        put(MediaStore.Images.Media.IS_PENDING, 1)
    }
    val uri = checkNotNull(contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, fields))
    try {
        image.writePng(checkNotNull(contentResolver.openOutputStream(uri)))
        fields.clear()
        fields.put(MediaStore.Images.Media.IS_PENDING, 0)
        check(contentResolver.update(uri, fields, null, null) == 1)
    } catch (error: Exception) {
        contentResolver.delete(uri, null, null)
        throw error
    }
}

internal suspend fun Context.exportPicture(image: HeldImage, action: PictureAction) {
    try {
        val bitmap = checkNotNull(image.capture())
        val uri = withContext(Dispatchers.IO) {
            if (action == PictureAction.SAVE) {
                savePng(bitmap)
                return@withContext null
            }
            val folder = File(cacheDir, "shared-images").apply { mkdirs() }
            val cutoff = System.currentTimeMillis() - 86_400_000
            folder.listFiles()?.filter { it.lastModified() < cutoff }?.forEach { it.delete() }
            val file = File.createTempFile("image-", ".png", folder)
            bitmap.writePng(file.outputStream())
            FileProvider.getUriForFile(this@exportPicture, "$packageName.fileprovider", file)
        }
        when (action) {
            PictureAction.SAVE -> Toast.makeText(this, "已保存到相册", Toast.LENGTH_SHORT).show()
            PictureAction.COPY -> {
                val clip = ClipData.newUri(contentResolver, "图片", checkNotNull(uri))
                getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
                if (android.os.Build.VERSION.SDK_INT < 33) Toast.makeText(this, "已复制图片", Toast.LENGTH_SHORT).show()
            }
            PictureAction.SHARE -> {
                val send = Intent(Intent.ACTION_SEND).setType("image/png")
                    .putExtra(Intent.EXTRA_STREAM, checkNotNull(uri))
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                startActivity(Intent.createChooser(send, "分享图片"))
            }
        }
    } catch (cancel: CancellationException) {
        throw cancel
    } catch (_: Exception) {
        Toast.makeText(this, "无法读取图片，请让图片完整显示后重试", Toast.LENGTH_SHORT).show()
    }
}
