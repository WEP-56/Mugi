package dev.mugi.browser.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.google.zxing.*
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import com.google.zxing.qrcode.QRCodeWriter
import com.journeyapps.barcodescanner.BarcodeView
import com.journeyapps.barcodescanner.CameraPreview
import com.journeyapps.barcodescanner.DefaultDecoderFactory
import dev.mugi.browser.live.Addresses
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.net.URI

internal object QrCodec {
    fun encode(text: String, size: Int): IntArray {
        val matrix = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, size, size,
            mapOf(EncodeHintType.CHARACTER_SET to "UTF-8"))
        require(matrix.width == size)
        return IntArray(size * size) { if (matrix[it % size, it / size]) 0xff000000.toInt() else -1 }
    }

    fun decode(pixels: IntArray, width: Int, height: Int): String? {
        val source = RGBLuminanceSource(width, height, pixels)
        for (input in listOf(source, source.invert())) {
            try {
                return QRCodeReader().decode(BinaryBitmap(HybridBinarizer(input)),
                    mapOf(DecodeHintType.TRY_HARDER to true)).text
            } catch (_: ReaderException) { /* Try the opposite contrast. */ }
        }
        return null
    }
}

internal sealed interface ScanSource {
    data class Photo(val uri: Uri) : ScanSource
    class PageImage(val capture: suspend () -> Bitmap?) : ScanSource
}

private fun loadImage(context: Context, uri: Uri): Bitmap {
    require(uri.scheme == "content")
    return ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, uri)) { decoder, info, _ ->
        val dimension = maxOf(info.size.width, info.size.height)
        decoder.setTargetSampleSize(1 + (dimension - 1) / 2048)
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    }
}

private fun decodeImage(image: Bitmap): String? {
    val w = image.width
    val h = image.height
    val pixels = IntArray(w * h)
    image.getPixels(pixels, 0, w, 0, 0, w, h)
    image.recycle()
    return QrCodec.decode(pixels, w, h)
}

@Composable
private fun QrCard(title: String, close: () -> Unit, body: @Composable ColumnScope.() -> Unit) {
    val p = LocalMugiPalette.current
    Dialog(onDismissRequest = close) {
        Column(Modifier.fillMaxWidth().background(p.paper, RoundedCornerShape(26.dp))
            .verticalScroll(rememberScrollState()).padding(18.dp),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(title, color = p.ink, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            body()
            Text("关闭", color = p.mute, modifier = Modifier.fillMaxWidth().clickable(onClick = close)
                .padding(vertical = 10.dp), textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        }
    }
}

@Composable
private fun QrButton(label: String, action: () -> Unit) {
    val p = LocalMugiPalette.current
    Box(Modifier.fillMaxWidth().height(46.dp).clip(RoundedCornerShape(18.dp))
        .background(p.ink).clickable(onClick = action), contentAlignment = Alignment.Center) {
        Text(label, color = p.paper)
    }
}

@Composable
internal fun PageQr(url: String, close: () -> Unit) = key(url) {
    val p = LocalMugiPalette.current
    var image by remember { mutableStateOf<Bitmap?>(null) }
    var failed by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        image = withContext(Dispatchers.Default) {
            runCatching {
                Bitmap.createBitmap(QrCodec.encode(url, 768), 768, 768, Bitmap.Config.ARGB_8888)
            }.getOrNull()
        }
        failed = image == null
    }
    QrCard("网页二维码", close) {
        image?.let {
            Image(it.asImageBitmap(), "网页二维码", Modifier.fillMaxWidth().aspectRatio(1f),
                filterQuality = FilterQuality.None)
        }
        Text(if (failed) "网址太长，无法生成二维码" else Uri.parse(url).host.orEmpty(), color = p.mute)
    }
}

@Composable
internal fun Scanner(image: ScanSource?, album: () -> Unit, open: (String) -> Unit, close: () -> Unit) = key(image) {
    val ctx = LocalContext.current
    val p = LocalMugiPalette.current
    var result by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var granted by remember {
        mutableStateOf(ctx.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED)
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        granted = it
        if (!it) error = "相机权限未开启，仍可从相册识别"
    }
    LaunchedEffect(Unit) {
        if (image != null) {
            result = runCatching {
                val bitmap = when (image) {
                    is ScanSource.Photo -> withContext(Dispatchers.IO) { loadImage(ctx, image.uri) }
                    is ScanSource.PageImage -> image.capture()
                }
                bitmap?.let { withContext(Dispatchers.Default) { decodeImage(it) } }
            }.getOrNull()
            if (result == null) error = "未识别到二维码，请换一张图片"
        } else if (!granted) permission.launch(Manifest.permission.CAMERA)
    }
    QrCard(if (result == null) "扫一扫" else "识别结果", close) {
        val text = result
        if (text != null) {
            val target = remember(text) { Addresses.webUrl(text.trim()) }
            if (target != null) Text(URI(target).host, color = p.ink, fontWeight = FontWeight.Bold)
            Text(text, color = p.mute, maxLines = 6, overflow = TextOverflow.Ellipsis)
            if (target != null) QrButton("打开网页") { open(target) }
            QrButton("复制内容") { ctx.copyText(text); close() }
        } else {
            if (error == null && image == null && granted) {
                CameraScanner({ result = it }, { error = "无法使用相机，请从相册识别" })
            }
            Text(error ?: if (image == null) "将二维码放在取景框中" else "正在识别…", color = p.mute)
            QrButton("从相册选择") { result = null; album() }
        }
    }
}

@Composable
private fun CameraScanner(found: (String) -> Unit, failed: () -> Unit) {
    val context = LocalContext.current
    val camera = remember {
        BarcodeView(context).apply {
            decoderFactory = DefaultDecoderFactory(listOf(BarcodeFormat.QR_CODE))
            addStateListener(object : CameraPreview.StateListener {
                override fun cameraError(error: Exception) = failed()
                override fun previewSized() {}
                override fun previewStarted() {}
                override fun previewStopped() {}
                override fun cameraClosed() {}
            })
        }
    }
    AndroidView({ camera }, Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(16.dp)))
    LifecycleResumeEffect(camera) {
        camera.decodeSingle { found(it.text) }
        camera.resume()
        onPauseOrDispose {
            camera.stopDecoding()
            camera.pause()
        }
    }
}
