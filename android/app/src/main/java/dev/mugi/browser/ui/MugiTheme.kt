package dev.mugi.browser.ui

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathBuilder
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

@Immutable
data class MugiPalette(
    val ink: Color,
    val paper: Color,
    val fill: Color,
    val mute: Color,
    val dark: Boolean,
)

@Immutable
data class SurfacePalette(
    val ink: Color,
    val paper: Color,
    val fill: Color,
    val mute: Color,
    val dark: Boolean,
)

val LightPalette = MugiPalette(
    ink = Color(0xFF0B0B0B),
    paper = Color(0xFFFFFFFF),
    fill = Color(0xFFECECEC),
    mute = Color(0xFF666666),
    dark = false,
)

val DarkPalette = MugiPalette(
    ink = Color(0xFFF4F4F4),
    paper = Color(0xFF161616),
    fill = Color(0xFF2B2B2B),
    mute = Color(0xFFA3A3A3),
    dark = true,
)

fun paletteOf(dark: Boolean): MugiPalette = if (dark) DarkPalette else LightPalette

fun surfacePaletteOf(dark: Boolean): SurfacePalette = if (dark) {
    SurfacePalette(
        ink = Color(0xFFF4F4F4),
        paper = Color(0xFF2B2B2B),
        fill = Color(0xFF161616),
        mute = Color(0xFFA3A3A3),
        dark = true,
    )
} else {
    SurfacePalette(
        ink = Color(0xFF0B0B0B),
        paper = Color(0xFFFFFFFF),
        fill = Color(0xFFECECEC),
        mute = Color(0xFF666666),
        dark = false,
    )
}

val LocalMugiPalette = compositionLocalOf { LightPalette }

val EMOJI_LIST = listOf(
    "😋", "🧑‍💻", "🌙", "🌿", "🎧", "✈️", "🍳", "📷",
    "🎮", "📚", "🛒", "🏠", "💡", "🎬", "⚽", "🧪",
    "🎨", "💰", "🐈", "☕", "🧳", "🔧", "🎓", "❤️",
)

/** Lightweight Lucide-matching vector icons (24x24 viewport, clean geometric strokes). */
object MugiIcons {
    private fun icon(
        name: String,
        strokeWidth: Float = 2f,
        block: ImageVector.Builder.(Float) -> Unit,
    ): ImageVector = ImageVector.Builder(
        name = name,
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
    ).apply { block(strokeWidth) }.build()

    private fun ImageVector.Builder.stroke(
        w: Float = 2f,
        fill: Boolean = false,
        builder: PathBuilder.() -> Unit,
    ) {
        path(
            fill = if (fill) SolidColor(Color.Black) else null,
            stroke = SolidColor(Color.Black),
            strokeLineWidth = w,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
            pathBuilder = builder,
        )
    }

    private fun lineIcon(name: String, data: String) = icon(name) {
        addPath(
            pathData = androidx.compose.ui.graphics.vector.PathParser().parsePathString(data).toNodes(),
            stroke = SolidColor(Color.Black), strokeLineWidth = 1.85f,
            strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
        )
    }

    val Scan by lazy { lineIcon("Scan", "M3 8V5Q3 3 5 3H8 M16 3H19Q21 3 21 5V8 M21 16V19Q21 21 19 21H16 M8 21H5Q3 21 3 19V16 M4 12H20") }
    val Find by lazy { lineIcon("Find", "M18 10.5A7.5 7.5 0 1 1 3 10.5A7.5 7.5 0 1 1 18 10.5 M16 16L21 21") }
    val Share by lazy { lineIcon("Share", "M12 15V3 M7 8L12 3L17 8 M5 11H4V19Q4 21 6 21H18Q20 21 20 19V11H19") }
    val Copy by lazy { lineIcon("Copy", "M10 8H19Q21 8 21 10V19Q21 21 19 21H10Q8 21 8 19V10Q8 8 10 8 M4 16Q3 16 3 14V5Q3 3 5 3H14Q16 3 16 4") }
    val Qr by lazy { lineIcon("Qr", "M3 3H9V9H3Z M15 3H21V9H15Z M3 15H9V21H3Z M14 14H17V17H21V21 M14 19V21 M21 13V13.2") }
    val Album by lazy { lineIcon("Album", "M5 3H19Q21 3 21 5V19Q21 21 19 21H5Q3 21 3 19V5Q3 3 5 3 M3 17L9 11L14 16L17 13L21 17 M15 8H15.5") }
    val Monitor by lazy { lineIcon("Monitor", "M4 4H20Q22 4 22 6V15Q22 17 20 17H4Q2 17 2 15V6Q2 4 4 4 M12 17V21 M8 21H16") }
    val Shield by lazy { lineIcon("Shield", "M12 2L21 6V11Q21 18 12 22Q3 18 3 11V6Z M8.5 12L11 14.5L16 9.5") }
    val Expand by lazy { lineIcon("Expand", "M9 4H4V9 M15 4H20V9 M20 15V20H15 M9 20H4V15") }

    val Plus: ImageVector by lazy {
        icon("Plus") {
            stroke(2f) {
                moveTo(5f, 12f); horizontalLineTo(19f)
                moveTo(12f, 5f); verticalLineTo(19f)
            }
        }
    }

    val Download: ImageVector by lazy {
        icon("Download") {
            stroke(2f) {
                moveTo(21f, 15f); verticalLineTo(19f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                verticalLineTo(15f)
                moveTo(7f, 10f); lineTo(12f, 15f); lineTo(17f, 10f)
                moveTo(12f, 15f); verticalLineTo(3f)
            }
        }
    }

    val PlusBold: ImageVector by lazy {
        icon("PlusBold") {
            stroke(2.6f) {
                moveTo(5f, 12f); horizontalLineTo(19f)
                moveTo(12f, 5f); verticalLineTo(19f)
            }
        }
    }

    val X: ImageVector by lazy {
        icon("X") {
            stroke(2f) {
                moveTo(18f, 6f); lineTo(6f, 18f)
                moveTo(6f, 6f); lineTo(18f, 18f)
            }
        }
    }

    val Ellipsis: ImageVector by lazy {
        icon("Ellipsis") {
            path(fill = SolidColor(Color.Black)) {
                moveTo(5f, 12f); moveToRelative(-1.6f, 0f)
                arcToRelative(1.6f, 1.6f, 0f, true, true, 3.2f, 0f)
                arcToRelative(1.6f, 1.6f, 0f, true, true, -3.2f, 0f)
                moveTo(12f, 12f); moveToRelative(-1.6f, 0f)
                arcToRelative(1.6f, 1.6f, 0f, true, true, 3.2f, 0f)
                arcToRelative(1.6f, 1.6f, 0f, true, true, -3.2f, 0f)
                moveTo(19f, 12f); moveToRelative(-1.6f, 0f)
                arcToRelative(1.6f, 1.6f, 0f, true, true, 3.2f, 0f)
                arcToRelative(1.6f, 1.6f, 0f, true, true, -3.2f, 0f)
            }
        }
    }

    val ArrowLeft: ImageVector by lazy {
        icon("ArrowLeft") {
            stroke(2f) {
                moveTo(12f, 19f); lineTo(5f, 12f); lineTo(12f, 5f)
                moveTo(19f, 12f); horizontalLineTo(5f)
            }
        }
    }

    val ArrowRight: ImageVector by lazy {
        icon("ArrowRight") {
            stroke(2f) {
                moveTo(5f, 12f); horizontalLineTo(19f)
                moveTo(12f, 5f); lineTo(19f, 12f); lineTo(12f, 19f)
            }
        }
    }

    val ArrowUp: ImageVector by lazy {
        icon("ArrowUp") {
            stroke(2f) {
                moveTo(5f, 12f); lineTo(12f, 5f); lineTo(19f, 12f)
                moveTo(12f, 19f); verticalLineTo(5f)
            }
        }
    }

    val ArrowDown: ImageVector by lazy {
        icon("ArrowDown") {
            stroke(2f) {
                moveTo(12f, 5f); verticalLineTo(19f)
                moveTo(19f, 12f); lineTo(12f, 19f); lineTo(5f, 12f)
            }
        }
    }

    val ArrowLeftRight: ImageVector by lazy {
        icon("ArrowLeftRight") {
            stroke(2f) {
                moveTo(8f, 3f); lineTo(4f, 7f); lineTo(8f, 11f)
                moveTo(4f, 7f); horizontalLineTo(20f)
                moveTo(16f, 21f); lineTo(20f, 17f); lineTo(16f, 13f)
                moveTo(20f, 17f); horizontalLineTo(4f)
            }
        }
    }

    val Bookmark: ImageVector by lazy {
        icon("Bookmark") {
            stroke(2f, fill = false) {
                moveTo(19f, 21f); lineTo(12f, 17f); lineTo(5f, 21f)
                verticalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                horizontalLineTo(17f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                close()
            }
        }
    }

    val BookmarkFilled: ImageVector by lazy {
        icon("BookmarkFilled") {
            stroke(2f, fill = true) {
                moveTo(19f, 21f); lineTo(12f, 17f); lineTo(5f, 21f)
                verticalLineTo(5f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                horizontalLineTo(17f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                close()
            }
        }
    }

    val Clock: ImageVector by lazy {
        icon("Clock") {
            stroke(2f) {
                moveTo(12f, 2f)
                arcToRelative(10f, 10f, 0f, true, false, 0f, 20f)
                arcToRelative(10f, 10f, 0f, true, false, 0f, -20f)
                moveTo(12f, 6f); verticalLineTo(12f); lineTo(16f, 14f)
            }
        }
    }

    val Layers: ImageVector by lazy {
        icon("Layers") {
            stroke(2f) {
                moveTo(12f, 2f); lineTo(2f, 7f); lineTo(12f, 12f); lineTo(22f, 7f); close()
                moveTo(2f, 12f); lineTo(12f, 17f); lineTo(22f, 12f)
                moveTo(2f, 17f); lineTo(12f, 22f); lineTo(22f, 17f)
            }
        }
    }

    val RotateCw: ImageVector by lazy {
        icon("RotateCw") {
            stroke(2f) {
                moveTo(21f, 12f)
                arcToRelative(9f, 9f, 0f, true, true, -2.64f, -6.36f)
                lineTo(21f, 8f)
                moveTo(21f, 3f); verticalLineTo(8f); horizontalLineTo(16f)
            }
        }
    }

    val Settings2: ImageVector by lazy {
        icon("Settings2") {
            stroke(2f) {
                moveTo(20f, 7f); horizontalLineTo(17f)
                moveTo(11f, 7f); horizontalLineTo(4f)
                moveTo(14f, 4f)
                arcToRelative(3f, 3f, 0f, true, false, 0f, 6f)
                arcToRelative(3f, 3f, 0f, true, false, 0f, -6f)
                moveTo(20f, 17f); horizontalLineTo(13f)
                moveTo(7f, 17f); horizontalLineTo(4f)
                moveTo(10f, 14f)
                arcToRelative(3f, 3f, 0f, true, false, 0f, 6f)
                arcToRelative(3f, 3f, 0f, true, false, 0f, -6f)
            }
        }
    }

    val Undo2: ImageVector by lazy {
        icon("Undo2") {
            stroke(2f) {
                moveTo(9f, 14f); lineTo(4f, 9f); lineTo(9f, 4f)
                moveTo(20f, 20f); verticalLineTo(13f)
                arcToRelative(4f, 4f, 0f, false, false, -4f, -4f)
                horizontalLineTo(4f)
            }
        }
    }

    val Check: ImageVector by lazy {
        icon("Check") {
            stroke(3f) {
                moveTo(20f, 6f); lineTo(9f, 17f); lineTo(4f, 12f)
            }
        }
    }

    val ChevronDown: ImageVector by lazy {
        icon("ChevronDown") {
            stroke(2f) {
                moveTo(6f, 9f); lineTo(12f, 15f); lineTo(18f, 9f)
            }
        }
    }

    val LayoutGrid: ImageVector by lazy {
        icon("LayoutGrid") {
            stroke(2f) {
                moveTo(4f, 3f); horizontalLineTo(9f); arcToRelative(1f, 1f, 0f, false, true, 1f, 1f)
                verticalLineTo(9f); arcToRelative(1f, 1f, 0f, false, true, -1f, 1f)
                horizontalLineTo(4f); arcToRelative(1f, 1f, 0f, false, true, -1f, -1f)
                verticalLineTo(4f); arcToRelative(1f, 1f, 0f, false, true, 1f, -1f); close()

                moveTo(15f, 3f); horizontalLineTo(20f); arcToRelative(1f, 1f, 0f, false, true, 1f, 1f)
                verticalLineTo(9f); arcToRelative(1f, 1f, 0f, false, true, -1f, 1f)
                horizontalLineTo(15f); arcToRelative(1f, 1f, 0f, false, true, -1f, -1f)
                verticalLineTo(4f); arcToRelative(1f, 1f, 0f, false, true, 1f, -1f); close()

                moveTo(4f, 14f); horizontalLineTo(9f); arcToRelative(1f, 1f, 0f, false, true, 1f, 1f)
                verticalLineTo(20f); arcToRelative(1f, 1f, 0f, false, true, -1f, 1f)
                horizontalLineTo(4f); arcToRelative(1f, 1f, 0f, false, true, -1f, -1f)
                verticalLineTo(15f); arcToRelative(1f, 1f, 0f, false, true, 1f, -1f); close()

                moveTo(15f, 14f); horizontalLineTo(20f); arcToRelative(1f, 1f, 0f, false, true, 1f, 1f)
                verticalLineTo(20f); arcToRelative(1f, 1f, 0f, false, true, -1f, 1f)
                horizontalLineTo(15f); arcToRelative(1f, 1f, 0f, false, true, -1f, -1f)
                verticalLineTo(15f); arcToRelative(1f, 1f, 0f, false, true, 1f, -1f); close()
            }
        }
    }

    val Rows3: ImageVector by lazy {
        icon("Rows3") {
            stroke(2f) {
                moveTo(5f, 3f); horizontalLineTo(19f); arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                verticalLineTo(19f); arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(5f); arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                verticalLineTo(5f); arcToRelative(2f, 2f, 0f, false, true, 2f, -2f); close()
                moveTo(3f, 9f); horizontalLineTo(21f)
                moveTo(3f, 15f); horizontalLineTo(21f)
            }
        }
    }

    val ListChecks: ImageVector by lazy {
        icon("ListChecks") {
            stroke(2f) {
                moveTo(3f, 6f); lineTo(5f, 8f); lineTo(9f, 4f)
                moveTo(3f, 12f); lineTo(5f, 14f); lineTo(9f, 10f)
                moveTo(3f, 18f); lineTo(5f, 20f); lineTo(9f, 16f)
                moveTo(13f, 6f); horizontalLineTo(21f)
                moveTo(13f, 12f); horizontalLineTo(21f)
                moveTo(13f, 18f); horizontalLineTo(21f)
            }
        }
    }

    val Trash2: ImageVector by lazy {
        icon("Trash2") {
            stroke(2f) {
                moveTo(3f, 6f); horizontalLineTo(21f)
                moveTo(19f, 6f); verticalLineTo(20f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, 2f)
                horizontalLineTo(7f)
                arcToRelative(2f, 2f, 0f, false, true, -2f, -2f)
                verticalLineTo(6f)
                moveTo(8f, 6f); verticalLineTo(4f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, -2f)
                horizontalLineTo(14f)
                arcToRelative(2f, 2f, 0f, false, true, 2f, 2f)
                verticalLineTo(6f)
                moveTo(10f, 11f); verticalLineTo(17f)
                moveTo(14f, 11f); verticalLineTo(17f)
            }
        }
    }

    val Pointer: ImageVector by lazy {
        icon("Pointer") {
            stroke(2f) {
                moveTo(18f, 11f); verticalLineTo(6f)
                arcToRelative(2f, 2f, 0f, false, false, -4f, 0f)
                moveTo(14f, 10f); verticalLineTo(4f)
                arcToRelative(2f, 2f, 0f, false, false, -4f, 0f)
                verticalLineTo(14f)
                lineTo(7.4f, 11.4f)
                arcToRelative(2f, 2f, 0f, false, false, -2.83f, 2.83f)
                lineTo(9.2f, 19.6f)
                arcTo(6f, 6f, 0f, false, false, 13.5f, 21.5f)
                horizontalLineTo(15f)
                arcToRelative(5f, 5f, 0f, false, false, 5f, -5f)
                verticalLineTo(11f)
                arcToRelative(2f, 2f, 0f, false, false, -2f, -2f)
            }
        }
    }

    val Hand: ImageVector by lazy {
        icon("Hand") {
            stroke(2f) {
                moveTo(18f, 11f); verticalLineTo(6f); arcToRelative(2f, 2f, 0f, false, false, -4f, 0f)
                moveTo(14f, 10f); verticalLineTo(4f); arcToRelative(2f, 2f, 0f, false, false, -4f, 0f); verticalLineTo(10f)
                moveTo(10f, 10.5f); verticalLineTo(6f); arcToRelative(2f, 2f, 0f, false, false, -4f, 0f); verticalLineTo(14f)
                arcToRelative(7f, 7f, 0f, false, false, 14f, 0f)
                verticalLineTo(9f); arcToRelative(2f, 2f, 0f, false, false, -2f, -2f)
            }
        }
    }

    val MoveLeft: ImageVector by lazy {
        icon("MoveLeft") {
            stroke(2f) {
                moveTo(6f, 8f); lineTo(2f, 12f); lineTo(6f, 16f)
                moveTo(2f, 12f); horizontalLineTo(22f)
            }
        }
    }

    val MoveRight: ImageVector by lazy {
        icon("MoveRight") {
            stroke(2f) {
                moveTo(18f, 8f); lineTo(22f, 12f); lineTo(18f, 16f)
                moveTo(2f, 12f); horizontalLineTo(22f)
            }
        }
    }

    val MoveUp: ImageVector by lazy {
        icon("MoveUp") {
            stroke(2f) {
                moveTo(8f, 6f); lineTo(12f, 2f); lineTo(16f, 6f)
                moveTo(12f, 2f); verticalLineTo(22f)
            }
        }
    }

    val MoveDown: ImageVector by lazy {
        icon("MoveDown") {
            stroke(2f) {
                moveTo(8f, 18f); lineTo(12f, 22f); lineTo(16f, 18f)
                moveTo(12f, 2f); verticalLineTo(22f)
            }
        }
    }

    val ChevronsLeft: ImageVector by lazy {
        icon("ChevronsLeft") {
            stroke(2f) {
                moveTo(11f, 17f); lineTo(6f, 12f); lineTo(11f, 7f)
                moveTo(18f, 17f); lineTo(13f, 12f); lineTo(18f, 7f)
            }
        }
    }

    val ChevronsRight: ImageVector by lazy {
        icon("ChevronsRight") {
            stroke(2f) {
                moveTo(6f, 17f); lineTo(11f, 12f); lineTo(6f, 7f)
                moveTo(13f, 17f); lineTo(18f, 12f); lineTo(13f, 7f)
            }
        }
    }
}
