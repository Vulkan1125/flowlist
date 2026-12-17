package dev.flowlist.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp

private const val ART_W = 200f
private const val ART_H = 150f

private data class EditorialPalette(
    val ink: Color,
    val cream: Color,
    val sagePale: Color,
    val sage: Color,
    val leaf: Color,
    val yellow: Color,
    val coral: Color,
    val shadow: Color,
)

private fun editorialPalette(dark: Boolean): EditorialPalette = if (dark) {
    EditorialPalette(
        ink = Color(0xFFDCE8E2),
        cream = Color(0xFF3A423C),
        sagePale = Color(0xFF2F4239),
        sage = Color(0xFF4A6655),
        leaf = Color(0xFF7FA68B),
        yellow = Color(0xFFE7B955),
        coral = Color(0xFFDF7B66),
        shadow = Color.Black.copy(alpha = 0.28f),
    )
} else {
    EditorialPalette(
        ink = Color(0xFF263544),
        cream = Color(0xFFF3E9D7),
        sagePale = Color(0xFFDFEBE0),
        sage = Color(0xFFC2D6C4),
        leaf = Color(0xFF7A9C83),
        yellow = Color(0xFFF0C455),
        coral = Color(0xFFE2745F),
        shadow = Color(0xFF263544).copy(alpha = 0.08f),
    )
}

/** Soft editorial still life: paper-green pods with a yellow butterfly. */
@Composable
fun TodayIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(200.dp, 150.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            // Ground shadow.
            drawOval(
                color = p.shadow,
                topLeft = Offset(48f, 127f),
                size = Size(104f, 11f),
            )

            // Leaves and stems either side of the paper pods.
            val paleLeafLeft = Path().apply {
                moveTo(74f, 127f)
                cubicTo(57f, 126f, 36f, 110f, 34f, 88f)
                cubicTo(54f, 88f, 74f, 104f, 78f, 126f)
                close()
            }
            drawPath(paleLeafLeft, p.sagePale)
            val paleLeafRight = Path().apply {
                moveTo(126f, 127f)
                cubicTo(143f, 126f, 164f, 110f, 166f, 88f)
                cubicTo(146f, 88f, 126f, 104f, 122f, 126f)
                close()
            }
            drawPath(paleLeafRight, p.sagePale)

            val stemLeft = Path().apply {
                moveTo(61f, 129f)
                cubicTo(58f, 117f, 53f, 106f, 47f, 96f)
            }
            drawEditorialLine(stemLeft, p.ink.copy(alpha = 0.42f), 1.2f)
            val stemRight = Path().apply {
                moveTo(139f, 129f)
                cubicTo(142f, 117f, 147f, 106f, 153f, 96f)
            }
            drawEditorialLine(stemRight, p.ink.copy(alpha = 0.42f), 1.2f)

            val darkLeafLeft = Path().apply {
                moveTo(82f, 129f)
                cubicTo(70f, 124f, 58f, 116f, 54f, 100f)
                cubicTo(68f, 102f, 80f, 114f, 85f, 127f)
                close()
            }
            drawPath(darkLeafLeft, p.leaf)
            val darkLeafRight = Path().apply {
                moveTo(118f, 129f)
                cubicTo(130f, 124f, 142f, 116f, 146f, 100f)
                cubicTo(132f, 102f, 120f, 114f, 115f, 127f)
                close()
            }
            drawPath(darkLeafRight, p.leaf)
            val veinLeft = Path().apply {
                moveTo(80f, 126f)
                cubicTo(72f, 118f, 64f, 110f, 58f, 102f)
            }
            drawEditorialLine(veinLeft, p.ink.copy(alpha = 0.34f), 0.9f)
            val veinRight = Path().apply {
                moveTo(120f, 126f)
                cubicTo(128f, 118f, 136f, 110f, 142f, 102f)
            }
            drawEditorialLine(veinRight, p.ink.copy(alpha = 0.34f), 0.9f)

            // Floating dots and pebbles.
            drawCircle(p.coral, 3.6f, Offset(43f, 83f))
            drawCircle(p.yellow, 2.7f, Offset(51f, 71f))
            drawCircle(p.sage, 2.2f, Offset(31f, 101f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.8f, Offset(36f, 115f))
            drawCircle(p.yellow, 2.8f, Offset(157f, 79f))
            drawCircle(p.coral, 3.2f, Offset(168f, 101f))
            drawCircle(p.sage, 2.2f, Offset(163f, 114f))
            drawCircle(p.yellow.copy(alpha = 0.85f), 1.8f, Offset(174f, 72f))

            // Central paper-green pods.
            val leftPod = Path().apply {
                moveTo(95f, 82f)
                cubicTo(84f, 77f, 73f, 88f, 71f, 101f)
                cubicTo(69f, 115f, 76f, 128f, 89f, 129f)
                cubicTo(98f, 130f, 101f, 120f, 100f, 107f)
                cubicTo(100f, 98f, 99f, 88f, 95f, 82f)
                close()
            }
            drawEditorialFill(leftPod, p.sagePale, outline, 1.15f)
            val rightPod = Path().apply {
                moveTo(105f, 82f)
                cubicTo(116f, 77f, 127f, 88f, 129f, 101f)
                cubicTo(131f, 115f, 124f, 128f, 111f, 129f)
                cubicTo(102f, 130f, 99f, 120f, 100f, 107f)
                cubicTo(100f, 98f, 101f, 88f, 105f, 82f)
                close()
            }
            drawEditorialFill(rightPod, p.cream, outline, 1.15f)

            val creaseLeft = Path().apply {
                moveTo(86f, 94f)
                cubicTo(80f, 103f, 80f, 116f, 86f, 123f)
            }
            drawEditorialLine(creaseLeft, p.ink.copy(alpha = 0.34f), 1.0f)
            val creaseRight = Path().apply {
                moveTo(114f, 94f)
                cubicTo(120f, 103f, 120f, 116f, 114f, 123f)
            }
            drawEditorialLine(creaseRight, p.ink.copy(alpha = 0.34f), 1.0f)
            drawEditorialLine(
                Path().apply {
                    moveTo(78f, 112f)
                    cubicTo(77f, 118f, 79f, 123f, 83f, 126f)
                },
                p.ink.copy(alpha = 0.18f),
                0.9f,
            )

            // Yellow butterfly resting on the pods.
            val upperWingLeft = Path().apply {
                moveTo(100f, 64f)
                cubicTo(95f, 49f, 79f, 35f, 61f, 38f)
                cubicTo(45f, 41f, 46f, 59f, 64f, 67f)
                cubicTo(78f, 73f, 92f, 70f, 100f, 64f)
                close()
            }
            val upperWingRight = Path().apply {
                moveTo(100f, 64f)
                cubicTo(105f, 49f, 121f, 35f, 139f, 38f)
                cubicTo(155f, 41f, 154f, 59f, 136f, 67f)
                cubicTo(122f, 73f, 108f, 70f, 100f, 64f)
                close()
            }
            val lowerWingLeft = Path().apply {
                moveTo(100f, 67f)
                cubicTo(88f, 65f, 73f, 70f, 66f, 81f)
                cubicTo(78f, 87f, 93f, 80f, 100f, 69f)
                close()
            }
            val lowerWingRight = Path().apply {
                moveTo(100f, 67f)
                cubicTo(112f, 65f, 127f, 70f, 134f, 81f)
                cubicTo(122f, 87f, 107f, 80f, 100f, 69f)
                close()
            }
            drawEditorialFill(lowerWingLeft, p.yellow, outline, 1.2f)
            drawEditorialFill(lowerWingRight, p.yellow, outline, 1.2f)
            drawEditorialFill(upperWingLeft, p.yellow, outline, 1.5f)
            drawEditorialFill(upperWingRight, p.yellow, outline, 1.5f)

            // Wing line work.
            val wingMark = p.ink.copy(alpha = if (dark) 0.72f else 0.7f)
            drawEditorialLine(
                Path().apply {
                    moveTo(84f, 57f)
                    cubicTo(78f, 49f, 67f, 47f, 58f, 52f)
                },
                wingMark,
                1.2f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(86f, 61f)
                    cubicTo(76f, 64f, 66f, 62f, 58f, 58f)
                },
                wingMark,
                1.1f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(116f, 57f)
                    cubicTo(122f, 49f, 133f, 47f, 142f, 52f)
                },
                wingMark,
                1.2f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(114f, 61f)
                    cubicTo(124f, 64f, 134f, 62f, 142f, 58f)
                },
                wingMark,
                1.1f,
            )
            drawCircle(p.ink.copy(alpha = 0.75f), 1.6f, Offset(71f, 55f))
            drawCircle(p.ink.copy(alpha = 0.75f), 1.6f, Offset(129f, 55f))

            // Body, head and antennae.
            drawLine(
                color = p.ink,
                start = Offset(100f, 57f),
                end = Offset(100f, 78f),
                strokeWidth = 3.2f,
                cap = StrokeCap.Round,
            )
            drawCircle(p.ink, 2.9f, Offset(100f, 54f))
            val antennaLeft = Path().apply {
                moveTo(99f, 52f)
                cubicTo(95f, 45f, 89f, 40f, 86f, 35f)
            }
            val antennaRight = Path().apply {
                moveTo(101f, 52f)
                cubicTo(105f, 45f, 111f, 40f, 114f, 35f)
            }
            drawEditorialLine(antennaLeft, p.ink, 1.1f)
            drawEditorialLine(antennaRight, p.ink, 1.1f)
            drawCircle(p.ink, 1.3f, Offset(86f, 35f))
            drawCircle(p.ink, 1.3f, Offset(114f, 35f))

            // A few tiny sparks in the air.
            drawCircle(p.yellow, 2.2f, Offset(43f, 37f))
            drawCircle(p.coral, 2.0f, Offset(157f, 41f))
            drawCircle(p.sage, 1.6f, Offset(160f, 56f))
        }
    }
}

/** Open paper tray with a coral paper plane taking off. */
@Composable
fun InboxIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(200.dp, 150.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(
                color = p.shadow,
                topLeft = Offset(46f, 128f),
                size = Size(108f, 11f),
            )

            // Botanical backdrop around the tray.
            val paleLeafLeft = Path().apply {
                moveTo(62f, 128f)
                cubicTo(44f, 122f, 32f, 108f, 32f, 86f)
                cubicTo(50f, 88f, 66f, 102f, 70f, 124f)
                close()
            }
            drawPath(paleLeafLeft, p.sagePale)
            val paleLeafRight = Path().apply {
                moveTo(138f, 128f)
                cubicTo(156f, 122f, 168f, 108f, 168f, 86f)
                cubicTo(150f, 88f, 134f, 102f, 130f, 124f)
                close()
            }
            drawPath(paleLeafRight, p.sage)
            val darkLeafRight = Path().apply {
                moveTo(148f, 128f)
                cubicTo(162f, 118f, 172f, 104f, 172f, 92f)
                cubicTo(158f, 96f, 148f, 108f, 144f, 124f)
                close()
            }
            drawPath(darkLeafRight, p.leaf)
            val darkLeafLeft = Path().apply {
                moveTo(52f, 128f)
                cubicTo(40f, 118f, 30f, 104f, 28f, 92f)
                cubicTo(42f, 96f, 52f, 108f, 56f, 124f)
                close()
            }
            drawPath(darkLeafLeft, p.leaf)
            drawEditorialLine(
                Path().apply {
                    moveTo(49f, 125f)
                    cubicTo(43f, 116f, 37f, 107f, 32f, 98f)
                },
                p.ink.copy(alpha = 0.34f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(151f, 125f)
                    cubicTo(157f, 116f, 163f, 107f, 168f, 98f)
                },
                p.ink.copy(alpha = 0.34f),
                0.9f,
            )

            // Scattered dots.
            drawCircle(p.coral, 3.2f, Offset(32f, 76f))
            drawCircle(p.yellow, 2.6f, Offset(46f, 66f))
            drawCircle(p.sage, 2.0f, Offset(166f, 66f))
            drawCircle(p.yellow, 2.6f, Offset(172f, 76f))
            drawCircle(p.coral, 2.8f, Offset(178f, 98f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.8f, Offset(24f, 102f))

            // Papers peeking out of the tray.
            val sheetLeft = Path().apply {
                moveTo(66f, 97f)
                lineTo(74f, 62f)
                cubicTo(75f, 59f, 77f, 58f, 80f, 58f)
                lineTo(108f, 53f)
                cubicTo(111f, 53f, 113f, 54f, 114f, 57f)
                lineTo(128f, 97f)
                close()
            }
            drawEditorialFill(sheetLeft, p.cream, outline, 1.35f)
            val sheetRight = Path().apply {
                moveTo(100f, 97f)
                lineTo(115f, 55f)
                cubicTo(116f, 52f, 118f, 51f, 121f, 52f)
                lineTo(146f, 59f)
                cubicTo(149f, 60f, 150f, 62f, 149f, 65f)
                lineTo(141f, 97f)
                close()
            }
            drawEditorialFill(sheetRight, p.sagePale, outline, 1.25f)
            drawEditorialLine(
                Path().apply {
                    moveTo(86f, 67f)
                    lineTo(106f, 63f)
                },
                p.ink.copy(alpha = 0.38f),
                1.0f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(84f, 76f)
                    lineTo(108f, 72f)
                },
                p.ink.copy(alpha = 0.38f),
                1.0f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(123f, 63f)
                    lineTo(141f, 68f)
                },
                p.ink.copy(alpha = 0.32f),
                1.0f,
            )

            // Tray body and rim.
            val tray = Path().apply {
                moveTo(39f, 96f)
                lineTo(161f, 96f)
                lineTo(147f, 124f)
                cubicTo(145f, 129f, 141f, 131f, 136f, 131f)
                lineTo(64f, 131f)
                cubicTo(59f, 131f, 55f, 129f, 53f, 124f)
                close()
            }
            drawEditorialFill(tray, p.cream, outline, 1.55f)
            val trayRim = Path().apply {
                moveTo(40f, 93f)
                cubicTo(40f, 90f, 42f, 88f, 45f, 88f)
                lineTo(155f, 88f)
                cubicTo(158f, 88f, 160f, 90f, 160f, 93f)
                lineTo(160f, 96f)
                lineTo(40f, 96f)
                close()
            }
            drawEditorialFill(trayRim, p.sage, outline, 1.35f)
            val trayPocket = Path().apply {
                moveTo(57f, 103f)
                lineTo(57f, 111f)
                cubicTo(57f, 119f, 63f, 123f, 71f, 123f)
                lineTo(129f, 123f)
                cubicTo(137f, 123f, 143f, 119f, 143f, 111f)
                lineTo(143f, 103f)
            }
            drawEditorialLine(trayPocket, p.ink.copy(alpha = 0.42f), 1.05f)
            // Small pencil hatch on the tray's lower edge.
            drawEditorialLine(
                Path().apply {
                    moveTo(124f, 121f)
                    lineTo(130f, 127f)
                },
                p.ink.copy(alpha = 0.22f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(130f, 119f)
                    lineTo(137f, 126f)
                },
                p.ink.copy(alpha = 0.22f),
                0.9f,
            )

            // Coral paper plane with dotted flight trail.
            val trailColor = p.ink.copy(alpha = 0.42f)
            for ((x, y) in listOf(
                129f to 75f,
                134f to 70f,
                139f to 65f,
                145f to 60f,
            )) {
                drawCircle(trailColor, 1.3f, Offset(x, y))
            }
            val planeWing = Path().apply {
                moveTo(130f, 56f)
                lineTo(177f, 29f)
                lineTo(158f, 56f)
                close()
            }
            val planeFold = Path().apply {
                moveTo(158f, 56f)
                lineTo(177f, 29f)
                lineTo(164f, 65f)
                cubicTo(161f, 67f, 158f, 65f, 156f, 62f)
                close()
            }
            drawEditorialFill(planeWing, p.coral, p.ink.copy(alpha = 0.8f), 1.35f)
            drawEditorialFill(planeFold, p.coral, p.ink.copy(alpha = 0.8f), 1.15f)
            drawEditorialLine(
                Path().apply {
                    moveTo(177f, 29f)
                    lineTo(156f, 57f)
                },
                p.ink.copy(alpha = 0.75f),
                1.05f,
            )

            // Tiny air marks.
            drawCircle(p.yellow, 2.2f, Offset(150f, 26f))
            drawCircle(p.sage, 1.6f, Offset(182f, 50f))
            drawCircle(p.coral.copy(alpha = 0.8f), 1.8f, Offset(118f, 42f))
        }
    }
}

private fun DrawScope.drawEditorialFill(
    path: Path,
    fill: Color,
    outline: Color,
    strokeWidth: Float,
) {
    drawPath(path, fill)
    drawPath(
        path = path,
        color = outline,
        style = Stroke(
            width = strokeWidth,
            cap = StrokeCap.Round,
            join = StrokeJoin.Round,
        ),
    )
}

private fun DrawScope.drawEditorialLine(
    path: Path,
    color: Color,
    strokeWidth: Float,
) {
    drawPath(
        path = path,
        color = color,
        style = Stroke(
            width = strokeWidth,
            cap = StrokeCap.Round,
            join = StrokeJoin.Round,
        ),
    )
}

private inline fun DrawScope.scaleEditorial(block: DrawScope.() -> Unit) {
    withTransform({
        scale(size.width / ART_W, size.height / ART_H, pivot = Offset.Zero)
    }) {
        block()
    }
}
