package dev.mugi.browser.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import dev.mugi.browser.R
import kotlinx.coroutines.delay

enum class GuideStepId(val gesture: Gesture?) {
    INTRO(null),
    TAP(Gesture.TAP),
    SWITCH(Gesture.SWITCH),
    CRUISE(Gesture.CRUISE),
    TOSS(Gesture.TOSS),
    PULL(Gesture.PULL),
    HOLD(Gesture.HOLD),
    SWIPE(Gesture.SWIPE),
    DONE(null);

    val isInteractive: Boolean get() = this != INTRO && this != DONE
}

data class GuideStep(
    val id: GuideStepId,
    val title: String,
    val body: String,
)

val ALL_GUIDE_STEPS: List<GuideStep> = listOf(
    GuideStep(GuideStepId.INTRO, "认识魔法键", "右下角这颗按键管理所有标签页。跟着做一遍，大约一分钟。"),
    GuideStep(GuideStepId.TAP, "点一下", "回到上一个标签页。再点一下，又回来。"),
    GuideStep(GuideStepId.SWITCH, "按住，横向拖动", "卡片跟着手指切换，松手打开选中的那张。"),
    GuideStep(GuideStepId.CRUISE, "一直拖到另一侧", "卡片自动滚动，越靠边越快，往回收就停下。"),
    GuideStep(GuideStepId.TOSS, "向上滑，松手关闭", "直接上滑关闭当前页，也可以横拖选中后上滑。松手前滑回来可取消。"),
    GuideStep(GuideStepId.PULL, "向下拉", "拉到变成 ＋ 再松手，新建一个标签页。"),
    GuideStep(GuideStepId.HOLD, "长按", "展开全部标签页：排序、移到其他空间、批量关闭。下拉收起。"),
    GuideStep(GuideStepId.SWIPE, "左右滑动地址栏", "向右滑后退，向左滑前进。"),
    GuideStep(GuideStepId.DONE, "就这些", "双击恢复关闭的标签页，可以在设置里开启。"),
)

private data class RecapItem(val id: GuideStepId, val gestureLabel: String, val effectLabel: String)

private val RECAP_ITEMS = listOf(
    RecapItem(GuideStepId.TAP, "点一下", "上一个标签页"),
    RecapItem(GuideStepId.SWITCH, "横向拖动", "选择标签页"),
    RecapItem(GuideStepId.CRUISE, "拖到另一侧", "自动巡航"),
    RecapItem(GuideStepId.TOSS, "上滑后松手", "关闭标签页"),
    RecapItem(GuideStepId.PULL, "下拉", "新建标签页"),
    RecapItem(GuideStepId.HOLD, "长按", "管理全部标签页"),
    RecapItem(GuideStepId.SWIPE, "滑动地址栏", "左右切换历史，上拉刷新"),
)

@Composable
private fun GestureIcon(id: GuideStepId, left: Boolean, tint: Color, sizeDp: Int = 20) {
    val vector = when (id) {
        GuideStepId.TAP -> MugiIcons.Pointer
        GuideStepId.SWITCH -> if (left) MugiIcons.MoveRight else MugiIcons.MoveLeft
        GuideStepId.CRUISE -> if (left) MugiIcons.ChevronsRight else MugiIcons.ChevronsLeft
        GuideStepId.TOSS -> MugiIcons.MoveUp
        GuideStepId.PULL -> MugiIcons.MoveDown
        GuideStepId.HOLD -> MugiIcons.Hand
        GuideStepId.SWIPE -> MugiIcons.ArrowLeftRight
        else -> null
    } ?: return
    Icon(
        imageVector = vector,
        contentDescription = null,
        tint = tint,
        modifier = Modifier.size(sizeDp.dp),
    )
}

/* ---------- Fingertip demonstration ---------- */

private data class KeyFrame(val t: Float, val x: Float, val y: Float, val scale: Float, val alpha: Float)
private data class GhostPath(val durSec: Float, val frames: List<KeyFrame>)

private const val FINGER_UP = 1.3f
private const val FINGER_DN = 0.84f

private fun buildGhostPath(id: GuideStepId, k: OffsetDp, a: OffsetDp, dir: Int, screenW: Float): GhostPath? {
    fun press(x: Float, y: Float, t0: Float, t1: Float) = listOf(
        KeyFrame(0f, x, y, FINGER_UP, 0f),
        KeyFrame(t0, x, y, 1f, 0.95f),
        KeyFrame(t1, x, y, FINGER_DN, 0.95f),
    )

    fun lift(x: Float, y: Float, t0: Float, t1: Float) = listOf(
        KeyFrame(t0, x, y, 1f, 0.95f),
        KeyFrame(t1, x, y, 1.15f, 0f),
        KeyFrame(1f, x, y, 1.15f, 0f),
    )

    return when (id) {
        GuideStepId.TAP -> GhostPath(
            1.5f,
            press(k.x, k.y, 0.2f, 0.34f) + lift(k.x, k.y, 0.48f, 0.7f),
        )
        GuideStepId.SWITCH -> {
            val e = k.x + dir * 150f
            GhostPath(
                2.3f,
                press(k.x, k.y, 0.14f, 0.24f) +
                    KeyFrame(0.62f, e, k.y, FINGER_DN, 0.95f) +
                    lift(e, k.y, 0.72f, 0.86f),
            )
        }
        GuideStepId.CRUISE -> {
            val e = k.x + dir * (screenW - 82f)
            GhostPath(
                3.2f,
                press(k.x, k.y, 0.1f, 0.18f) +
                    KeyFrame(0.5f, e, k.y, FINGER_DN, 0.95f) +
                    KeyFrame(0.8f, e, k.y, FINGER_DN, 0.95f) +
                    lift(e, k.y, 0.84f, 0.92f),
            )
        }
        GuideStepId.TOSS -> {
            val e = k.x + dir * 140f
            GhostPath(
                2.6f,
                press(k.x, k.y, 0.12f, 0.2f) +
                    KeyFrame(0.46f, e, k.y, FINGER_DN, 0.95f) +
                    KeyFrame(0.52f, e, k.y, FINGER_DN, 0.95f) +
                    KeyFrame(0.7f, e, k.y - 150f, FINGER_DN, 0.95f) +
                    lift(e, k.y - 160f, 0.74f, 0.84f),
            )
        }
        GuideStepId.PULL -> GhostPath(
            1.9f,
            press(k.x, k.y, 0.16f, 0.26f) +
                KeyFrame(0.52f, k.x, k.y + 46f, FINGER_DN, 0.95f) +
                lift(k.x, k.y + 46f, 0.64f, 0.8f),
        )
        GuideStepId.HOLD -> GhostPath(
            2.2f,
            press(k.x, k.y, 0.12f, 0.2f) +
                KeyFrame(0.66f, k.x, k.y, 1.02f, 0.95f) +
                lift(k.x, k.y, 0.74f, 0.86f),
        )
        GuideStepId.SWIPE -> {
            val e = a.x + 76f
            GhostPath(
                2.0f,
                press(a.x, a.y, 0.14f, 0.24f) +
                    KeyFrame(0.56f, e, a.y, FINGER_DN, 0.95f) +
                    lift(e, a.y, 0.66f, 0.8f),
            )
        }
        else -> null
    }
}

@Composable
private fun GhostFinger(
    id: GuideStepId,
    jelly: OffsetDp,
    addr: OffsetDp,
    dir: Int,
    screenW: Float,
    screenTouched: Boolean,
) {
    val density = LocalDensity.current
    val path = remember(id, jelly, addr, dir, screenW) { buildGhostPath(id, jelly, addr, dir, screenW) } ?: return

    var hideForTouch by remember { mutableStateOf(false) }
    LaunchedEffect(screenTouched) {
        if (screenTouched) {
            hideForTouch = true
        } else {
            delay(900)
            hideForTouch = false
        }
    }

    val containerAlpha = rememberSpringFloat(if (hideForTouch) 0f else 1f)
    LaunchedEffect(hideForTouch) {
        containerAlpha.fade(if (hideForTouch) 0f else 1f, ms = if (hideForTouch) 80 else 150)
    }

    var gx by remember { mutableFloatStateOf(jelly.x) }
    var gy by remember { mutableFloatStateOf(jelly.y) }
    var gs by remember { mutableFloatStateOf(1f) }
    var go by remember { mutableFloatStateOf(0f) }

    LaunchedEffect(path) {
        val totalMs = path.durSec * 1000f
        val cycleMs = totalMs + 500f
        var startNs = 0L
        while (true) {
            withFrameNanos { nowNs ->
                if (startNs == 0L) startNs = nowNs
                val elapsedMs = ((nowNs - startNs) / 1_000_000f) % cycleMs
                if (elapsedMs >= totalMs) {
                    val last = path.frames.last()
                    gx = last.x
                    gy = last.y
                    gs = last.scale
                    go = last.alpha
                } else {
                    val norm = elapsedMs / totalMs
                    val frames = path.frames
                    var seg = 0
                    for (i in 0 until frames.lastIndex) {
                        if (norm >= frames[i].t && norm <= frames[i + 1].t) {
                            seg = i
                            break
                        }
                    }
                    val f0 = frames[seg]
                    val f1 = frames[(seg + 1).coerceAtMost(frames.lastIndex)]
                    val span = (f1.t - f0.t).coerceAtLeast(0.0001f)
                    val localT = Motion.EaseInOut.transform(clamp((norm - f0.t) / span, 0f, 1f))
                    gx = mix(f0.x, f1.x, localT)
                    gy = mix(f0.y, f1.y, localT)
                    gs = mix(f0.scale, f1.scale, localT)
                    go = mix(f0.alpha, f1.alpha, localT)
                }
            }
        }
    }

    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(23f)
            .graphicsLayer { alpha = containerAlpha.value }
    ) {
        Box(
            modifier = Modifier
                .graphicsLayer {
                    val d = density.density
                    translationX = (gx - 20f) * d
                    translationY = (gy - 20f) * d
                    scaleX = gs
                    scaleY = gs
                    alpha = go
                }
                .size(40.dp)
                .shadow(
                    elevation = 10.dp,
                    shape = shape,
                    ambientColor = Color.Black.copy(alpha = 0.35f),
                    spotColor = Color.Black.copy(alpha = 0.45f),
                )
                .clip(shape)
                .background(Color.White.copy(alpha = 0.78f))
        )
    }
}

@Composable
private fun IntroHalo(at: OffsetDp, toneDark: Boolean) {
    val density = LocalDensity.current
    val transition = rememberInfiniteTransition(label = "halo")
    val progress by transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1700, easing = Motion.EaseOut),
            repeatMode = RepeatMode.Restart,
        ),
        label = "haloProg",
    )
    val scale = mix(1f, 2.3f, progress)
    val alpha = mix(0.5f, 0f, progress)

    Box(modifier = Modifier.fillMaxSize().zIndex(21f)) {
        Box(
            modifier = Modifier
                .graphicsLayer {
                    val d = density.density
                    translationX = (at.x - 24f) * d
                    translationY = (at.y - 24f) * d
                    scaleX = scale
                    scaleY = scale
                    this.alpha = alpha
                }
                .size(48.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(if (toneDark) Color.White else Color(0xFF0B0B0B))
        )
    }
}

@Composable
private fun ProgressDots(count: Int, active: Int, surface: SurfacePalette) {
    val quiet = LocalQuietMotion.current
    Row(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        repeat(count) { i ->
            val w by animateDpAsState(
                targetValue = if (i == active) 20.dp else 6.dp,
                animationSpec = spring(
                    dampingRatio = if (quiet) 1f else Motion.Move.z,
                    stiffness = Motion.Move.w * Motion.Move.w,
                ),
                label = "dotW",
            )
            Box(
                modifier = Modifier
                    .height(6.dp)
                    .width(w)
                    .clip(RoundedCornerShape(3.dp))
                    .background(if (i <= active) surface.ink else surface.mute.copy(alpha = 0.35f))
            )
        }
    }
}

/**
 * Interactive onboarding Guide matching Guide.tsx:
 * Intro -> live gesture drills on real MagicKey & AddressKey -> Done recap.
 */
@Composable
fun GuideOverlay(
    screenWidthDp: Float,
    topPadDp: Float,
    steps: List<GuideStep>,
    stepIndex: Int,
    jelly: OffsetDp,
    addr: OffsetDp,
    left: Boolean,
    toneDark: Boolean,
    dark: Boolean,
    screenTouched: Boolean,
    onNext: () -> Unit,
    onExit: () -> Unit,
) {
    val quiet = LocalQuietMotion.current
    val surface = surfacePaletteOf(dark)
    val s = steps[stepIndex.coerceIn(0, steps.lastIndex)]
    val liveSteps = remember(steps) { steps.filter { it.id.isInteractive } }
    val liveIdx = liveSteps.indexOfFirst { it.id == s.id }
    val recap = remember(steps) {
        val ids = steps.map { it.id }.toSet()
        RECAP_ITEMS.filter { it.id in ids }
    }

    val scrimAlpha = rememberSpringFloat(0f)
    LaunchedEffect(s.id) {
        scrimAlpha.fade(if (s.id.isInteractive) 0.34f else 0.50f, ms = 150)
    }

    val cardY = rememberSpringFloat(-14f)
    val cardAlpha = rememberSpringFloat(0f)
    LaunchedEffect(Unit) {
        cardY.go(0f, Motion.Open, quiet, threshold = 0.1f)
        cardAlpha.fade(1f, ms = 150)
    }

    val density = LocalDensity.current

    // Backdrop at z=16 blocks webpage clicks while keeping MagicKey (z=22) and AddressKey (z=20) interactive
    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(16f)
            .graphicsLayer { alpha = scrimAlpha.value }
            .background(Color.Black)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
    )

    // Floating Guide Card at z=17
    val cardShape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .fillMaxSize()
            .zIndex(17f)
            .padding(start = 16.dp, end = 16.dp, top = (topPadDp + 12f).dp),
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .graphicsLayer {
                    translationY = cardY.value * density.density
                    alpha = cardAlpha.value
                }
                .shadow(
                    elevation = if (dark) 8.dp else 12.dp,
                    shape = cardShape,
                    ambientColor = Color.Black.copy(alpha = 0.24f),
                    spotColor = Color.Black.copy(alpha = 0.30f),
                )
                .clip(cardShape)
                .background(surface.paper)
                .then(
                    if (dark) Modifier.border(0.5.dp, Color.White.copy(alpha = 0.08f), cardShape)
                    else Modifier
                )
                .animateContentSize(
                    animationSpec = spring(
                        dampingRatio = if (quiet) 1f else Motion.Open.z,
                        stiffness = Motion.Open.w * Motion.Open.w,
                    )
                )
        ) {
            AnimatedContent(
                targetState = s,
                transitionSpec = {
                    fadeIn(tween(150)) togetherWith fadeOut(tween(80))
                },
                label = "guideStep",
            ) { step ->
                Column(modifier = Modifier.fillMaxWidth().padding(20.dp)) {
                    when (step.id) {
                        GuideStepId.INTRO -> {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                modifier = Modifier.padding(bottom = 12.dp),
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_mugi_cat),
                                    contentDescription = "Mugi",
                                    tint = surface.ink,
                                    modifier = Modifier.size(22.dp),
                                )
                                Icon(
                                    painter = painterResource(R.drawable.ic_mugi_wordmark),
                                    contentDescription = null,
                                    tint = surface.ink,
                                    modifier = Modifier.width(50.dp).height(19.dp),
                                )
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .background(Color(0xFFFF693B))
                                )
                            }
                            Text(
                                text = step.title,
                                color = surface.ink,
                                fontSize = 34.sp,
                                fontWeight = FontWeight.SemiBold,
                                lineHeight = 40.sp,
                                letterSpacing = (-0.6).sp,
                            )
                            Text(
                                text = if (left) step.body.replace("右下角", "左下角") else step.body,
                                color = surface.mute,
                                fontSize = 17.sp,
                                lineHeight = 26.sp,
                                modifier = Modifier.padding(top = 8.dp),
                            )
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(top = 24.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(48.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(surface.ink)
                                        .clickable { onNext() },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text("开始", color = surface.paper, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                                }
                                Box(
                                    modifier = Modifier
                                        .height(48.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .clickable { onExit() }
                                        .padding(horizontal = 20.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text("跳过", color = surface.ink, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                                }
                            }
                        }

                        GuideStepId.DONE -> {
                            Text(
                                text = step.title,
                                color = surface.ink,
                                fontSize = 34.sp,
                                fontWeight = FontWeight.SemiBold,
                                lineHeight = 40.sp,
                                letterSpacing = (-0.6).sp,
                            )
                            Spacer(Modifier.height(12.dp))
                            recap.forEach { item ->
                                Row(
                                    modifier = Modifier.fillMaxWidth().height(44.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(32.dp)
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(surface.fill),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        GestureIcon(item.id, left, surface.ink, sizeDp = 17)
                                    }
                                    Text(
                                        text = item.gestureLabel,
                                        color = surface.ink,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    Spacer(Modifier.weight(1f))
                                    Text(
                                        text = item.effectLabel,
                                        color = surface.mute,
                                        fontSize = 16.sp,
                                    )
                                }
                            }
                            Text(
                                text = step.body,
                                color = surface.mute,
                                fontSize = 15.sp,
                                lineHeight = 22.sp,
                                modifier = Modifier.padding(top = 12.dp),
                            )
                            Box(
                                modifier = Modifier
                                    .padding(top = 20.dp)
                                    .fillMaxWidth()
                                    .height(48.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(surface.ink)
                                    .clickable { onExit() },
                                contentAlignment = Alignment.Center,
                            ) {
                                Text("开始浏览", color = surface.paper, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                            }
                        }

                        else -> {
                            val iconPop = remember(step.id) { Animatable(0.6f) }
                            LaunchedEffect(step.id) {
                                iconPop.animateTo(1f, Motion.Pop.spec(quiet))
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.Top,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .graphicsLayer {
                                            scaleX = iconPop.value
                                            scaleY = iconPop.value
                                        }
                                        .size(44.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(surface.fill),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    GestureIcon(step.id, left, surface.ink, sizeDp = 20)
                                }
                                Box(
                                    modifier = Modifier
                                        .size(40.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { onExit() },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(MugiIcons.X, contentDescription = "退出引导", tint = surface.ink, modifier = Modifier.size(18.dp))
                                }
                            }
                            Text(
                                text = step.title,
                                color = surface.ink,
                                fontSize = 30.sp,
                                fontWeight = FontWeight.SemiBold,
                                lineHeight = 36.sp,
                                letterSpacing = (-0.5).sp,
                                modifier = Modifier.padding(top = 16.dp),
                            )
                            Text(
                                text = step.body,
                                color = surface.mute,
                                fontSize = 17.sp,
                                lineHeight = 26.sp,
                                modifier = Modifier.padding(top = 6.dp),
                            )
                        }
                    }
                }
            }

            if (liveIdx >= 0) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 20.dp, end = 12.dp, bottom = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    ProgressDots(count = liveSteps.size, active = liveIdx, surface = surface)
                    Box(
                        modifier = Modifier
                            .height(40.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { onNext() }
                            .padding(horizontal = 12.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("跳过这步", color = surface.mute, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }
        }
    }

    if (s.id == GuideStepId.INTRO) {
        IntroHalo(at = jelly, toneDark = toneDark)
    } else if (s.id.isInteractive) {
        GhostFinger(
            id = s.id,
            jelly = jelly,
            addr = addr,
            dir = if (left) 1 else -1,
            screenW = screenWidthDp,
            screenTouched = screenTouched,
        )
    }
}
