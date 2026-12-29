package dev.mugi.browser.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.Tab

/** Draw over the shared capsule without changing its layout or touch targets. */
@Composable
internal fun AddressProgress(content: BrowserContent, tab: Tab) {
    val percent = content.loadingProgress(tab) ?: return
    val fraction = remember(tab.id) { Animatable(0f) }
    val opacity = remember(tab.id) { Animatable(0f) }
    val quiet = LocalQuietMotion.current
    LaunchedEffect(tab.id, percent, quiet) {
        if (percent == 100) {
            if (opacity.value == 0f) return@LaunchedEffect
            fraction.animateTo(1f, tween(if (quiet) 0 else 120))
            opacity.animateTo(0f, tween(if (quiet) 0 else 220))
        } else {
            val target = percent / 100f
            if (target < fraction.value) fraction.snapTo(0f)
            opacity.snapTo(1f)
            fraction.animateTo(target, tween(if (quiet) 0 else 110))
        }
    }
    Spacer(Modifier.fillMaxSize().drawWithCache {
        val stroke = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round)
        val inset = stroke.width / 2
        val radius = size.height / 2
        val outline = Path().apply {
            moveTo(radius, inset)
            lineTo(size.width - radius, inset)
            arcTo(Rect(size.width - size.height + inset, inset, size.width - inset, size.height - inset),
                -90f, 180f, false)
            lineTo(radius, size.height - inset)
            arcTo(Rect(inset, inset, size.height - inset, size.height - inset), 90f, 180f, false)
            close()
        }
        val measure = PathMeasure().apply { setPath(outline, true) }
        val segment = Path()
        onDrawBehind {
            if (opacity.value > 0f) {
                segment.reset()
                measure.getSegment(0f, measure.length * fraction.value, segment)
                drawPath(segment, Color(0xFF2583FF), alpha = opacity.value, style = stroke)
            }
        }
    })
}
