package dev.mugi.browser.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import androidx.core.view.WindowCompat
import dev.mugi.browser.contract.Action
import dev.mugi.browser.contract.Browser
import dev.mugi.browser.contract.BrowserContent
import dev.mugi.browser.contract.BrowserState
import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.START
import dev.mugi.browser.contract.Theme
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt

private enum class Panel { SPACE, ADDRESS, MORE }

private data class LinkMenuState(val url: String?, val xDp: Float, val yDp: Float,
    val image: dev.mugi.browser.contract.HeldImage? = null)

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

@Composable
private fun MenuRowItem(
    key: Any,
    icon: ImageVector,
    label: String,
    surface: SurfacePalette,
    onClick: () -> Unit,
) {
    val controller = LocalSlidePick.current
    val hot = controller?.hotKey == key
    val bg by animateColorAsState(if (hot) surface.fill else Color.Transparent, tween(140), label = "rowBg")

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(ROW_DP.dp)
            .slidePickItem(key = key, onClick = onClick)
            .clip(RoundedCornerShape(8.dp))
            .background(bg)
            .clickable { onClick() }
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Icon(icon, contentDescription = null, tint = surface.ink, modifier = Modifier.size(19.dp))
        Text(
            text = label,
            color = surface.ink,
            fontSize = 16.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun LinkMenuOverlay(
    page: androidx.compose.ui.graphics.layer.GraphicsLayer,
    screenHeightDp: Float,
    menu: LinkMenuState,
    screenWidthDp: Float,
    topPadDp: Float,
    toneDark: Boolean,
    saved: Boolean,
    otherSpaces: List<dev.mugi.browser.contract.Space>,
    onPick: (String) -> Unit,
    onSpace: (Long) -> Unit,
    onClose: () -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val density = LocalDensity.current
    val surface = surfacePaletteOf(toneDark)

    val w = 208f
    var choosingSpace by remember(menu) { mutableStateOf(false) }
    BackHandler(choosingSpace) { choosingSpace = false }
    val rows = if (choosingSpace) otherSpaces.size else {
        val links = if (menu.url == null) 0 else if (otherSpaces.isEmpty()) 5 else 6
        val images = if (menu.image == null) 0 else if (menu.image.url == null) 4 else 5
        links + images
    }
    val h = minOf(ROW_DP * rows + 12f, (screenHeightDp - topPadDp - 52f).coerceAtLeast(1f))
    val x = clamp(menu.xDp - w / 2f, 12f, max(12f, screenWidthDp - w - 12f))
    val above = menu.yDp - h - 18f > topPadDp + 12f
    val top = (if (above) menu.yDp - h - 18f else menu.yDp + 22f)
        .coerceIn(topPadDp + 8f, max(topPadDp + 8f, screenHeightDp - h - 38f))
    val pivotX = clamp((menu.xDp - x) / w, 0.1f, 0.9f)
    val pivotY = if (above) 1f else 0f

    val sc = rememberSpringFloat(0.86f)
    val al = rememberSpringFloat(0f)
    LaunchedEffect(menu) {
        sc.snap(0.86f)
        al.snap(0f)
        sc.go(1f, Motion.Open, quiet)
        al.fade(1f, ms = 140)
    }

    // Dismiss backdrop
    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(36f)
            .pointerInput(menu) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    down.consume()
                    onClose()
                }
            }
    )

    val shape = RoundedCornerShape(18.dp)
    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(37f)
    ) {
        Box(
            modifier = Modifier
                .width(w.dp).height(h.dp)
                .graphicsLayer {
                    translationX = x * density.density
                    translationY = top * density.density
                    transformOrigin = TransformOrigin(pivotX, pivotY)
                    scaleX = sc.value
                    scaleY = sc.value
                    alpha = al.value
                }
                .shadow(
                    elevation = if (toneDark) 8.dp else 12.dp,
                    shape = shape,
                    ambientColor = Color.Black.copy(alpha = 0.22f),
                    spotColor = Color.Black.copy(alpha = 0.28f),
                )
                .clip(shape)
        ) {
            KeyGlass(page, toneDark, 18f, 1f, { x }, { screenHeightDp - top - h })
            Box(Modifier.matchParentSize().background(surface.paper.copy(.84f)))
            Column(Modifier.fillMaxSize().padding(6.dp).verticalScroll(rememberScrollState())) {
                @Composable
                fun LinkActionRow(icon: ImageVector, label: String, what: String) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(ROW_DP.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .clickable {
                                when {
                                    choosingSpace -> onSpace(what.toLong())
                                    what == "spaces" -> choosingSpace = true
                                    else -> onPick(what)
                                }
                            }
                            .padding(horizontal = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Icon(icon, contentDescription = null, tint = surface.ink, modifier = Modifier.size(19.dp))
                        Text(label, color = surface.ink, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                if (choosingSpace) {
                    for (space in otherSpaces) {
                        LinkActionRow(MugiIcons.Layers, space.emoji + " " + space.name, space.id.toString())
                    }
                } else if (menu.image != null) {
                    LinkActionRow(MugiIcons.Scan, "识别二维码", "scan")
                    LinkActionRow(MugiIcons.Download, "保存图片", "saveImage")
                    LinkActionRow(MugiIcons.Copy, "复制图片", "copyImage")
                    LinkActionRow(MugiIcons.Share, "分享图片", "shareImage")
                    if (menu.image.url != null) LinkActionRow(MugiIcons.Plus, "新标签页打开图片", "openImage")
                }
                if (!choosingSpace && menu.url != null) {
                    LinkActionRow(MugiIcons.Layers, "在后台打开", "behind")
                    LinkActionRow(MugiIcons.Plus, "在新标签页打开", "front")
                    if (otherSpaces.isNotEmpty()) LinkActionRow(MugiIcons.Layers, "在其他空间打开", "spaces")
                    LinkActionRow(MugiIcons.Copy, "复制链接", "copyLink")
                    LinkActionRow(MugiIcons.Share, "分享链接", "shareLink")
                    LinkActionRow(
                        if (saved) MugiIcons.BookmarkFilled else MugiIcons.Bookmark,
                        if (saved) "取消收藏" else "收藏",
                        "save",
                    )
                }
            }
        }
    }
}

/**
 * Full Mugi Android browser screen replicating the minimalist-android-browser-preview prototype
 * with native Compose spring physics, continuous MagicKey jelly gestures, Morph panels,
 * AddressKey swipe navigation, Tab Manager, Sheets, and interactive Gesture Guide.
 */
@Composable
internal fun BrowserScreen(
    state: BrowserState,
    browser: Browser,
    content: BrowserContent,
    replay: () -> Unit,
    externalEvent: dev.mugi.browser.ExternalEvent? = null,
    onConsumeExternal: () -> Unit = {},
    sharedImportText: String? = null,
    onConsumeSharedImportText: () -> Unit = {},
    onOpenExternalUrl: (String) -> Unit = { url -> browser.dispatch(Action.Go(url)) },
) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val updater = remember { dev.mugi.browser.update.UpdateManager(context.applicationContext) }
    val send = browser::dispatch
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val focusManager = LocalFocusManager.current
    val view = LocalView.current
    val textMeasurer = rememberTextMeasurer()

    val sysDark = isSystemInDarkTheme()
    val settings = state.settings
    val dark = settings.theme == Theme.DARK || (settings.theme == Theme.SYSTEM && sysDark)
    val space = state.space
    val current = state.current
    val url = current.page.url
    val home = url == START
    val homeScroll = remember(current.id, home) { mutableFloatStateOf(0f) }
    val atHeader by remember(homeScroll) { derivedStateOf { home && homeScroll.floatValue < HOME_ADDRESS_TOP } }
    val mru = remember(space) { space.recent }
    val toneDark = current.page.dark ?: dark
    val dir = if (settings.left) 1 else -1

    // UI-only transient state
    var keysLeft by remember { mutableStateOf(settings.left) }
    var dodge by remember { mutableStateOf<Float?>(null) }
    var handJob by remember { mutableStateOf<Job?>(null) }
    var panel by remember { mutableStateOf<Panel?>(null) }
    var tool by remember { mutableStateOf<Tool?>(null) }
    var scanImage by remember { mutableStateOf<ScanSource?>(null) }
    fun showTool(next: Tool?) {
        scanImage = null
        tool = next
    }
    var sheet by remember { mutableStateOf<SheetName?>(null) }
    var sharedFile by remember { mutableStateOf<android.net.Uri?>(null) }
    var sharedTextState by remember { mutableStateOf<String?>(null) }


    var linkMenu by remember { mutableStateOf<LinkMenuState?>(null) }
    var managerOpen by remember { mutableStateOf(false) }
    var managerShown by remember { mutableStateOf(false) }
    var switching by remember { mutableStateOf(false) }
    val web = content.usesWebView(current)
    val autoHide = web && settings.immersive
    // Keep the address visible briefly when the same tab leaves its start page.
    val dock = remember(current.id, settings.immersive) {
        SpringFloat(if (autoHide) 0f else DOCK_OPEN, scope)
    }
    LaunchedEffect(home) {
        if (home) dock.snap(DOCK_OPEN)
        else if (panel == Panel.SPACE) panel = null
    }
    var query by remember { mutableStateOf(TextFieldValue("")) }
    var peek by remember { mutableStateOf<String?>(null) }
    var pendingTransition by remember { mutableStateOf<TransitionFrom?>(null) }
    var rootOffsetInWindow by remember { mutableStateOf(Offset.Zero) }
    var screenTouched by remember { mutableStateOf(false) }

    // Guide state
    val steps = remember(settings.cruise, settings.pullNew) {
        ALL_GUIDE_STEPS.filter {
            (it.id != GuideStepId.CRUISE || settings.cruise) &&
                (it.id != GuideStepId.PULL || settings.pullNew)
        }
    }
    var guideIndex by remember { mutableStateOf<Int?>(if (state.guideSeen) null else 0) }
    val currentGuideStep = guideIndex?.let { steps[it.coerceIn(0, steps.lastIndex)] }
    val guideHides = currentGuideStep != null &&
        currentGuideStep.id != GuideStepId.SWIPE &&
        currentGuideStep.id != GuideStepId.DONE

    val latestSteps by rememberUpdatedState(steps)
    val latestState by rememberUpdatedState(state)

    fun endGuide() {
        guideIndex = null
        send(Action.FinishGuide)
    }

    val onGesture: (Gesture) -> Unit = { g ->
        val cur = guideIndex
        if (cur != null && latestSteps.getOrNull(cur)?.id?.gesture == g) {
            guideIndex = (cur + 1).coerceAtMost(latestSteps.lastIndex)
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        }
    }

    // Prepare enough tabs & navigation history for interactive Guide drills
    LaunchedEffect(currentGuideStep?.id, current.id) {
        val stepId = currentGuideStep?.id ?: return@LaunchedEffect
        val sp = latestState.space
        val need = when (stepId) {
            GuideStepId.CRUISE -> 9
            GuideStepId.TAP, GuideStepId.SWITCH, GuideStepId.TOSS -> 3
            else -> 0
        }
        if (sp.tabs.size < need) {
            val pool = browser.suggestions("").map(Page::url)
            if (pool.isNotEmpty()) {
                for (i in sp.tabs.size until need) {
                    send(Action.NewTab(pool[i % pool.size], background = true))
                }
            }
        }
        val curTab = latestState.current
        if (stepId == GuideStepId.SWIPE && !curTab.canGoBack) {
            val nextUrl = if (curTab.page.url == "forma.site") "arkmag.jp" else "forma.site"
            send(Action.Go(nextUrl))
        }
    }

    // Keep system status/nav bar icons legible against active surface
    val effectiveBarDark = when {
        sheet != null || managerOpen -> dark
        switching -> true
        else -> toneDark
    }
    SideEffect {
        val window = view.context.findActivity()?.window ?: return@SideEffect
        val controller = WindowCompat.getInsetsController(window, view)
        controller.isAppearanceLightStatusBars = !effectiveBarDark
        controller.isAppearanceLightNavigationBars = !effectiveBarDark
    }

    LaunchedEffect(settings.left) {
        if (dodge == null) keysLeft = settings.left
    }

    val magicHandle = remember { MagicKeyHandle() }
    val swipe = rememberSpringFloat(0f)
    val dimSwitch = rememberSpringFloat(0f)
    val dimPanel = rememberSpringFloat(0f)
    val addressFocus = remember { FocusRequester() }
    val spaceSlidePick = remember { SlidePickController() }
    val moreSlidePick = remember { SlidePickController() }

    LaunchedEffect(switching) {
        dimSwitch.fade(if (switching) 0.68f else 0f, ms = 140)
    }
    LaunchedEffect(panel) {
        dimPanel.fade(if (panel != null) 0.32f else 0f, ms = 140)
        if (panel == Panel.ADDRESS) {
            delay(40)
            runCatching { addressFocus.requestFocus() }
        } else {
            focusManager.clearFocus()
        }
    }

    var showMenu by remember { mutableStateOf(false) }
    fun openPanel(p: Panel) {
        if (p != Panel.SPACE) showMenu = p == Panel.MORE
        dock.snap(DOCK_OPEN)
        if (p == Panel.ADDRESS) {
            val initText = if (url == START) "" else url
            query = TextFieldValue(initText, TextRange(0, initText.length))
        }
        panel = p
    }

    fun closePanel() {
        focusManager.clearFocus()
        panel = null
    }

    fun act(block: () -> Unit) {
        closePanel()
        block()
    }

    // Handle external links and shared import payloads arriving while the browser screen is active.
    LaunchedEffect(externalEvent) {
        val event = externalEvent ?: return@LaunchedEffect
        showTool(null)
        linkMenu = null
        when (event) {
            is dev.mugi.browser.ExternalEvent.ScanImage -> {
                closePanel()
                sheet = null
                managerOpen = false
                scanImage = ScanSource.Photo(event.uri)
                tool = Tool.SCAN
            }
            is dev.mugi.browser.ExternalEvent.OpenUrl -> {
                closePanel()
                sheet = null
                managerOpen = false
                onOpenExternalUrl(event.url)
            }
            is dev.mugi.browser.ExternalEvent.ImportFile -> {
                closePanel()
                panel = null
                managerOpen = false
                sharedFile = event.uri
                sheet = SheetName.MIGRATION
            }
        }
        onConsumeExternal()
    }
    LaunchedEffect(sharedImportText) {
        if (!sharedImportText.isNullOrBlank()) {
            closePanel()
            panel = null
            managerOpen = false
            showTool(null)
            sharedTextState = sharedImportText
            onConsumeSharedImportText()
            sheet = SheetName.MIGRATION
        }
    }

    // System Back gesture / button hierarchy
    BackHandler(
        enabled = tool != null || linkMenu != null || sheet != null || managerOpen || panel != null || guideIndex != null || current.canGoBack
    ) {
        when {
            tool != null -> showTool(null)
            linkMenu != null -> linkMenu = null
            sheet != null -> sheet = null
            managerOpen -> managerOpen = false
            panel != null -> closePanel()
            guideIndex != null -> endGuide()
            current.canGoBack -> send(Action.Back)
        }
    }

    val topPadDp = WindowInsets.statusBars.asPaddingValues().calculateTopPadding().value
    val navBottomDp = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding().value
    val imeBottomDp = WindowInsets.ime.asPaddingValues().calculateBottomPadding().value
    val restBottomDp = max(navBottomDp + 18f, 34f)
    val obscured = tool != null || switching || managerOpen || managerShown || panel != null || sheet != null ||
        linkMenu != null || guideIndex != null || imeBottomDp > navBottomDp || peek != null
    SideEffect {
        // Keep the raised ball out of the WebView thumbnail and glass sample.
        val clearance = if (autoHide) KEY_DP / 2 + BALL_LIFT_DP + 14f else KEY_DP + 14f
        content.setPreviewBottomInset(if (obscured) null else ((restBottomDp + clearance) * density.density).toInt())
    }
    val editing = panel == Panel.ADDRESS
    var keyboardShown by remember(editing) { mutableStateOf(false) }
    val imeVisible = imeBottomDp > navBottomDp
    LaunchedEffect(editing, imeVisible) {
        if (editing && imeVisible) keyboardShown = true
        else if (editing && keyboardShown) closePanel()
    }
    val addressBottomDp = if (editing || (home && panel == null)) max(restBottomDp, imeBottomDp + 12f) else restBottomDp
    val startActions = remember(browser, space.id, home) {
        StartActions(
            settings = { sheet = SheetName.SETTINGS },
            bookmarks = { sheet = SheetName.BOOKMARKS },
            history = { sheet = SheetName.HISTORY },
            scan = { showTool(Tool.SCAN) },
            downloads = { sheet = SheetName.DOWNLOADS },
            address = { openPanel(Panel.ADDRESS) },
            select = { send(Action.ShowBookmark(space.id, it)) },
        )
    }

    CompositionLocalProvider(
        LocalQuietMotion provides settings.quiet,
        LocalMugiPalette provides paletteOf(dark),
        LocalStartActions provides startActions,
    ) {
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxSize()
                .background(paletteOf(dark).paper)
                .onGloballyPositioned { coords ->
                    if (coords.isAttached) rootOffsetInWindow = coords.positionInWindow()
                }
        ) {
            val viewportHeight = maxHeight.value
            val screenWidthDp = maxWidth.value.coerceAtLeast(320f)
            val screenHeightDp = maxHeight.value.coerceAtLeast(480f)
            val pointerXRef = remember { mutableFloatStateOf(screenWidthDp / 2f) }

            val jellyX = if (settings.left) EDGE_DP + KEY_DP / 2f else screenWidthDp - EDGE_DP - KEY_DP / 2f
            val jellyY = screenHeightDp - restBottomDp - KEY_DP / 2f

            fun setHand(left: Boolean) {
                if (left == settings.left) return
                send(Action.UpdateSettings(settings.copy(left = left)))
                handJob?.cancel()
                if (sheet != null) {
                    dodge = null
                    keysLeft = left
                    return
                }
                dodge = jellyX
                handJob = scope.launch {
                    delay(250)
                    keysLeft = left
                    delay(80)
                    pointerXRef.floatValue = if (left) EDGE_DP + KEY_DP / 2f else screenWidthDp - EDGE_DP - KEY_DP / 2f
                    dodge = null
                }
            }

            fun hideDelayMs(centerDp: Float): Long {
                val d = dodge ?: return 0L
                return max(0f, (abs(centerDp - d) / 330f) * 200f - 40f).toLong()
            }

            // Address bar dynamic width measurement
            val label = current.page.label
            val shownLabel = peek ?: label
            val labelWidthDp = remember(shownLabel, density) {
                val measured = textMeasurer.measure(
                    text = shownLabel,
                    style = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.Medium),
                    maxLines = 1,
                )
                measured.size.width / density.density
            }
            val spaceWidth = if (home) KEY_DP + GAP_DP else 0f
            val addrMax = (screenWidthDp - EDGE_DP * 2f - KEY_DP * 2f - GAP_DP - spaceWidth - 6f)
                .coerceAtLeast(48f)
            val extra = if (home) 0f else 32f
            val addrW = clamp(labelWidthDp + 38f + extra, minOf(80f + extra, addrMax), addrMax)
            val startLeft = when {
                !keysLeft -> EDGE_DP
                atHeader -> screenWidthDp - EDGE_DP - KEY_DP
                else -> screenWidthDp - EDGE_DP - spaceWidth - KEY_DP - addrW
            }
            val addressLeft = startLeft + spaceWidth
            val moreLeft = addressLeft + addrW
            val moreW = 232f

            // Address suggestions
            val initialAddressText = if (url == START) "" else url
            val untouched = query.text == initialAddressText
            val availableRows = ((viewportHeight - topPadDp - addressBottomDp - 70f) / 56f)
                .toInt().coerceIn(0, 4)
            val hints = remember(untouched, query.text, state.history, state.bookmarks, url, availableRows) {
                val list = if (untouched || query.text.isBlank()) {
                    (state.history.map { it.page } + state.bookmarks)
                        .distinctBy { it.url }
                        .filter { it.url != url }
                } else {
                    browser.suggestions(query.text)
                }
                list.take(availableRows)
            }

            fun submitAddress(raw: String) {
                val resolved = browser.resolve(raw) ?: return
                closePanel()
                send(Action.Go(resolved))
            }

            // Panel geometry
            val canAddSpace = state.spaces.size < state.spaceLimit
            val spaceRows = state.spaces.size + if (canAddSpace) 2 else 1
            val spaceAt = state.spaces.indexOfFirst { it.id == state.spaceId }.coerceAtLeast(0)
            val spaceIndicatorY = rememberSpringTo(spaceAt * ROW_DP, Motion.Move, threshold = 0.1f)
            val moreRows = 9 + if (state.closed.isNotEmpty()) 1 else 0
            val saved = state.bookmarks.any { it.url == url }
            val webTyping = web && imeVisible && panel == null
            val dockInset = when {
                !web -> 0f
                webTyping -> imeBottomDp - navBottomDp
                autoHide -> 0f
                else -> restBottomDp - navBottomDp + KEY_DP + 8f
            }
            LaunchedEffect(dock, autoHide, screenTouched, obscured, webTyping, url) {
                if (autoHide && webTyping) dock.snap(0f)
                if (autoHide && !screenTouched && !obscured) {
                    delay(3000)
                    if (dock.value > 0f) dock.tween(0f, 450, Motion.EaseInOut)
                }
            }
            val canSwipeDock by rememberUpdatedState(autoHide && !obscured)
            val chromeHidden = tool != null || webTyping || switching || dodge != null || guideHides
            val surface = surfacePaletteOf(toneDark)

            val pageLayer = androidx.compose.ui.graphics.rememberGraphicsLayer()

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(Unit) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                            val xDp = down.position.x / density.density
                            pointerXRef.floatValue = xDp
                            screenTouched = true
                            while (true) {
                                val ev = awaitPointerEvent(PointerEventPass.Initial)
                                if (ev.changes.none { it.pressed }) {
                                    screenTouched = false
                                    break
                                }
                            }
                        }
                    }
            ) {
                // 1. Live Web Content Stage (z = 1)
                PageStage(
                    current = current,
                    screenWidthDp = screenWidthDp,
                    screenHeightDp = screenHeightDp,
                    dir = dir,
                    dark = dark,
                    pendingFrom = pendingTransition,
                    onConsumeTransition = { pendingTransition = null },
                    swipe = swipe,
                    content = content,
                    onScroll = { yPx, _, _ ->
                        if (home) homeScroll.floatValue = (yPx / density.density).coerceAtMost(HOME_ADDRESS_TOP)
                    },
                    onImageHold = { pos, link, image ->
                        val point = (pos - rootOffsetInWindow) / density.density
                        linkMenu = LinkMenuState(link, point.x, point.y, image)
                    },
                    onLinkHold = { heldUrl, posInWin ->
                        val localX = (posInWin.x - rootOffsetInWindow.x) / density.density
                        val localY = (posInWin.y - rootOffsetInWindow.y) / density.density
                        linkMenu = LinkMenuState(heldUrl, localX, localY)
                    },
                    modifier = Modifier.fillMaxSize().zIndex(1f).padding(bottom = dockInset.dp)
                        .pointerInput(dock, url, autoHide, settings.quiet) {
                            if (!autoHide) return@pointerInput
                            trackDock(dock, settings.quiet) { canSwipeDock }
                        }.then(
                            if (web) Modifier.previewGlass(pageLayer) { content.preview(current) }
                            else Modifier.glassSource(pageLayer)
                        ),
                )

                // 2. Switcher Dim Backdrop (z = 15)
                val switchDimVisible by remember { derivedStateOf { dimSwitch.value > 0.005f } }
                if (switchDimVisible) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .zIndex(15f)
                            .graphicsLayer { alpha = dimSwitch.value }
                            .background(Color.Black)
                    )
                }

                // 3. Address Bar Edge Swipe Hint Chips (z = 19)
                SwipeHint(
                    swipe = swipe,
                    screenWidthDp = screenWidthDp,
                    screenHeightDp = screenHeightDp,
                    canBack = current.canGoBack,
                    canFwd = current.canGoForward,
                    dark = dark,
                )

                // 4. Panel Dim Backdrop (z = 25)
                val panelDimVisible by remember { derivedStateOf { dimPanel.value > 0.005f } }
                if (panel != null || panelDimVisible) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .zIndex(25f)
                            .graphicsLayer { alpha = dimPanel.value }
                            .background(Color.Black)
                            .then(
                                if (panel != null) Modifier.pointerInput(panel) {
                                    awaitEachGesture {
                                        val down = awaitFirstDown(requireUnconsumed = false)
                                        down.consume()
                                        closePanel()
                                    }
                                } else Modifier
                            )
                    )
                }

                // 5. Space Key + Morph Panel (z = 20 resting, 30 open)
                if (home) CompositionLocalProvider(LocalSlidePick provides spaceSlidePick) {
                    Morph(
                        page = pageLayer,
                        screenWidthDp = screenWidthDp,
                        bottomDp = restBottomDp,
                        restLeftDp = startLeft,
                        restWidthDp = KEY_DP,
                        openLeftDp = clamp(startLeft, EDGE_DP, max(EDGE_DP, screenWidthDp - EDGE_DP - 196f)),
                        openWidthDp = 196f,
                        openHeightDp = spaceRows * ROW_DP + 12f,
                        isOpen = panel == Panel.SPACE,
                        hidden = chromeHidden || editing,
                        toneDark = toneDark,
                        hideDelayMs = hideDelayMs(startLeft + KEY_DP / 2f),
                        pointerX = { pointerXRef.floatValue },
                        trigger = { onPressDown, onPressUp ->
                            Box(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .slidePickTrigger(
                                        controller = spaceSlidePick,
                                        isOpen = panel == Panel.SPACE,
                                        onPressDown = onPressDown,
                                        onPressUp = onPressUp,
                                        onOpen = { openPanel(Panel.SPACE) },
                                    ),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(space.emoji, fontSize = 23.sp)
                            }
                        },
                    ) {
                        Box(modifier = Modifier.fillMaxSize().padding(6.dp)) {
                            // Animated active space indicator pill
                            Box(
                                modifier = Modifier
                                    .offset { IntOffset(0, (spaceIndicatorY.value * density.density).roundToInt()) }
                                    .fillMaxWidth()
                                    .height(ROW_DP.dp)
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(surface.ink)
                            )
                            Column(modifier = Modifier.fillMaxWidth()) {
                                state.spaces.forEachIndexed { idx, sp ->
                                    val isActive = idx == spaceAt
                                    val rowKey = "space_${sp.id}"
                                    val hot = spaceSlidePick.hotKey == rowKey
                                    val rowBg by animateColorAsState(
                                        targetValue = if (!isActive && hot) surface.fill else Color.Transparent,
                                        animationSpec = tween(140),
                                        label = "spRowBg",
                                    )
                                    val rowFg by animateColorAsState(
                                        targetValue = if (isActive) surface.paper else surface.ink,
                                        animationSpec = tween(140),
                                        label = "spRowFg",
                                    )
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .height(ROW_DP.dp)
                                            .slidePickItem(key = rowKey) {
                                                act { send(Action.SwitchSpace(sp.id)) }
                                            }
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(rowBg)
                                            .clickable { act { send(Action.SwitchSpace(sp.id)) } }
                                            .padding(horizontal = 12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    ) {
                                        Box(modifier = Modifier.width(28.dp), contentAlignment = Alignment.CenterStart) {
                                            Text(sp.emoji, fontSize = 21.sp)
                                        }
                                        Text(
                                            text = sp.name,
                                            color = rowFg,
                                            fontSize = 16.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f),
                                        )
                                        Text(
                                            text = sp.tabs.size.toString(),
                                            color = rowFg.copy(alpha = 0.65f),
                                            fontSize = 16.sp,
                                            style = TextStyle(fontFeatureSettings = "tnum"),
                                        )
                                    }
                                }

                                if (canAddSpace) {
                                    val addKey = "space_new"
                                    val hot = spaceSlidePick.hotKey == addKey
                                    val bg by animateColorAsState(if (hot) surface.fill else Color.Transparent, tween(140), label = "addBg")
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .height(ROW_DP.dp)
                                            .slidePickItem(key = addKey) { act { send(Action.NewSpace) } }
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(bg)
                                            .clickable { act { send(Action.NewSpace) } }
                                            .padding(horizontal = 12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    ) {
                                        Box(modifier = Modifier.width(28.dp), contentAlignment = Alignment.Center) {
                                            Icon(MugiIcons.Plus, contentDescription = null, tint = surface.ink, modifier = Modifier.size(19.dp))
                                        }
                                        Text("新空间", color = surface.ink, fontSize = 16.sp)
                                    }
                                }

                                val manageKey = "space_manage"
                                val hot = spaceSlidePick.hotKey == manageKey
                                val bg by animateColorAsState(if (hot) surface.fill else Color.Transparent, tween(140), label = "mngBg")
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(ROW_DP.dp)
                                        .slidePickItem(key = manageKey) { act { sheet = SheetName.SPACES } }
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(bg)
                                        .clickable { act { sheet = SheetName.SPACES } }
                                        .padding(horizontal = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Box(modifier = Modifier.width(28.dp), contentAlignment = Alignment.Center) {
                                        Icon(MugiIcons.Settings2, contentDescription = null, tint = surface.ink, modifier = Modifier.size(19.dp))
                                    }
                                    Text("管理空间", color = surface.ink, fontSize = 16.sp)
                                }
                            }
                        }
                    }
                }

                // Keep both hit regions mounted while the shared capsule grows into either panel.
                Morph(
                    page = pageLayer,
                    screenWidthDp = screenWidthDp,
                    bottomDp = addressBottomDp,
                    reveal = { if (autoHide && panel == null) dockStage(dock.value, 2) else 1f },
                    homeBottom = if (atHeader) remember(homeScroll, viewportHeight, topPadDp) {
                        val base = viewportHeight - topPadDp - HOME_ADDRESS_TOP - KEY_DP
                        { base + homeScroll.floatValue }
                    } else null,
                    restLeftDp = if (atHeader) EDGE_DP else addressLeft,
                    restWidthDp = if (atHeader) screenWidthDp - 2f * EDGE_DP else addrW + KEY_DP,
                    openLeftDp = if (showMenu) clamp(moreLeft, EDGE_DP, max(EDGE_DP, screenWidthDp - EDGE_DP - moreW)) else EDGE_DP,
                    openWidthDp = if (showMenu) moreW else (screenWidthDp - EDGE_DP * 2f).coerceAtLeast(220f),
                    openHeightDp = if (showMenu) minOf(moreRows * ROW_DP + 66f,
                        (viewportHeight - restBottomDp - topPadDp - 8f).coerceAtLeast(120f))
                        else 52f + if (hints.isNotEmpty()) hints.size * 56f + 6f else 0f,
                    isOpen = panel == Panel.ADDRESS || panel == Panel.MORE,
                    hidden = chromeHidden,
                    toneDark = toneDark,
                    hideDelayMs = hideDelayMs(addressLeft + (addrW + KEY_DP) / 2f),
                    pointerX = { pointerXRef.floatValue },
                    trigger = { onPressDown, onPressUp ->
                        if (atHeader) {
                            HomeSearch(surface.mute) { openPanel(Panel.ADDRESS) }
                        } else Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.weight(1f).fillMaxHeight().clip(RoundedCornerShape(24.dp))) {
                                AddressKey(
                                    tabId = current.id,
                                    onReload = if (url == START) null else ({ send(Action.Reload) }),
                                    label = label,
                                    prev = current.previous?.label,
                                    next = current.next?.label,
                                    widthDp = addrW,
                                    toneDark = toneDark,
                                    swipe = swipe,
                                    onPressDown = onPressDown,
                                    onPressUp = onPressUp,
                                    onOpen = { openPanel(Panel.ADDRESS) },
                                    onStep = { by ->
                                        send(if (by < 0) Action.Back else Action.Forward)
                                        onGesture(Gesture.SWIPE)
                                    },
                                    onArm = { peek = it },
                                )
                            }
                            Spacer(Modifier.width(1.dp).height(18.dp).background(surface.ink.copy(alpha = .14f)))
                            Box(
                                modifier = Modifier
                                    .width(KEY_DP.dp).fillMaxHeight()
                                    .slidePickTrigger(
                                        controller = moreSlidePick,
                                        isOpen = panel == Panel.MORE,
                                        onPressDown = onPressDown,
                                        onPressUp = onPressUp,
                                        onOpen = { openPanel(Panel.MORE) },
                                    ),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(MugiIcons.Ellipsis, contentDescription = "更多", tint = surface.ink, modifier = Modifier.size(24.dp))
                            }
                        }
                        if (web && !chromeHidden && panel == null) AddressProgress(content, current)
                    },
                ) {
                    if (showMenu) {
                        CompositionLocalProvider(LocalSlidePick provides moreSlidePick) {
                            Column(modifier = Modifier.fillMaxSize().padding(6.dp)) {
                                Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                                    MenuRowItem("more_settings", MugiIcons.Settings2, "设置", surface) {
                                        act { sheet = SheetName.SETTINGS }
                                    }
                                    MenuRowItem("more_history", MugiIcons.Clock, "历史", surface) {
                                        act { sheet = SheetName.HISTORY }
                                    }
                                    MenuRowItem("more_bookmarks", MugiIcons.Bookmark, "书签", surface) {
                                        act { sheet = SheetName.BOOKMARKS }
                                    }
                                    MenuRowItem("more_downloads", MugiIcons.Download, "下载", surface) {
                                        act { sheet = SheetName.DOWNLOADS }
                                    }
                                    MenuRowItem("more_tools", MugiIcons.LayoutGrid, "工具箱", surface) {
                                        act { showTool(Tool.DRAWER) }
                                    }
                                    MenuRowItem("more_import", MugiIcons.Undo2, "从浏览器迁移", surface) {
                                        act { sheet = SheetName.MIGRATION }
                                    }
                                    MenuRowItem(
                                        "more_hand",
                                        MugiIcons.ArrowLeftRight,
                                        if (settings.left) "换到右手" else "换到左手",
                                        surface,
                                    ) {
                                        act { setHand(!settings.left) }
                                    }
                                    if (state.closed.isNotEmpty()) {
                                        MenuRowItem("more_restore", MugiIcons.Undo2, "恢复关闭的标签页", surface) {
                                            act { send(Action.Restore()) }
                                        }
                                    }
                                    MenuRowItem("more_close", MugiIcons.X, "关闭标签页", surface) {
                                        act { send(Action.Commit(close = setOf(current.id))) }
                                    }
                                    MenuRowItem("more_new", MugiIcons.Plus, "新标签页", surface) {
                                        act { send(Action.NewTab()) }
                                    }
                                }
                                Spacer(Modifier.height(6.dp))
                                Row(modifier = Modifier.fillMaxWidth().height(48.dp)) {
                                    @Composable
                                    fun ActionIconBtn(
                                        key: String,
                                        icon: ImageVector,
                                        enabled: Boolean,
                                        onClick: () -> Unit,
                                    ) {
                                        val hot = moreSlidePick.hotKey == key
                                        val bg by animateColorAsState(if (hot && enabled) surface.fill else Color.Transparent, tween(140), label = "icBg")
                                        Box(
                                            modifier = Modifier
                                                .weight(1f)
                                                .fillMaxHeight()
                                                .slidePickItem(key = key, enabled = enabled, onClick = onClick)
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(bg)
                                                .graphicsLayer { alpha = if (enabled) 1f else 0.3f }
                                                .clickable(enabled = enabled) { onClick() },
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Icon(icon, contentDescription = null, tint = surface.ink, modifier = Modifier.size(20.dp))
                                        }
                                    }

                                    ActionIconBtn("more_back", MugiIcons.ArrowLeft, current.canGoBack) {
                                        act { send(Action.Back) }
                                    }
                                    ActionIconBtn("more_fwd", MugiIcons.ArrowRight, current.canGoForward) {
                                        act { send(Action.Forward) }
                                    }
                                    ActionIconBtn("more_reload", MugiIcons.RotateCw, true) {
                                        act { send(Action.Reload) }
                                    }
                                    ActionIconBtn(
                                        "more_save",
                                        if (saved) MugiIcons.BookmarkFilled else MugiIcons.Bookmark,
                                        current.page.canBookmark,
                                    ) {
                                        send(Action.Bookmark(url))
                                    }
                                }
                            }
                        }
                    } else {
                        Column(
                            modifier = Modifier.fillMaxSize(),
                            verticalArrangement = Arrangement.Bottom,
                        ) {
                            if (hints.isNotEmpty()) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(start = 6.dp, end = 6.dp, top = 6.dp)
                                ) {
                                    hints.forEach { hint ->
                                        Column(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .height(56.dp)
                                                .clip(RoundedCornerShape(8.dp))
                                                .clickable { submitAddress(hint.url) }
                                                .padding(horizontal = 12.dp),
                                            verticalArrangement = Arrangement.Center,
                                        ) {
                                            Text(
                                                text = hint.title,
                                                color = surface.ink,
                                                fontSize = 16.sp,
                                                lineHeight = 20.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                text = hint.url,
                                                color = surface.ink.copy(alpha = 0.65f),
                                                fontSize = 13.sp,
                                                lineHeight = 16.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                                modifier = Modifier.padding(top = 2.dp),
                                            )
                                        }
                                    }
                                }
                            }

                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(52.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxHeight()
                                        .padding(start = 18.dp, end = 4.dp),
                                    contentAlignment = Alignment.CenterStart,
                                ) {
                                    if (query.text.isEmpty()) {
                                        Text("搜索或输入网址", color = surface.mute, fontSize = 17.sp)
                                    }
                                    BasicTextField(
                                        value = query,
                                        onValueChange = { query = it },
                                        singleLine = true,
                                        textStyle = TextStyle(color = surface.ink, fontSize = 17.sp),
                                        cursorBrush = SolidColor(surface.ink),
                                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                                        keyboardActions = KeyboardActions(onGo = { submitAddress(query.text) }),
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .focusRequester(addressFocus),
                                    )
                                }
                                if (query.text.isNotEmpty()) {
                                    Box(
                                        modifier = Modifier
                                            .padding(end = 2.dp)
                                            .size(48.dp)
                                            .clip(RoundedCornerShape(10.dp))
                                            .clickable {
                                                query = TextFieldValue("")
                                                runCatching { addressFocus.requestFocus() }
                                            },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(MugiIcons.X, contentDescription = "清空", tint = surface.ink, modifier = Modifier.size(18.dp))
                                    }
                                } else {
                                    Text("取消", color = surface.ink, fontSize = 15.sp,
                                        modifier = Modifier.clickable { closePanel() }.padding(14.dp))
                                }
                            }
                        }
                    }
                }

                // 8. Liquid Jelly MagicKey + Card Switcher (z = 22)
                MagicKey(
                    handle = magicHandle,
                    screenWidthDp = screenWidthDp,
                    screenHeightDp = viewportHeight,
                    bottomDp = restBottomDp,
                    tabs = mru,
                    spaceId = space.id,
                    toneDark = toneDark,
                    dock = dock,
                    dir = dir,
                    disabled = tool != null || panel != null || managerOpen || sheet != null || linkMenu != null,
                    hidden = tool != null || managerShown || editing || webTyping,
                    canRestore = state.closed.isNotEmpty(),
                    doubleTap = settings.doubleTap,
                    pullNew = settings.pullNew,
                    cruise = settings.cruise,
                    content = content,
                    onOpenChange = { switching = it },
                    onCommit = { closeIds, pickId, transFrom ->
                        pendingTransition = transFrom
                        send(Action.Commit(close = closeIds, pick = pickId))
                    },
                    onNew = { send(Action.NewTab()) },
                    onRestore = { send(Action.Restore()) },
                    onManager = {
                        dock.snap(DOCK_OPEN)
                        managerOpen = true
                    },
                    onGesture = onGesture,
                )

                // 9. Full-Screen Tab Manager (z = 35)
                Manager(
                    screenWidthDp = screenWidthDp,
                    screenHeightDp = screenHeightDp,
                    topPadDp = topPadDp,
                    bottomDp = restBottomDp,
                    open = managerOpen,
                    origin = OffsetDp(jellyX, jellyY),
                    left = settings.left,
                    toneDark = toneDark,
                    dark = dark,
                    state = state,
                    content = content,
                    rootOffsetInWindow = { rootOffsetInWindow },
                    onDispatch = send,
                    onActivateWithRect = { tabId, rect ->
                        pendingTransition = TransitionFrom.Card(rect)
                        send(Action.Activate(tabId))
                    },
                    onClose = { managerOpen = false },
                    onShownChange = { shown ->
                        managerShown = shown
                        if (!shown) magicHandle.pop()
                    },
                )

                // 10. Interactive Gesture Guide (z = 16 backdrop, z = 17 card, z = 21 halo, z = 23 ghost finger)
                if (guideIndex != null && currentGuideStep != null) {
                    GuideOverlay(
                        screenWidthDp = screenWidthDp,
                        topPadDp = topPadDp,
                        steps = steps,
                        stepIndex = guideIndex!!,
                        jelly = OffsetDp(jellyX, jellyY),
                        addr = OffsetDp(addressLeft + addrW / 2f, jellyY),
                        left = settings.left,
                        toneDark = toneDark,
                        dark = dark,
                        screenTouched = screenTouched,
                        onNext = {
                            guideIndex = guideIndex?.let { (it + 1).coerceAtMost(steps.lastIndex) }
                        },
                        onExit = { endGuide() },
                    )
                }

                // 11. Long-press Link Context Menu (z = 36 backdrop, z = 37 menu)
                linkMenu?.let { menu ->
                    LinkMenuOverlay(
                        page = pageLayer,
                        screenHeightDp = viewportHeight,
                        menu = menu,
                        otherSpaces = state.spaces.filter { state.spaceLimit > 1 && it.id != space.id },
                        onSpace = { id ->
                            linkMenu = null
                            menu.url?.let { browser.openInSpace(id, it) }
                        },
                        screenWidthDp = screenWidthDp,
                        topPadDp = topPadDp,
                        toneDark = toneDark,
                        saved = state.bookmarks.any { it.url == menu.url },
                        onPick = pick@{ what ->
                            linkMenu = null
                            val image = menu.image
                            if (image != null) when (what) {
                                "scan" -> {
                                    scanImage = ScanSource.PageImage(image.capture)
                                    tool = Tool.SCAN
                                }
                                "openImage" -> image.url?.let { send(Action.NewTab(it)) }
                                "saveImage" -> if (image.url != null) content.saveImage(current, image.url)
                                    else scope.launch { context.exportPicture(image, PictureAction.SAVE) }
                                "copyImage" -> scope.launch { context.exportPicture(image, PictureAction.COPY) }
                                "shareImage" -> scope.launch { context.exportPicture(image, PictureAction.SHARE) }
                            }
                            val targetUrl = menu.url ?: return@pick
                            val origin = OffsetDp(menu.xDp, menu.yDp)
                            when (what) {
                                "copyLink" -> context.copyText(targetUrl)
                                "shareLink" -> context.shareLink(targetUrl)
                                "save" -> send(Action.Bookmark(targetUrl))
                                "front" -> send(Action.NewTab(targetUrl))
                                "behind" -> {
                                    dock.snap(DOCK_OPEN)
                                    magicHandle.swallow(origin) {
                                        send(Action.NewTab(targetUrl, background = true))
                                    }
                                }
                            }
                        },
                        onClose = { linkMenu = null },
                    )
                }

                BrowserTools(
                    tool, current, content, pageLayer, toneDark, settings, scanImage,
                    onTool = ::showTool,
                    onSettings = { send(Action.UpdateSettings(it)) },
                    onHand = { setHand(!settings.left) },
                    onOpen = { target ->
                        showTool(null)
                        send(if (home) Action.Go(target) else Action.NewTab(target))
                    },
                )

                // 12. Full-Screen Slide-Up Sheets (History / Bookmarks / Settings / Spaces, z = 40)
                SheetOverlay(
                    sheet = sheet,
                    screenWidthDp = screenWidthDp,
                    screenHeightDp = screenHeightDp,
                    topPadDp = topPadDp,
                    bottomDp = restBottomDp,
                    dark = dark,
                    state = state,
                    onSettings = { updated ->
                        if (updated.left != settings.left) {
                            setHand(updated.left)
                        }
                        send(Action.UpdateSettings(updated))
                    },
                    onDispatch = send,
                    onGo = { targetUrl ->
                        sheet = null
                        send(Action.Go(targetUrl))
                    },
                    onGuide = {
                        sheet = null
                        dock.snap(DOCK_OPEN)
                        replay()
                    },
                    onClose = { sheet = null },
                    updater = updater,
                    isLiveSession = browser is dev.mugi.browser.live.LiveBrowser,
                    getLibrary = { id ->
                        (browser as? dev.mugi.browser.live.LiveBrowser)?.libraryFor(id) ?: (state.bookmarks to state.history)
                    },
                    onImport = { id, b, h ->
                        (browser as? dev.mugi.browser.live.LiveBrowser)?.importInto(id, b, h) ?: (0 to 0)
                    },
                    sharedImportFile = sharedFile,
                    sharedImportText = sharedTextState,
                    onConsumeSharedImport = {
                        sharedFile = null
                        sharedTextState = null
                    },
                    onSwitchSheet = { target -> sheet = target },
                )
            }
        }
    }
}
