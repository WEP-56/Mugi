package dev.mugi.browser.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import dev.mugi.browser.contract.Action
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.BrowserState
import dev.mugi.browser.contract.Tab
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.roundToInt

private const val GRID_GAP = 10f
private const val LIST_ROW_H = 60f

private interface ManagerItemApi {
    fun beginDrag(id: Long)
    fun moveDrag(id: Long, centerXDp: Float, centerYDp: Float, windowPos: Offset)
    fun endDrag(id: Long, commit: Boolean)
    fun tap(id: Long, boundsInWindow: Rect?)
    fun close(id: Long)
}

@Composable
private fun ManagerItem(
    tab: Tab,
    slotX: Float,
    slotY: Float,
    grid: Boolean,
    widthDp: Float,
    heightDp: Float,
    thumbHeightDp: Float,
    sortable: Boolean,
    picking: Boolean,
    selected: Boolean,
    isCurrent: Boolean,
    badge: String,
    dragging: Boolean,
    palette: MugiPalette,
    scrollState: ScrollState,
    scrollerBounds: () -> Rect?,
    content: BrowserContent,
    api: ManagerItemApi,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()

    val x = rememberSpringFloat(slotX)
    val y = rememberSpringFloat(slotY)
    val lift = rememberSpringFloat(1f)

    var itemCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    var thumbCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val dragActive = remember { booleanArrayOf(false) }
    val blockTap = remember { booleanArrayOf(false) }

    val latestSlotX by rememberUpdatedState(slotX)
    val latestSlotY by rememberUpdatedState(slotY)
    val latestSortable by rememberUpdatedState(sortable)
    val latestQuiet by rememberUpdatedState(quiet)
    val latestW by rememberUpdatedState(widthDp)
    val latestH by rememberUpdatedState(heightDp)
    val latestApi by rememberUpdatedState(api)

    val firstPos = remember { booleanArrayOf(true) }
    LaunchedEffect(slotX, slotY) {
        if (dragActive[0]) return@LaunchedEffect
        if (firstPos[0]) {
            firstPos[0] = false
            x.snap(slotX)
            y.snap(slotY)
        } else {
            x.go(slotX, Motion.Move, latestQuiet, threshold = 0.2f)
            y.go(slotY, Motion.Move, latestQuiet, threshold = 0.2f)
        }
    }

    val labelBg by animateColorAsState(
        targetValue = when {
            selected -> palette.ink
            isCurrent -> palette.fill
            else -> Color.Transparent
        },
        animationSpec = tween(140),
        label = "itemBg",
    )
    val labelFg by animateColorAsState(
        targetValue = if (selected) palette.paper else palette.ink,
        animationSpec = tween(140),
        label = "itemFg",
    )

    Box(
        modifier = Modifier
            .width(widthDp.dp)
            .zIndex(if (dragging) 5f else 1f)
            .graphicsLayer {
                translationX = x.value * density.density
                translationY = y.value * density.density
                scaleX = lift.value
                scaleY = lift.value
            }
            .onGloballyPositioned { itemCoords = it }
            .pointerInput(tab.id) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    blockTap[0] = false
                    val pointerId = down.id
                    val startLocal = down.position
                    val startWin = itemCoords?.takeIf { it.isAttached }?.localToWindow(startLocal) ?: Offset.Zero
                    var holdJob: Job? = null
                    var active = false
                    var ox = 0f
                    var oy = 0f
                    var startScrollPx = 0

                    if (latestSortable) {
                        holdJob = scope.launch {
                            delay(280)
                            active = true
                            dragActive[0] = true
                            blockTap[0] = true
                            ox = x.value
                            oy = y.value
                            startScrollPx = scrollState.value
                            lift.go(1.06f, Motion.Move, latestQuiet)
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            latestApi.beginDrag(tab.id)
                        }
                    }

                    var committed = true
                    try {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Main)
                            val change = event.changes.firstOrNull { it.id == pointerId }
                            if (change == null) {
                                committed = false
                                break
                            }
                            if (!change.pressed) {
                                if (active) change.consume()
                                break
                            }
                            val curWin = itemCoords?.takeIf { it.isAttached }?.localToWindow(change.position) ?: startWin
                            if (!active) {
                                val distPx = hypot(curWin.x - startWin.x, curWin.y - startWin.y)
                                if (distPx > 8f * density.density) {
                                    holdJob?.cancel()
                                    holdJob = null
                                }
                            } else {
                                change.consume()
                                val scRect = scrollerBounds()
                                if (scRect != null) {
                                    val edgeTop = scRect.top + 40f * density.density
                                    val edgeBot = scRect.bottom - 120f * density.density
                                    val stepPx = (12f * density.density).roundToInt()
                                    if (curWin.y < edgeTop && curWin.y > scRect.top) {
                                        scope.launch { scrollState.scrollTo((scrollState.value - stepPx).coerceAtLeast(0)) }
                                    } else if (curWin.y > edgeBot) {
                                        scope.launch { scrollState.scrollTo((scrollState.value + stepPx).coerceAtMost(scrollState.maxValue)) }
                                    }
                                }
                                val nx = ox + (curWin.x - startWin.x) / density.density
                                val ny = oy + (curWin.y - startWin.y + (scrollState.value - startScrollPx)) / density.density
                                x.snap(nx)
                                y.snap(ny)
                                latestApi.moveDrag(tab.id, nx + latestW / 2f, ny + latestH / 2f, curWin)
                            }
                        }
                    } finally {
                        holdJob?.cancel()
                        if (active) {
                            dragActive[0] = false
                            lift.go(1f, Motion.Move, latestQuiet)
                            latestApi.endDrag(tab.id, committed)
                            x.go(latestSlotX, Motion.Move, latestQuiet, threshold = 0.2f)
                            y.go(latestSlotY, Motion.Move, latestQuiet, threshold = 0.2f)
                            scope.launch {
                                delay(120)
                                blockTap[0] = false
                            }
                        }
                    }
                }
            }
    ) {
        if (grid) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) {
                        if (!dragActive[0] && !blockTap[0]) {
                            latestApi.tap(tab.id, thumbCoords?.takeIf { it.isAttached }?.boundsInWindow())
                        }
                    }
            ) {
                val cardShape = RoundedCornerShape(10.dp)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(thumbHeightDp.dp)
                        .onGloballyPositioned { thumbCoords = it }
                        .shadow(
                            elevation = if (dragging) 14.dp else 5.dp,
                            shape = cardShape,
                            ambientColor = Color.Black.copy(alpha = if (dragging) 0.28f else 0.14f),
                            spotColor = Color.Black.copy(alpha = if (dragging) 0.34f else 0.18f),
                        )
                        .clip(cardShape)
                ) {
                    content.Thumbnail(tab, Modifier.fillMaxSize())
                }
                Box(
                    modifier = Modifier
                        .padding(top = 6.dp)
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(7.dp))
                        .background(labelBg)
                        .padding(horizontal = 6.dp, vertical = 3.dp)
                ) {
                    Text(
                        text = badge + (tab.page.label.ifBlank { tab.page.title }),
                        color = labelFg,
                        fontSize = 13.sp,
                        lineHeight = 18.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            if (!picking) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(4.dp)
                        .size(32.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.paper.copy(alpha = 0.94f))
                        .clickable { latestApi.close(tab.id) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(MugiIcons.X, contentDescription = "关闭", tint = palette.ink, modifier = Modifier.size(16.dp))
                }
            } else if (selected) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(4.dp)
                        .size(32.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.ink),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(MugiIcons.Check, contentDescription = null, tint = palette.paper, modifier = Modifier.size(16.dp))
                }
            }
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .height(56.dp)
                        .onGloballyPositioned { thumbCoords = it }
                        .clip(RoundedCornerShape(10.dp))
                        .background(labelBg)
                        .clickable {
                            if (!dragActive[0] && !blockTap[0]) {
                                latestApi.tap(tab.id, thumbCoords?.takeIf { it.isAttached }?.boundsInWindow())
                            }
                        }
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val iconDark = tab.page.dark == true
                    val iconBg = if (iconDark) Color(0xFF141414) else palette.fill
                    val iconFg = if (iconDark) Color(0xFFE6E6E6) else palette.ink
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(iconBg),
                        contentAlignment = Alignment.Center,
                    ) {
                        val initial = tab.page.label.firstOrNull()?.uppercaseChar()?.toString() ?: "M"
                        Text(
                            text = initial,
                            color = iconFg,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = tab.page.title,
                            color = labelFg,
                            fontSize = 16.sp,
                            lineHeight = 20.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = badge + tab.page.label,
                            color = labelFg.copy(alpha = 0.65f),
                            fontSize = 13.sp,
                            lineHeight = 17.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                if (!picking) {
                    Box(
                        modifier = Modifier
                            .size(44.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { latestApi.close(tab.id) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(MugiIcons.X, contentDescription = "关闭", tint = palette.ink, modifier = Modifier.size(18.dp))
                    }
                }
            }
        }
    }
}

/**
 * Full-screen Tab Manager expanding from and collapsing back into the MagicKey jelly.
 * Mirrors Manager.tsx: pull-down dismiss, search across spaces, grid/list view,
 * drag-to-reorder + drop-on-space, multi-select batch move/bookmark/close.
 */
@Composable
fun Manager(
    screenWidthDp: Float,
    screenHeightDp: Float,
    topPadDp: Float,
    bottomDp: Float,
    open: Boolean,
    origin: OffsetDp,
    left: Boolean,
    toneDark: Boolean,
    dark: Boolean,
    state: BrowserState,
    content: BrowserContent,
    rootOffsetInWindow: () -> Offset,
    onDispatch: (Action) -> Unit,
    onActivateWithRect: (tabId: Long, rect: RectDp) -> Unit,
    onClose: () -> Unit,
    onShownChange: (Boolean) -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val palette = paletteOf(dark)

    val p = rememberSpringFloat(0f)
    val co = rememberSpringFloat(0f)

    var shown by remember { mutableStateOf(false) }
    var grid by remember { mutableStateOf(true) }
    var query by remember { mutableStateOf("") }
    var picking by remember { mutableStateOf(false) }
    var selectedIds by remember { mutableStateOf<Set<Long>>(emptySet()) }
    var viewSpaceId by remember { mutableStateOf(state.spaceId) }
    var dragOrder by remember { mutableStateOf<List<Long>?>(null) }
    var dragId by remember { mutableStateOf<Long?>(null) }
    var dropSpaceId by remember { mutableStateOf<Long?>(null) }

    var fromOrigin by remember { mutableStateOf(origin) }
    val scrollState = rememberScrollState()
    var scrollerBounds by remember { mutableStateOf<Rect?>(null) }
    val spaceChipBounds = remember { mutableStateMapOf<Long, Rect>() }

    val latestOpen by rememberUpdatedState(open)
    val latestShown by rememberUpdatedState(shown)
    val latestQuiet by rememberUpdatedState(quiet)
    val latestOnClose by rememberUpdatedState(onClose)
    val latestOnShown by rememberUpdatedState(onShownChange)
    val latestDragId by rememberUpdatedState(dragId)
    val latestDragOrder by rememberUpdatedState(dragOrder)
    val latestDropSpace by rememberUpdatedState(dropSpaceId)
    val latestScreenH by rememberUpdatedState(screenHeightDp)

    fun setShownState(v: Boolean) {
        if (shown != v) {
            shown = v
            latestOnShown(v)
        }
    }

    LaunchedEffect(open) {
        if (open) {
            fromOrigin = origin
            viewSpaceId = state.spaceId
            query = ""
            picking = false
            selectedIds = emptySet()
            dragOrder = null
            dragId = null
            dropSpaceId = null
            scrollState.scrollTo(0)
            setShownState(true)
            p.go(1f, Motion.Open, latestQuiet, threshold = 0.001f)
            co.fade(1f)
        } else if (latestShown) {
            co.fade(0f)
            p.go(0f, Motion.Close, latestQuiet, threshold = 0.001f)
        }
    }

    LaunchedEffect(Unit) {
        snapshotFlow { p.value }.collect { v ->
            if (!latestOpen && latestShown && v < 0.015f) {
                setShownState(false)
            }
        }
    }

    val revealShape = remember(screenWidthDp, screenHeightDp) {
        object : Shape {
            override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
                val v = p.value
                if (v >= 0.999f) return Outline.Rectangle(Rect(0f, 0f, size.width, size.height))
                val o = fromOrigin
                val r = 33f
                val k = 1f - v
                val leftPx = (o.x - r) * k * density.density
                val topPx = (o.y - r) * k * density.density
                val rightPx = size.width - (screenWidthDp - o.x - r) * k * density.density
                val bottomPx = size.height - (screenHeightDp - o.y - r) * k * density.density
                val radiusPx = max(0f, mix(r, 0f, v * 1.4f)) * density.density
                return Outline.Rounded(
                    RoundRect(
                        left = leftPx,
                        top = topPx,
                        right = max(leftPx + 1f, rightPx),
                        bottom = max(topPx + 1f, bottomPx),
                        radiusX = radiusPx,
                        radiusY = radiusPx,
                    )
                )
            }
        }
    }

    if (!shown && !open) return

    val activeSpace = state.spaces.find { it.id == viewSpaceId } ?: state.space
    val currentId = state.current.id
    val needle = query.trim().lowercase()
    val baseTabs = if (needle.isNotEmpty()) {
        state.spaces.flatMap { it.tabs }.filter { t ->
            "${t.page.url} ${t.page.title} ${t.page.label}".lowercase().contains(needle)
        }
    } else {
        activeSpace.tabs
    }
    val tabs = if (dragOrder != null && needle.isEmpty()) {
        dragOrder!!.mapNotNull { id -> baseTabs.find { it.id == id } }
    } else {
        baseTabs
    }

    val contentW = (screenWidthDp - 40f).coerceAtLeast(180f)
    val cellW = (contentW - GRID_GAP * 2f) / 3f
    val kScale = cellW / 140f
    val thumbH = 202f * kScale
    val itemH = thumbH.roundToInt() + 30f
    val pitchY = itemH + 12f
    val totalHeight = if (grid) ceil(tabs.size / 3f) * pitchY else tabs.size * LIST_ROW_H
    val chosenTabs = tabs.filter { it.id in selectedIds }

    fun hideImmediately() {
        p.snap(0f)
        co.snap(0f)
        setShownState(false)
        latestOnClose()
    }

    val api = remember(tabs, grid, cellW, itemH, pitchY, picking, currentId, viewSpaceId) {
        object : ManagerItemApi {
            override fun beginDrag(id: Long) {
                dragId = id
                dragOrder = tabs.map(Tab::id)
            }

            override fun moveDrag(id: Long, centerXDp: Float, centerYDp: Float, windowPos: Offset) {
                val padPx = 8f * density.density
                val hitSpace = spaceChipBounds.entries.firstOrNull { (_, r) ->
                    windowPos.x >= r.left && windowPos.x <= r.right &&
                        windowPos.y >= r.top - padPx && windowPos.y <= r.bottom + padPx
                }?.key
                dropSpaceId = if (hitSpace != null && hitSpace != viewSpaceId) hitSpace else null

                val n = tabs.size
                if (n <= 1) return
                val targetIndex = if (grid) {
                    val row = clamp(((centerYDp - itemH / 2f) / pitchY).roundToInt().toFloat(), 0f, (ceil(n / 3f) - 1f).coerceAtLeast(0f)).toInt()
                    val col = clamp(((centerXDp - cellW / 2f) / (cellW + GRID_GAP)).roundToInt().toFloat(), 0f, 2f).toInt()
                    (row * 3 + col).coerceIn(0, n - 1)
                } else {
                    ((centerYDp - LIST_ROW_H / 2f) / LIST_ROW_H).roundToInt().coerceIn(0, n - 1)
                }

                dragOrder?.let { curList ->
                    val curIdx = curList.indexOf(id)
                    if (curIdx >= 0 && curIdx != targetIndex) {
                        val next = curList.toMutableList()
                        next.removeAt(curIdx)
                        next.add(targetIndex.coerceIn(0, next.size), id)
                        dragOrder = next
                    }
                }
            }

            override fun endDrag(id: Long, commit: Boolean) {
                val targetSpace = latestDropSpace
                val finalOrder = latestDragOrder
                if (commit && targetSpace != null) {
                    onDispatch(Action.MoveTabs(setOf(id), targetSpace))
                } else if (commit && finalOrder != null) {
                    val idx = finalOrder.indexOf(id)
                    if (idx >= 0) onDispatch(Action.MoveTab(id, idx))
                }
                dragId = null
                dropSpaceId = null
                dragOrder = null
            }

            override fun tap(id: Long, boundsInWindow: Rect?) {
                if (picking) {
                    selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                    return
                }
                if (id == currentId) {
                    latestOnClose()
                    return
                }
                if (boundsInWindow != null) {
                    val rootOff = rootOffsetInWindow()
                    val rect = RectDp(
                        x = (boundsInWindow.left - rootOff.x) / density.density,
                        y = (boundsInWindow.top - rootOff.y) / density.density,
                        w = boundsInWindow.width / density.density,
                        h = boundsInWindow.height / density.density,
                    )
                    onActivateWithRect(id, rect)
                } else {
                    onDispatch(Action.Activate(id))
                }
                hideImmediately()
            }

            override fun close(id: Long) {
                onDispatch(Action.Commit(close = setOf(id)))
            }
        }
    }

    fun runBatch(action: Action) {
        onDispatch(action)
        selectedIds = emptySet()
        picking = false
    }

    val otherSpaces = state.spaces.filter { it.id != viewSpaceId }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(35f)
            .graphicsLayer {
                clip = p.value < 0.999f
                shape = revealShape
            }
            .background(palette.paper)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    val pointerId = down.id
                    val startPos = down.position
                    var canPull = scrollState.value <= 0 && latestDragId == null
                    var pulling = false
                    var dyDp = 0f

                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        val change = event.changes.firstOrNull { it.id == pointerId } ?: break
                        if (!change.pressed) {
                            if (pulling) {
                                change.consume()
                                if (dyDp > 90f) {
                                    latestOnClose()
                                } else {
                                    p.go(1f, Motion.Open, latestQuiet, threshold = 0.001f)
                                }
                            }
                            break
                        }
                        if (!canPull || latestDragId != null) continue
                        val dxDp = (change.position.x - startPos.x) / density.density
                        dyDp = (change.position.y - startPos.y) / density.density
                        if (!pulling) {
                            if (dyDp < -6f || scrollState.value > 0) {
                                canPull = false
                                continue
                            }
                            if (dyDp >= 10f && dyDp >= abs(dxDp) * 1.2f) {
                                pulling = true
                            }
                        }
                        if (pulling) {
                            change.consume()
                            val progress = 1f - clamp(dyDp / (latestScreenH * 0.95f), 0f, 0.7f)
                            p.snap(progress)
                        }
                    }
                }
            }
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer { alpha = co.value }
        ) {
            // Top bar: Search input + Grid/List toggle + Multi-select toggle
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 20.dp, end = 20.dp, top = (topPadDp + 10f).dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(palette.fill)
                        .padding(horizontal = 16.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    if (query.isEmpty()) {
                        Text("搜索标签页", color = palette.mute, fontSize = 16.sp)
                    }
                    BasicTextField(
                        value = query,
                        onValueChange = { query = it },
                        singleLine = true,
                        textStyle = TextStyle(color = palette.ink, fontSize = 16.sp),
                        cursorBrush = SolidColor(palette.ink),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .clickable { grid = !grid },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (grid) MugiIcons.Rows3 else MugiIcons.LayoutGrid,
                        contentDescription = if (grid) "切换为紧凑列表" else "切换为网格",
                        tint = palette.ink,
                        modifier = Modifier.size(20.dp),
                    )
                }

                val pickBg by animateColorAsState(if (picking) palette.ink else Color.Transparent, tween(140), label = "pickBg")
                val pickFg by animateColorAsState(if (picking) palette.paper else palette.ink, tween(140), label = "pickFg")
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(pickBg)
                        .clickable {
                            picking = !picking
                            selectedIds = emptySet()
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(MugiIcons.ListChecks, contentDescription = "多选", tint = pickFg, modifier = Modifier.size(20.dp))
                }
            }

            // Space strip (also serves as drag-drop target to move tabs across spaces)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 20.dp, end = 20.dp, top = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                state.spaces.forEach { sp ->
                    val isDrop = dropSpaceId == sp.id
                    val isActive = sp.id == viewSpaceId && needle.isEmpty()
                    val chipBg by animateColorAsState(
                        targetValue = when {
                            isDrop -> palette.mute
                            isActive -> palette.ink
                            else -> palette.fill
                        },
                        animationSpec = tween(140),
                        label = "spChipBg",
                    )
                    val chipFg by animateColorAsState(
                        targetValue = if (isDrop || isActive) palette.paper else palette.ink,
                        animationSpec = tween(140),
                        label = "spChipFg",
                    )
                    DisposableEffect(sp.id) {
                        onDispose { spaceChipBounds.remove(sp.id) }
                    }
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .height(44.dp)
                            .onGloballyPositioned { coords ->
                                if (coords.isAttached) spaceChipBounds[sp.id] = coords.boundsInWindow()
                            }
                            .clip(RoundedCornerShape(10.dp))
                            .background(chipBg)
                            .clickable {
                                viewSpaceId = sp.id
                                query = ""
                                selectedIds = emptySet()
                            },
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(sp.emoji, fontSize = 18.sp)
                        Text(
                            text = sp.tabs.size.toString(),
                            color = chipFg,
                            fontSize = 15.sp,
                            style = TextStyle(fontFeatureSettings = "tnum"),
                        )
                    }
                }
            }

            // Scrollable Tabs Canvas
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .onGloballyPositioned { coords ->
                        if (coords.isAttached) scrollerBounds = coords.boundsInWindow()
                    }
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(scrollState)
                        .padding(start = 20.dp, end = 20.dp, top = 16.dp)
                ) {
                    if (tabs.isEmpty()) {
                        Text(
                            text = "没有匹配的标签页",
                            color = palette.mute,
                            fontSize = 17.sp,
                            modifier = Modifier.padding(top = 24.dp),
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height((totalHeight + if (picking) 190f else 130f).dp)
                        ) {
                            tabs.forEachIndexed { i, tab ->
                                val sx = if (grid) (i % 3) * (cellW + GRID_GAP) else 0f
                                val sy = if (grid) (i / 3) * pitchY else i * LIST_ROW_H
                                val badge = if (needle.isNotEmpty()) {
                                    val ownerEmoji = state.spaces.find { sp -> sp.tabs.any { it.id == tab.id } }?.emoji
                                    if (ownerEmoji != null) "$ownerEmoji " else ""
                                } else ""

                                key(grid, tab.id) {
                                    ManagerItem(
                                        tab = tab,
                                        slotX = sx,
                                        slotY = sy,
                                        grid = grid,
                                        widthDp = if (grid) cellW else contentW,
                                        heightDp = if (grid) itemH else LIST_ROW_H,
                                        thumbHeightDp = thumbH,
                                        sortable = needle.isEmpty() && !picking,
                                        picking = picking,
                                        selected = tab.id in selectedIds,
                                        isCurrent = tab.id == currentId,
                                        badge = badge,
                                        dragging = tab.id == dragId,
                                        palette = palette,
                                        scrollState = scrollState,
                                        scrollerBounds = { scrollerBounds },
                                        content = content,
                                        api = api,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bottom Action Bar
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .graphicsLayer { alpha = co.value }
                .background(palette.paper)
                .padding(start = 20.dp, end = 20.dp, top = 12.dp, bottom = bottomDp.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (picking && otherSpaces.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("移到", color = palette.mute, fontSize = 15.sp, modifier = Modifier.padding(end = 4.dp))
                    otherSpaces.forEach { sp ->
                        val enabled = chosenTabs.isNotEmpty()
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .height(44.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(palette.fill)
                                .graphicsLayer { alpha = if (enabled) 1f else 0.35f }
                                .clickable(enabled = enabled) {
                                    runBatch(Action.MoveTabs(chosenTabs.map(Tab::id).toSet(), sp.id))
                                }
                                .padding(horizontal = 8.dp),
                            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(sp.emoji, fontSize = 18.sp)
                            Text(sp.name, color = palette.ink, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                @Composable
                fun CollapseButton() {
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.ink)
                            .clickable { latestOnClose() },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(MugiIcons.ChevronDown, contentDescription = "收起", tint = palette.paper, modifier = Modifier.size(22.dp))
                    }
                }

                if (left) CollapseButton()

                if (picking) {
                    val allSelected = chosenTabs.size == tabs.size && tabs.isNotEmpty()
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.fill)
                            .clickable {
                                selectedIds = if (allSelected) emptySet() else tabs.map(Tab::id).toSet()
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(if (allSelected) "取消全选" else "全选", color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                    }

                    val hasChosen = chosenTabs.isNotEmpty()
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.fill)
                            .graphicsLayer { alpha = if (hasChosen) 1f else 0.35f }
                            .clickable(enabled = hasChosen) {
                                runBatch(Action.BookmarkAdd(chosenTabs.map { it.page.url }))
                            },
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(MugiIcons.Bookmark, contentDescription = null, tint = palette.ink, modifier = Modifier.size(18.dp))
                        Text("收藏", color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                    }

                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.fill)
                            .graphicsLayer { alpha = if (hasChosen) 1f else 0.35f }
                            .clickable(enabled = hasChosen) {
                                runBatch(Action.Commit(close = chosenTabs.map(Tab::id).toSet()))
                            },
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(MugiIcons.X, contentDescription = null, tint = palette.ink, modifier = Modifier.size(18.dp))
                        Text(
                            text = if (hasChosen) "关闭 ${chosenTabs.size}" else "关闭",
                            color = palette.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                } else {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.fill)
                            .clickable {
                                onDispatch(Action.SwitchSpace(activeSpace.id))
                                onDispatch(Action.NewTab())
                                hideImmediately()
                            },
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(MugiIcons.Plus, contentDescription = null, tint = palette.ink, modifier = Modifier.size(19.dp))
                        Text("新建标签页", color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                    }
                }

                if (!left) CollapseButton()
            }
        }

        // Solid jelly-color cover that fades out as the circular jelly morphs into the Manager sheet
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer { alpha = clamp((0.4f - p.value) / 0.28f, 0f, 1f) }
                .background(if (toneDark) Color.White else Color(0xFF0B0B0B))
        )
    }
}
