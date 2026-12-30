package dev.mugi.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.Tab
import kotlin.math.max

/**
 * Single-viewport page host matching PageLayer.tsx transitions:
 * - Keeps exactly ONE live Viewport (for current tab) and renders the outgoing tab via Thumbnail.
 * - Supports card-rect expand transition (from MagicKey / Manager) and directional slide transition.
 * - Supports in-tab back/forward/go slide transitions and live address-bar swipe follow.
 */
@Composable
fun PageStage(
    current: Tab,
    screenWidthDp: Float,
    screenHeightDp: Float,
    dir: Int,
    dark: Boolean,
    pendingFrom: TransitionFrom?,
    onConsumeTransition: () -> Unit,
    swipe: SpringFloat,
    content: BrowserContent,
    onScroll: (yPx: Int, deltaPx: Int, atEnd: Boolean) -> Unit,
    onImageHold: dev.mugi.browser.contract.OnImageHold,
    onLinkHold: (url: String, positionInWindow: Offset) -> Unit,
    modifier: Modifier = Modifier,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val palette = paletteOf(dark)
    val native = content.usesWebView(current)

    // Layer transition state (switching between different Tab IDs)
    val p = rememberSpringFloat(1f)
    val o = rememberSpringFloat(1f)
    var underTab by remember { mutableStateOf<Tab?>(null) }
    var activeSrc by remember { mutableStateOf<RectDp?>(null) }
    var lastTab by remember { mutableStateOf(current) }

    // In-tab navigation animation state (Back / Forward / Go / Reload)
    val cx = rememberSpringFloat(0f)
    val co = rememberSpringFloat(1f)
    var lastUrl by remember { mutableStateOf(current.page.url) }
    var lastRev by remember { mutableStateOf(current.revision) }
    var lastPrevUrl by remember { mutableStateOf(current.previous?.url) }
    var lastNextUrl by remember { mutableStateOf(current.next?.url) }

    LaunchedEffect(current.id) {
        if (current.id != lastTab.id) {
            val from = pendingFrom ?: TransitionFrom.Slide
            underTab = if (native && from == TransitionFrom.Slide) null else lastTab
            onConsumeTransition()
            when (from) {
                is TransitionFrom.Card -> {
                    activeSrc = from.rect
                    p.snap(0f)
                    o.snap(1f)
                    p.go(1f, Motion.Open, quiet, threshold = 0.001f)
                }
                TransitionFrom.Slide -> {
                    activeSrc = null
                    if (native) {
                        p.snap(1f)
                        o.snap(1f)
                    } else {
                        p.snap(0f)
                        o.snap(0f)
                        o.fade(1f)
                        p.go(1f, Motion.EdgeOut, quiet, threshold = 0.001f)
                    }
                }
            }
            lastTab = current
            lastUrl = current.page.url
            lastRev = current.revision
            lastPrevUrl = current.previous?.url
            lastNextUrl = current.next?.url
        }
    }

    // Clear the underlying thumbnail once transition settles
    LaunchedEffect(underTab) {
        if (underTab != null) {
            snapshotFlow { p.value }.collect { v ->
                if (v >= 0.998f) {
                    underTab = null
                    activeSrc = null
                }
            }
        }
    }

    // In-tab navigation animation (same tab ID, new URL or revision)
    LaunchedEffect(current.id, current.page.url, current.revision) {
        if (current.id == lastTab.id && (current.page.url != lastUrl || current.revision != lastRev)) {
            val by = when {
                current.page.url == lastUrl -> 0 // Reload
                lastPrevUrl == current.page.url && current.next?.url == lastUrl -> -1 // Back
                lastNextUrl == current.page.url && current.previous?.url == lastUrl -> 1 // Forward
                else -> 1 // Go
            }
            lastUrl = current.page.url
            lastRev = current.revision
            lastPrevUrl = current.previous?.url
            lastNextUrl = current.next?.url
            lastTab = current

            if (!native) {
                cx.snap(by * 48f)
                co.snap(0f)
                cx.go(0f, Motion.EdgeOut, quiet, threshold = 0.1f)
                co.fade(1f)
            }
        } else {
            lastTab = current
        }
    }

    val cardClipShape = remember {
        object : Shape {
            override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
                val src = activeSrc
                val t = p.value
                if (src == null || t >= 0.999f || screenWidthDp <= 0f) {
                    return Outline.Rectangle(Rect(0f, 0f, size.width, size.height))
                }
                val k = (src.w / screenWidthDp).coerceAtLeast(0.05f)
                val bottomInsetDp = max(0f, mix(screenHeightDp - src.h / k, 0f, t))
                val radiusDp = mix(11f / k, 0f, clamp(t, 0f, 1f))
                val bottomInsetPx = bottomInsetDp * density.density
                val radiusPx = radiusDp * density.density
                return Outline.Rounded(
                    RoundRect(
                        left = 0f,
                        top = 0f,
                        right = size.width,
                        bottom = (size.height - bottomInsetPx).coerceAtLeast(1f),
                        radiusX = radiusPx,
                        radiusY = radiusPx,
                    )
                )
            }
        }
    }

    Box(modifier = modifier.fillMaxSize().background(palette.paper)) {
        // Outgoing page thumbnail during transition
        underTab?.let { prev ->
            Box(modifier = Modifier.fillMaxSize()) {
                content.Thumbnail(prev, Modifier.fillMaxSize())
            }
        }

        // Active live viewport
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    val t = p.value
                    val src = activeSrc
                    transformOrigin = TransformOrigin(0f, 0f)
                    if (src != null) {
                        val k = (src.w / screenWidthDp.coerceAtLeast(1f)).coerceAtLeast(0.05f)
                        translationX = mix(src.x, 0f, t) * density.density
                        translationY = mix(src.y, 0f, t) * density.density
                        val sc = mix(k, 1f, t)
                        scaleX = sc
                        scaleY = sc
                        clip = t < 0.999f
                        shape = cardClipShape
                    } else {
                        translationX = mix(dir * screenWidthDp * 0.4f, 0f, t) * density.density
                        translationY = 0f
                        scaleX = 1f
                        scaleY = 1f
                        clip = false
                    }
                    alpha = o.value
                }
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        val followDp = followOf(swipe.value)
                        translationX = (if (native) followDp else cx.value + followDp) * density.density
                        alpha = if (native) 1f else co.value
                    }
            ) {
                content.Viewport(
                    tab = current,
                    modifier = Modifier.fillMaxSize(),
                    onScroll = onScroll,
                    onImageHold = onImageHold,
                    onLinkHold = onLinkHold,
                )
            }
        }
    }
}
