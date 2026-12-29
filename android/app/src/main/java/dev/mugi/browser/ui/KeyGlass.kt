package dev.mugi.browser.ui

import android.graphics.RenderEffect
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.IntSize
import kotlin.math.roundToInt

// A WebView's hardware drawing commands must only run in its actual viewport.
// Replaying them in clipped glass layers can drop tiles from the visible page.
fun Modifier.previewGlass(page: GraphicsLayer, preview: () -> ImageBitmap?) =
    if (Build.VERSION.SDK_INT < 31) this else drawWithCache {
        val image = preview()
        val bounds = IntSize(size.width.roundToInt(), size.height.roundToInt())
        page.record(size = bounds) {
            if (image != null) drawImage(image, dstSize = bounds)
        }
        onDrawWithContent { drawContent() }
    }

// Record only the page, never the controls. Replaying the display list avoids bitmap readbacks.
fun Modifier.glassSource(page: GraphicsLayer) =
    if (Build.VERSION.SDK_INT < 31) this else drawWithContent {
        page.record { this@drawWithContent.drawContent() }
        drawLayer(page)
    }

@RequiresApi(33)
private class EdgeLens {
    private val shader = RuntimeShader("""
        uniform shader scene;
        uniform float2 extent;
        uniform float radius;
        uniform float depth;
        half4 main(float2 xy) {
            float2 p = xy - extent;
            float2 q = abs(p) - (extent - radius);
            float2 d = max(q, float2(0.0));
            float dist = length(d) + min(max(q.x, q.y), 0.0) - radius;
            float2 n = length(d) > 0.001 ? d / length(d)
                       : (q.x > q.y ? float2(1,0) : float2(0,1));
            float edge = smoothstep(-depth, 0.0, dist);
            float2 uv = xy - sign(p) * n * (edge * edge * depth * 0.76);
            return scene.eval(uv);
        }
    """.trimIndent())

    fun filter(w: Float, h: Float, corner: Float, depth: Float, blur: RenderEffect): RenderEffect {
        shader.setFloatUniform("extent", w / 2, h / 2)
        shader.setFloatUniform("radius", corner)
        shader.setFloatUniform("depth", depth)
        return RenderEffect.createChainEffect(RenderEffect.createRuntimeShaderEffect(shader, "scene"), blur)
    }
}

@Composable
fun KeyGlass(
    page: GraphicsLayer,
    dark: Boolean,
    cornerDp: Float,
    expansion: Float,
    leftDp: () -> Float,
    bottomDp: () -> Float,
) {
    if (Build.VERSION.SDK_INT >= 31) {
        val lens = remember { if (Build.VERSION.SDK_INT >= 33) runCatching { EdgeLens() }.getOrNull() else null }
        Box(Modifier.fillMaxSize().graphicsLayer {
            val sigma = mix(5f, 10f, expansion).dp.toPx()
            val blur = RenderEffect.createBlurEffect(sigma, sigma, Shader.TileMode.CLAMP)
            renderEffect = (if (Build.VERSION.SDK_INT >= 33 && lens != null) {
                lens.filter(size.width, size.height, cornerDp.dp.toPx(), mix(10f, 16f, expansion).dp.toPx(), blur)
            } else blur).asComposeRenderEffect()
        }.drawWithContent {
            val x = leftDp().dp.toPx()
            val y = page.size.height - bottomDp().dp.toPx() - size.height
            scale(mix(1.065f, 1.025f, expansion)) { translate(-x, -y) { drawLayer(page) } }
        })
    }
    Box(Modifier.fillMaxSize().drawWithCache {
        val tint = if (dark) Color(0xff18191e) else Color(0xfffcfcff)
        val opacity = if (Build.VERSION.SDK_INT < 31) .93f else
            if (dark) mix(.72f, .62f, expansion) else mix(.66f, .58f, expansion)
        val wash = Brush.verticalGradient(
            0f to tint.copy(alpha = opacity + .06f),
            .52f to tint.copy(alpha = opacity - .055f),
            1f to tint.copy(alpha = opacity),
        )
        val rim = Brush.linearGradient(
            0f to Color.White.copy(alpha = if (dark) .48f else .98f),
            .34f to Color.White.copy(alpha = .24f),
            .68f to Color.Black.copy(alpha = .07f),
            1f to Color.White.copy(alpha = if (dark) .3f else .95f),
        )
        val light = Brush.radialGradient(
            colors = listOf(Color.White.copy(alpha = if (dark) .12f else .31f), Color.Transparent),
            center = Offset(size.width * .16f, -size.height * .12f),
            radius = size.maxDimension * .77f,
        )
        val corner = CornerRadius(cornerDp.dp.toPx())
        val line = Stroke(1.8.dp.toPx())
        onDrawBehind {
            drawRect(wash)
            drawRect(light)
            drawRoundRect(rim, cornerRadius = corner, style = line)
        }
    })
}
