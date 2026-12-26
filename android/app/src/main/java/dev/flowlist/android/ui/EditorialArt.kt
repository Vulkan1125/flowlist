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

/** Soft editorial still life: a quiet morning desk by a sunlit window. */
@Composable
fun TodayIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(224.dp, 168.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            val softLine = p.ink.copy(alpha = if (dark) 0.42f else 0.4f)

            // Ground shadow under the desk.
            drawOval(
                color = p.shadow,
                topLeft = Offset(28f, 132f),
                size = Size(144f, 9f),
            )

            // Cosy window with morning sun (or a crescent moon at night).
            val window = Path().apply {
                moveTo(68f, 18f)
                lineTo(132f, 18f)
                cubicTo(136f, 18f, 140f, 22f, 140f, 26f)
                lineTo(140f, 92f)
                lineTo(60f, 92f)
                lineTo(60f, 26f)
                cubicTo(60f, 22f, 64f, 18f, 68f, 18f)
                close()
            }
            drawEditorialFill(window, p.cream, outline, 1.35f)
            // Soft inner frame line.
            drawEditorialLine(
                Path().apply {
                    moveTo(64f, 90f)
                    lineTo(64f, 27f)
                    cubicTo(64f, 24f, 66f, 22f, 69f, 22f)
                    lineTo(131f, 22f)
                    cubicTo(134f, 22f, 136f, 24f, 136f, 27f)
                    lineTo(136f, 90f)
                },
                p.ink.copy(alpha = 0.16f),
                0.9f,
            )
            if (dark) {
                // Crescent moon carved from the window sky.
                drawCircle(p.yellow, 12.5f, Offset(109f, 38f))
                drawCircle(p.cream, 11f, Offset(103.5f, 33f))
                // Little stars.
                drawCircle(p.yellow, 1.25f, Offset(79f, 33f))
                drawCircle(p.yellow, 1.0f, Offset(88f, 25f))
                drawCircle(p.yellow, 1.45f, Offset(124f, 30f))
                drawCircle(p.yellow.copy(alpha = 0.75f), 0.9f, Offset(84f, 43f))
                drawEditorialLine(
                    Path().apply {
                        moveTo(117f, 43f)
                        lineTo(121f, 43f)
                    },
                    p.yellow.copy(alpha = 0.8f),
                    0.9f,
                )
                drawEditorialLine(
                    Path().apply {
                        moveTo(119f, 41f)
                        lineTo(119f, 45f)
                    },
                    p.yellow.copy(alpha = 0.8f),
                    0.9f,
                )
            } else {
                // Warm morning sun with a couple of tiny rays.
                drawCircle(p.yellow, 13f, Offset(107f, 39f))
                drawEditorialLine(
                    Path().apply {
                        moveTo(91f, 28f)
                        lineTo(88f, 24f)
                    },
                    p.yellow,
                    1.2f,
                )
                drawEditorialLine(
                    Path().apply {
                        moveTo(118f, 23f)
                        lineTo(120f, 19f)
                    },
                    p.yellow,
                    1.2f,
                )
                drawEditorialLine(
                    Path().apply {
                        moveTo(124f, 34f)
                        lineTo(128f, 33f)
                    },
                    p.yellow,
                    1.2f,
                )
            }
            // Soft cloud.
            val cloud = Path().apply {
                moveTo(74f, 51f)
                cubicTo(72f, 45f, 79f, 42f, 84f, 46f)
                cubicTo(87f, 40f, 97f, 41f, 98f, 48f)
                cubicTo(102f, 47f, 104f, 53f, 99f, 55f)
                lineTo(77f, 55f)
                cubicTo(73f, 55f, 72f, 53f, 74f, 51f)
                close()
            }
            drawPath(cloud, p.sagePale)
            // Window mullion and latch.
            drawLine(softLine, Offset(100f, 18f), Offset(100f, 92f), 1.1f, StrokeCap.Round)
            drawCircle(p.ink.copy(alpha = 0.35f), 1.4f, Offset(100f, 58f))
            // Curtain rod and soft side drapes.
            drawLine(
                p.ink.copy(alpha = 0.5f),
                Offset(44f, 10f),
                Offset(156f, 10f),
                1.4f,
                StrokeCap.Round,
            )
            drawCircle(p.ink.copy(alpha = 0.5f), 2.0f, Offset(43f, 10f))
            drawCircle(p.ink.copy(alpha = 0.5f), 2.0f, Offset(157f, 10f))
            val curtainLeft = Path().apply {
                moveTo(47f, 12f)
                lineTo(69f, 12f)
                cubicTo(69f, 28f, 64f, 40f, 58f, 48f)
                cubicTo(65f, 55f, 70f, 70f, 68f, 89f)
                lineTo(47f, 89f)
                close()
            }
            val curtainRight = Path().apply {
                moveTo(153f, 12f)
                lineTo(131f, 12f)
                cubicTo(131f, 28f, 136f, 40f, 142f, 48f)
                cubicTo(135f, 55f, 130f, 70f, 132f, 89f)
                lineTo(153f, 89f)
                close()
            }
            drawEditorialFill(curtainLeft, p.sage, p.ink.copy(alpha = 0.45f), 1.05f)
            drawEditorialFill(curtainRight, p.sage, p.ink.copy(alpha = 0.45f), 1.05f)
            drawEditorialLine(
                Path().apply {
                    moveTo(55f, 18f)
                    cubicTo(55f, 34f, 54f, 46f, 55f, 62f)
                    cubicTo(56f, 72f, 56f, 80f, 55f, 86f)
                },
                p.ink.copy(alpha = 0.25f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(63f, 18f)
                    cubicTo(63f, 30f, 61f, 38f, 59f, 46f)
                },
                p.ink.copy(alpha = 0.25f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(145f, 18f)
                    cubicTo(145f, 34f, 146f, 46f, 145f, 62f)
                    cubicTo(144f, 72f, 144f, 80f, 145f, 86f)
                },
                p.ink.copy(alpha = 0.25f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(137f, 18f)
                    cubicTo(137f, 30f, 139f, 38f, 141f, 46f)
                },
                p.ink.copy(alpha = 0.25f),
                0.9f,
            )
            // Little sill.
            val sill = Path().apply {
                moveTo(52f, 94f)
                lineTo(148f, 94f)
                lineTo(147f, 99f)
                lineTo(53f, 99f)
                close()
            }
            drawEditorialFill(sill, p.sage, outline, 1.2f)

            // Desk surface with faint wood grain.
            val desk = Path().apply {
                moveTo(18f, 118f)
                cubicTo(52f, 114f, 80f, 116f, 100f, 116f)
                cubicTo(124f, 116f, 150f, 113f, 182f, 118f)
                cubicTo(176f, 130f, 160f, 135f, 100f, 135f)
                cubicTo(40f, 135f, 24f, 130f, 18f, 118f)
                close()
            }
            drawEditorialFill(desk, p.sagePale, outline, 1.4f)
            drawEditorialLine(
                Path().apply {
                    moveTo(22f, 121f)
                    cubicTo(48f, 130f, 70f, 132f, 100f, 132f)
                    cubicTo(132f, 132f, 156f, 129f, 178f, 121f)
                },
                p.ink.copy(alpha = 0.22f),
                0.95f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(38f, 125f)
                    cubicTo(54f, 128f, 66f, 129f, 78f, 129.5f)
                },
                p.ink.copy(alpha = 0.13f),
                0.85f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(122f, 129.5f)
                    cubicTo(136f, 128.5f, 148f, 126.5f, 160f, 124f)
                },
                p.ink.copy(alpha = 0.13f),
                0.85f,
            )

            // Potted plant on the left.
            val backLeaf = Path().apply {
                moveTo(45f, 100f)
                cubicTo(36f, 95f, 27f, 92f, 21f, 85f)
                cubicTo(32f, 84f, 43f, 89f, 49f, 99f)
                close()
            }
            drawPath(backLeaf, p.sagePale)
            val leafLeft = Path().apply {
                moveTo(47f, 101f)
                cubicTo(38f, 96f, 29f, 90f, 25f, 80f)
                cubicTo(38f, 81f, 47f, 88f, 51f, 100f)
                close()
            }
            drawPath(leafLeft, p.leaf)
            val leafRight = Path().apply {
                moveTo(48f, 101f)
                cubicTo(55f, 92f, 62f, 84f, 67f, 76f)
                cubicTo(56f, 76f, 47f, 85f, 44f, 100f)
                close()
            }
            drawPath(leafRight, p.sage)
            val leafTop = Path().apply {
                moveTo(46f, 100f)
                cubicTo(42f, 90f, 44f, 78f, 50f, 69f)
                cubicTo(56f, 78f, 55f, 91f, 50f, 100f)
                close()
            }
            drawPath(leafTop, p.leaf)
            // Leaf veins.
            drawEditorialLine(
                Path().apply {
                    moveTo(47f, 100f)
                    cubicTo(42f, 92f, 34f, 87f, 28f, 82f)
                },
                p.ink.copy(alpha = 0.32f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(39f, 90f)
                    cubicTo(38f, 87f, 36f, 85f, 34f, 84f)
                },
                p.ink.copy(alpha = 0.22f),
                0.75f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(47f, 100f)
                    cubicTo(51f, 91f, 58f, 84f, 64f, 79f)
                },
                p.ink.copy(alpha = 0.32f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(48f, 99f)
                    cubicTo(48f, 89f, 49f, 80f, 50f, 72f)
                },
                p.ink.copy(alpha = 0.28f),
                0.85f,
            )
            // Small yellow bud.
            drawCircle(p.yellow, 2.6f, Offset(58f, 78f))
            drawCircle(p.ink.copy(alpha = 0.35f), 0.9f, Offset(58f, 78f))
            val pot = Path().apply {
                moveTo(36f, 104f)
                lineTo(59f, 104f)
                lineTo(56f, 120f)
                cubicTo(55f, 123f, 53f, 124f, 50f, 124f)
                lineTo(45f, 124f)
                cubicTo(42f, 124f, 40f, 123f, 39f, 120f)
                close()
            }
            drawEditorialFill(pot, p.coral, p.ink.copy(alpha = 0.65f), 1.15f)
            val potRim = Path().apply {
                moveTo(34f, 100f)
                lineTo(61f, 100f)
                lineTo(60f, 105f)
                lineTo(35f, 105f)
                close()
            }
            drawEditorialFill(potRim, p.coral, p.ink.copy(alpha = 0.65f), 1.1f)
            drawEditorialLine(
                Path().apply {
                    moveTo(40f, 111f)
                    cubicTo(46f, 113f, 51f, 113f, 56f, 111f)
                },
                p.ink.copy(alpha = 0.28f),
                0.9f,
            )
            // Small fallen leaf on the desk beside the pot.
            val fallenLeaf = Path().apply {
                moveTo(66f, 123f)
                cubicTo(70f, 120f, 75f, 120f, 78f, 122f)
                cubicTo(74f, 125f, 69f, 125f, 66f, 123f)
                close()
            }
            drawPath(fallenLeaf, p.sage)
            drawEditorialLine(
                Path().apply {
                    moveTo(67f, 123f)
                    lineTo(76f, 122f)
                },
                p.ink.copy(alpha = 0.28f),
                0.75f,
            )

            // Open notebook in the centre, with a coral bookmark.
            val bookmark = Path().apply {
                moveTo(105f, 116f)
                lineTo(109f, 116f)
                lineTo(108f, 130f)
                lineTo(105f, 127f)
                lineTo(102f, 130f)
                close()
            }
            drawPath(bookmark, p.coral)
            val leftPage = Path().apply {
                moveTo(108f, 92f)
                cubicTo(98f, 89f, 84f, 89f, 76f, 91f)
                cubicTo(73f, 99f, 72f, 108f, 74f, 117f)
                cubicTo(84f, 115f, 97f, 117f, 107f, 121f)
                close()
            }
            val rightPage = Path().apply {
                moveTo(108f, 92f)
                cubicTo(118f, 89f, 133f, 88f, 141f, 91f)
                cubicTo(145f, 99f, 146f, 108f, 143f, 117f)
                cubicTo(134f, 114f, 119f, 116f, 107f, 121f)
                close()
            }
            drawEditorialFill(leftPage, p.cream, outline, 1.25f)
            drawEditorialFill(rightPage, p.cream, outline, 1.25f)
            drawEditorialLine(
                Path().apply {
                    moveTo(108f, 92f)
                    lineTo(107f, 121f)
                },
                p.ink.copy(alpha = 0.45f),
                1.0f,
            )
            // Soft ruled lines and a coral margin on the pages.
            for ((i, y) in listOf(98f, 104f, 110f).withIndex()) {
                drawEditorialLine(
                    Path().apply {
                        moveTo(82f, y - 1f + i * 0.6f)
                        cubicTo(90f, y - 2f, 98f, y - 1f, 103f, y + 0.5f)
                    },
                    p.ink.copy(alpha = 0.32f),
                    0.9f,
                )
            }
            drawEditorialLine(
                Path().apply {
                    moveTo(80f, 94f)
                    cubicTo(78f, 102f, 78f, 109f, 79f, 116f)
                },
                p.coral.copy(alpha = 0.45f),
                0.75f,
            )
            for ((i, y) in listOf(99f, 105f).withIndex()) {
                drawEditorialLine(
                    Path().apply {
                        moveTo(113f, y + i * 0.4f)
                        cubicTo(120f, y - 1f, 128f, y - 1f, 136f, y + 0.5f)
                    },
                    p.ink.copy(alpha = 0.32f),
                    0.9f,
                )
            }
            // Small note mark on the right page.
            drawCircle(p.yellow, 2.2f, Offset(113f, 112f))
            drawEditorialLine(
                Path().apply {
                    moveTo(118f, 112f)
                    lineTo(132f, 111f)
                },
                p.ink.copy(alpha = 0.3f),
                0.9f,
            )

            // Yellow pencil resting in front of the notebook, clear of the mug.
            val pencil = Path().apply {
                moveTo(114f, 129f)
                lineTo(136f, 124.5f)
                lineTo(137f, 127.5f)
                lineTo(115f, 132f)
                close()
            }
            drawEditorialFill(pencil, p.yellow, p.ink.copy(alpha = 0.55f), 1.0f)
            // Eraser and ferrule at the left end.
            val eraser = Path().apply {
                moveTo(110f, 130f)
                lineTo(114f, 129f)
                lineTo(115f, 132f)
                lineTo(111f, 133f)
                close()
            }
            drawEditorialFill(eraser, p.coral, p.ink.copy(alpha = 0.5f), 0.9f)
            drawEditorialLine(
                Path().apply {
                    moveTo(115f, 128.8f)
                    lineTo(116f, 131.8f)
                },
                p.ink.copy(alpha = 0.45f),
                0.8f,
            )
            // Tip.
            drawEditorialLine(
                Path().apply {
                    moveTo(136f, 124.5f)
                    lineTo(141f, 123f)
                    lineTo(137f, 127.5f)
                },
                p.ink.copy(alpha = 0.65f),
                0.95f,
            )
            drawCircle(p.ink.copy(alpha = 0.75f), 1.0f, Offset(140.5f, 123.2f))

            // Coaster and warm mug on the right.
            drawOval(
                color = p.sage,
                topLeft = Offset(143f, 117f),
                size = Size(32f, 8f),
            )
            drawOval(
                color = p.ink.copy(alpha = 0.28f),
                topLeft = Offset(143f, 117f),
                size = Size(32f, 8f),
                style = Stroke(width = 0.8f),
            )
            val handle = Path().apply {
                moveTo(166f, 101f)
                cubicTo(176f, 100f, 177f, 113f, 166f, 112f)
            }
            drawEditorialLine(handle, outline, 1.6f)
            val mug = Path().apply {
                moveTo(148f, 99f)
                lineTo(166f, 99f)
                lineTo(165f, 116f)
                cubicTo(165f, 120f, 162f, 122f, 158f, 122f)
                lineTo(156f, 122f)
                cubicTo(152f, 122f, 149f, 120f, 149f, 116f)
                close()
            }
            drawEditorialFill(mug, p.cream, outline, 1.3f)
            // Subtle highlight on the mug.
            drawEditorialLine(
                Path().apply {
                    moveTo(151.5f, 102f)
                    lineTo(151.5f, 113f)
                },
                p.ink.copy(alpha = 0.14f),
                0.8f,
            )
            drawOval(
                color = p.ink.copy(alpha = 0.82f),
                topLeft = Offset(148.5f, 96.5f),
                size = Size(17.5f, 5f),
            )
            drawLine(
                color = outline,
                start = Offset(148.5f, 99f),
                end = Offset(166f, 99f),
                strokeWidth = 1.2f,
                cap = StrokeCap.Round,
            )
            // Coral band on the mug.
            drawLine(
                color = p.coral,
                start = Offset(151f, 109f),
                end = Offset(163.5f, 109f),
                strokeWidth = 1.7f,
                cap = StrokeCap.Round,
            )
            val steam1 = Path().apply {
                moveTo(153f, 93f)
                cubicTo(150f, 89f, 156f, 87f, 153f, 82f)
            }
            val steam2 = Path().apply {
                moveTo(160f, 93f)
                cubicTo(163f, 89f, 158f, 86f, 161f, 82f)
            }
            drawEditorialLine(steam1, p.ink.copy(alpha = 0.3f), 1.0f)
            drawEditorialLine(steam2, p.ink.copy(alpha = 0.24f), 1.0f)

            // Subtle hatching under notebook and mug.
            drawEditorialLine(
                Path().apply {
                    moveTo(90f, 124f)
                    lineTo(95f, 128f)
                },
                p.ink.copy(alpha = 0.14f),
                0.8f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(96f, 124f)
                    lineTo(101f, 128f)
                },
                p.ink.copy(alpha = 0.12f),
                0.8f,
            )

            // Scattered quiet dots.
            drawCircle(p.yellow, 2.2f, Offset(47f, 39f))
            drawCircle(p.coral, 2.6f, Offset(167f, 63f))
            drawCircle(p.sage, 2.0f, Offset(23f, 102f))
            drawCircle(p.coral.copy(alpha = 0.8f), 1.8f, Offset(176f, 76f))
            drawCircle(p.yellow.copy(alpha = 0.85f), 1.7f, Offset(30f, 64f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.6f, Offset(184f, 108f))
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

/** Standing desk calendar with a dotted plan and a highlight date. */
@Composable
fun ForecastIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(200.dp, 150.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            val soft = p.ink.copy(alpha = 0.38f)
            drawOval(p.shadow, Offset(44f, 130f), Size(112f, 9f))

            // Leaves peeking behind the stand.
            val backLeaf = Path().apply {
                moveTo(64f, 126f)
                cubicTo(48f, 121f, 34f, 109f, 32f, 91f)
                cubicTo(49f, 93f, 62f, 106f, 68f, 124f)
                close()
            }
            drawPath(backLeaf, p.sagePale)
            val darkLeaf = Path().apply {
                moveTo(56f, 128f)
                cubicTo(45f, 122f, 36f, 113f, 33f, 100f)
                cubicTo(46f, 102f, 55f, 112f, 60f, 126f)
                close()
            }
            drawPath(darkLeaf, p.leaf)
            drawEditorialLine(
                Path().apply {
                    moveTo(56f, 126f)
                    cubicTo(49f, 119f, 42f, 111f, 38f, 104f)
                },
                p.ink.copy(alpha = 0.3f),
                0.85f,
            )
            val rightLeaf = Path().apply {
                moveTo(138f, 128f)
                cubicTo(152f, 123f, 164f, 113f, 168f, 99f)
                cubicTo(154f, 102f, 143f, 112f, 136f, 126f)
                close()
            }
            drawPath(rightLeaf, p.sage)
            drawEditorialLine(
                Path().apply {
                    moveTo(139f, 126f)
                    cubicTo(148f, 119f, 156f, 111f, 162f, 104f)
                },
                p.ink.copy(alpha = 0.28f),
                0.85f,
            )

            // Easel base.
            val base = Path().apply {
                moveTo(64f, 111f)
                lineTo(136f, 111f)
                lineTo(146f, 125f)
                cubicTo(147f, 127f, 145f, 128f, 143f, 128f)
                lineTo(57f, 128f)
                cubicTo(55f, 128f, 53f, 127f, 54f, 125f)
                close()
            }
            drawEditorialFill(base, p.sage, outline, 1.15f)

            // Calendar board.
            val board = Path().apply {
                moveTo(54f, 44f)
                lineTo(146f, 44f)
                cubicTo(151f, 44f, 154f, 47f, 154f, 52f)
                lineTo(154f, 111f)
                cubicTo(154f, 115f, 151f, 118f, 147f, 118f)
                lineTo(53f, 118f)
                cubicTo(49f, 118f, 46f, 115f, 46f, 111f)
                lineTo(46f, 52f)
                cubicTo(46f, 47f, 49f, 44f, 54f, 44f)
                close()
            }
            drawEditorialFill(board, p.cream, outline, 1.4f)
            // Coloured header band.
            val header = Path().apply {
                moveTo(54f, 44f)
                lineTo(146f, 44f)
                cubicTo(151f, 44f, 154f, 47f, 154f, 52f)
                lineTo(154f, 63f)
                lineTo(46f, 63f)
                lineTo(46f, 52f)
                cubicTo(46f, 47f, 49f, 44f, 54f, 44f)
                close()
            }
            drawEditorialFill(header, p.sage, p.ink.copy(alpha = 0.4f), 1.05f)
            // Little sun on the header.
            drawCircle(p.yellow, 4.0f, Offset(132f, 54f))
            // Binding rings.
            for (x in listOf(78f, 122f)) {
                drawLine(p.ink.copy(alpha = 0.7f), Offset(x, 34f), Offset(x, 47f), 1.8f, StrokeCap.Round)
                drawCircle(p.cream, 2.4f, Offset(x, 33f))
                drawCircle(p.ink.copy(alpha = 0.7f), 2.4f, Offset(x, 33f), style = Stroke(1.1f))
            }
            // Date dots.
            for (row in 0..2) {
                for (col in 0..3) {
                    val x = 68f + col * 21f
                    val y = 81f + row * 13.5f
                    if (!(row == 0 && col == 3)) {
                        drawCircle(p.ink.copy(alpha = 0.34f), 2.0f, Offset(x, y))
                    }
                }
            }
            // Highlighted date.
            drawCircle(p.coral, 7.0f, Offset(131f, 81f))
            drawCircle(p.cream, 1.9f, Offset(131f, 81f))
            // Dotted plan path toward the highlighted day.
            for ((x, y) in listOf(
                68f to 108f,
                77f to 104f,
                86f to 99f,
                96f to 96f,
                106f to 93f,
                115f to 88f,
            )) {
                drawCircle(p.yellow, 1.9f, Offset(x, y))
            }
            // Index tab on the right edge.
            val tab = Path().apply {
                moveTo(152f, 78f)
                lineTo(164f, 78f)
                cubicTo(166f, 78f, 167f, 80f, 167f, 82f)
                lineTo(167f, 96f)
                cubicTo(167f, 98f, 166f, 100f, 164f, 100f)
                lineTo(152f, 100f)
                close()
            }
            drawEditorialFill(tab, p.coral, p.ink.copy(alpha = 0.55f), 1.0f)

            // Quiet dots and a tiny fallen leaf.
            val leaf = Path().apply {
                moveTo(72f, 131f)
                cubicTo(78f, 128f, 85f, 129f, 88f, 132f)
                cubicTo(82f, 135f, 76f, 135f, 72f, 131f)
                close()
            }
            drawPath(leaf, p.sage)
            drawCircle(p.coral, 2.4f, Offset(40f, 66f))
            drawCircle(p.yellow, 2.0f, Offset(170f, 70f))
            drawCircle(p.coral.copy(alpha = 0.8f), 1.7f, Offset(172f, 110f))
            drawCircle(p.sage, 1.8f, Offset(25f, 78f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.5f, Offset(116f, 28f))
        }
    }
}

/** A stack of project folders with papers peeking out. */
@Composable
fun BrowseIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(200.dp, 150.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            val soft = p.ink.copy(alpha = 0.35f)
            drawOval(p.shadow, Offset(40f, 128f), Size(122f, 9f))

            // Sprig behind the folders.
            val leafLeft = Path().apply {
                moveTo(42f, 126f)
                cubicTo(29f, 120f, 21f, 107f, 24f, 88f)
                cubicTo(38f, 94f, 46f, 108f, 48f, 124f)
                close()
            }
            drawPath(leafLeft, p.sagePale)
            val leafDark = Path().apply {
                moveTo(36f, 126f)
                cubicTo(27f, 118f, 21f, 108f, 21f, 98f)
                cubicTo(32f, 102f, 39f, 112f, 42f, 124f)
                close()
            }
            drawPath(leafDark, p.leaf)
            drawEditorialLine(
                Path().apply {
                    moveTo(37f, 124f)
                    cubicTo(32f, 116f, 28f, 109f, 25f, 102f)
                },
                p.ink.copy(alpha = 0.3f),
                0.85f,
            )

            // Paper sheets peeking out at the top.
            val backSheet = Path().apply {
                moveTo(80f, 90f)
                lineTo(86f, 50f)
                cubicTo(87f, 47f, 89f, 46f, 92f, 46f)
                lineTo(130f, 51f)
                cubicTo(133f, 52f, 134f, 54f, 133f, 57f)
                lineTo(128f, 92f)
                close()
            }
            drawEditorialFill(backSheet, p.cream, outline, 1.2f)
            drawEditorialLine(
                Path().apply {
                    moveTo(95f, 58f)
                    lineTo(124f, 62f)
                },
                p.ink.copy(alpha = 0.34f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(93f, 66f)
                    lineTo(120f, 70f)
                },
                p.ink.copy(alpha = 0.3f),
                0.9f,
            )
            val frontSheet = Path().apply {
                moveTo(64f, 94f)
                lineTo(68f, 60f)
                cubicTo(69f, 57f, 71f, 56f, 74f, 56f)
                lineTo(108f, 58f)
                cubicTo(111f, 59f, 112f, 61f, 111f, 64f)
                lineTo(108f, 94f)
                close()
            }
            drawEditorialFill(frontSheet, p.sagePale, outline, 1.2f)
            drawEditorialLine(
                Path().apply {
                    moveTo(77f, 67f)
                    lineTo(102f, 68f)
                },
                p.ink.copy(alpha = 0.3f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(76f, 75f)
                    lineTo(98f, 76f)
                },
                p.ink.copy(alpha = 0.26f),
                0.9f,
            )

            // Coral folder tab behind the main folder.
            val tab = Path().apply {
                moveTo(136f, 76f)
                lineTo(158f, 80f)
                cubicTo(161f, 81f, 162f, 83f, 162f, 86f)
                lineTo(160f, 96f)
                lineTo(134f, 92f)
                close()
            }
            drawEditorialFill(tab, p.coral, p.ink.copy(alpha = 0.5f), 1.0f)

            // Main folder.
            val folder = Path().apply {
                moveTo(42f, 94f)
                cubicTo(42f, 90f, 45f, 87f, 49f, 87f)
                lineTo(80f, 87f)
                cubicTo(84f, 87f, 87f, 89f, 89f, 93f)
                lineTo(96f, 96f)
                lineTo(153f, 96f)
                cubicTo(157f, 96f, 160f, 99f, 160f, 103f)
                lineTo(160f, 122f)
                cubicTo(160f, 126f, 157f, 128f, 153f, 128f)
                lineTo(49f, 128f)
                cubicTo(45f, 128f, 42f, 126f, 42f, 122f)
                close()
            }
            drawEditorialFill(folder, p.leaf, outline, 1.4f)
            // Front label.
            val label = Path().apply {
                moveTo(76f, 104f)
                lineTo(126f, 104f)
                cubicTo(129f, 104f, 131f, 106f, 131f, 109f)
                lineTo(131f, 117f)
                cubicTo(131f, 120f, 129f, 122f, 126f, 122f)
                lineTo(76f, 122f)
                cubicTo(73f, 122f, 71f, 120f, 71f, 117f)
                lineTo(71f, 109f)
                cubicTo(71f, 106f, 73f, 104f, 76f, 104f)
                close()
            }
            drawEditorialFill(label, p.cream, p.ink.copy(alpha = 0.4f), 0.9f)
            drawEditorialLine(
                Path().apply {
                    moveTo(82f, 110f)
                    lineTo(118f, 110f)
                },
                p.ink.copy(alpha = 0.32f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(82f, 116f)
                    lineTo(108f, 116f)
                },
                p.ink.copy(alpha = 0.26f),
                0.9f,
            )
            // Little coral closure on the folder.
            drawCircle(p.coral, 3.2f, Offset(146f, 112f))

            // Dots.
            drawCircle(p.yellow, 2.4f, Offset(40f, 62f))
            drawCircle(p.coral, 2.6f, Offset(166f, 58f))
            drawCircle(p.yellow.copy(alpha = 0.85f), 1.8f, Offset(172f, 78f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.8f, Offset(24f, 70f))
            drawCircle(p.sage, 2.0f, Offset(174f, 120f))
        }
    }
}

/** An envelope holding a photo card with a coral paperclip. */
@Composable
fun AttachmentsIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(44f, 128f), Size(112f, 8f))

            // Open envelope back.
            val envelopeBack = Path().apply {
                moveTo(42f, 74f)
                cubicTo(42f, 70f, 45f, 67f, 49f, 67f)
                lineTo(151f, 67f)
                cubicTo(155f, 67f, 158f, 70f, 158f, 74f)
                lineTo(158f, 114f)
                cubicTo(158f, 120f, 153f, 124f, 147f, 124f)
                lineTo(53f, 124f)
                cubicTo(47f, 124f, 42f, 120f, 42f, 114f)
                close()
            }
            drawEditorialFill(envelopeBack, p.sagePale, outline, 1.35f)

            // Photo card tucked inside.
            val card = Path().apply {
                moveTo(66f, 88f)
                lineTo(66f, 44f)
                cubicTo(66f, 40f, 69f, 37f, 73f, 37f)
                lineTo(127f, 37f)
                cubicTo(131f, 37f, 134f, 40f, 134f, 44f)
                lineTo(134f, 88f)
                close()
            }
            drawEditorialFill(card, p.cream, outline, 1.3f)
            // Small landscape photo on the card.
            val photo = Path().apply {
                moveTo(77f, 72f)
                lineTo(77f, 49f)
                cubicTo(77f, 46f, 79f, 44f, 82f, 44f)
                lineTo(118f, 44f)
                cubicTo(121f, 44f, 123f, 46f, 123f, 49f)
                lineTo(123f, 72f)
                close()
            }
            drawEditorialFill(photo, p.sagePale, p.ink.copy(alpha = 0.4f), 0.9f)
            drawCircle(p.yellow, 5.2f, Offset(111f, 53f))
            val hill = Path().apply {
                moveTo(79f, 71f)
                cubicTo(88f, 61f, 96f, 63f, 102f, 68f)
                cubicTo(108f, 63f, 114f, 64f, 121f, 70f)
                lineTo(121f, 72f)
                lineTo(79f, 72f)
                close()
            }
            drawPath(hill, p.leaf)
            drawEditorialLine(
                Path().apply {
                    moveTo(80f, 80f)
                    lineTo(112f, 80f)
                },
                p.ink.copy(alpha = 0.3f),
                0.9f,
            )

            // Envelope front pocket.
            val front = Path().apply {
                moveTo(42f, 84f)
                lineTo(100f, 108f)
                lineTo(158f, 84f)
                lineTo(158f, 114f)
                cubicTo(158f, 120f, 153f, 124f, 147f, 124f)
                lineTo(53f, 124f)
                cubicTo(47f, 124f, 42f, 120f, 42f, 114f)
                close()
            }
            drawEditorialFill(front, p.cream, outline, 1.35f)
            drawEditorialLine(
                Path().apply {
                    moveTo(52f, 114f)
                    lineTo(84f, 101f)
                },
                p.ink.copy(alpha = 0.22f),
                0.85f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(148f, 114f)
                    lineTo(116f, 101f)
                },
                p.ink.copy(alpha = 0.22f),
                0.85f,
            )

            // Coral paperclip holding the card to the envelope.
            val clip = Path().apply {
                moveTo(130f, 76f)
                lineTo(130f, 44f)
                cubicTo(130f, 30f, 148f, 30f, 148f, 44f)
                lineTo(148f, 68f)
                cubicTo(148f, 76f, 138f, 76f, 138f, 68f)
                lineTo(138f, 48f)
            }
            drawEditorialLine(clip, p.coral, 2.3f)
            drawEditorialLine(
                Path().apply {
                    moveTo(134f, 74f)
                    lineTo(134f, 46f)
                    cubicTo(134f, 37f, 144f, 37f, 144f, 46f)
                },
                p.ink.copy(alpha = 0.24f),
                0.8f,
            )

            // Dots.
            drawCircle(p.yellow, 2.4f, Offset(38f, 56f))
            drawCircle(p.coral, 2.4f, Offset(160f, 56f))
            drawCircle(p.sage, 2.0f, Offset(172f, 102f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.7f, Offset(28f, 100f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.7f, Offset(32f, 76f))
        }
    }
}

/** Two paper tags with coral string. */
@Composable
fun TagsIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            // Back string loop.
            val stringBack = Path().apply {
                moveTo(72f, 62f)
                cubicTo(58f, 42f, 38f, 48f, 38f, 66f)
                cubicTo(38f, 78f, 50f, 82f, 60f, 75f)
            }
            drawEditorialLine(stringBack, p.coral, 1.6f)

            // Back sage tag.
            val backTag = Path().apply {
                moveTo(48f, 62f)
                lineTo(82f, 34f)
                lineTo(146f, 34f)
                cubicTo(151f, 34f, 155f, 38f, 155f, 43f)
                lineTo(155f, 83f)
                cubicTo(155f, 88f, 151f, 92f, 146f, 92f)
                lineTo(82f, 92f)
                close()
            }
            drawEditorialFill(backTag, p.sage, outline, 1.35f)
            drawCircle(p.cream, 4.2f, Offset(78f, 62f))
            drawCircle(outline, 4.2f, Offset(78f, 62f), style = Stroke(1.1f))
            drawEditorialLine(
                Path().apply {
                    moveTo(100f, 50f)
                    lineTo(136f, 50f)
                },
                p.ink.copy(alpha = 0.32f),
                1.0f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(100f, 61f)
                    lineTo(126f, 61f)
                },
                p.ink.copy(alpha = 0.28f),
                1.0f,
            )

            // Front cream tag.
            val stringFront = Path().apply {
                moveTo(68f, 100f)
                cubicTo(55f, 112f, 42f, 104f, 40f, 94f)
            }
            drawEditorialLine(stringFront, p.coral, 1.6f)
            val frontTag = Path().apply {
                moveTo(50f, 92f)
                lineTo(80f, 66f)
                lineTo(140f, 66f)
                cubicTo(145f, 66f, 149f, 70f, 149f, 75f)
                lineTo(149f, 110f)
                cubicTo(149f, 115f, 145f, 119f, 140f, 119f)
                lineTo(80f, 119f)
                close()
            }
            drawEditorialFill(frontTag, p.cream, outline, 1.35f)
            drawCircle(p.sagePale, 4.0f, Offset(77f, 92f))
            drawCircle(outline, 4.0f, Offset(77f, 92f), style = Stroke(1.1f))
            // Tag writing.
            drawCircle(p.yellow, 3.0f, Offset(104f, 86f))
            drawEditorialLine(
                Path().apply {
                    moveTo(113f, 86f)
                    lineTo(134f, 86f)
                },
                p.ink.copy(alpha = 0.34f),
                1.0f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(98f, 99f)
                    lineTo(130f, 99f)
                },
                p.ink.copy(alpha = 0.28f),
                0.95f,
            )

            // Dots.
            drawCircle(p.coral, 2.4f, Offset(166f, 52f))
            drawCircle(p.yellow, 2.2f, Offset(28f, 112f))
            drawCircle(p.sage, 2.0f, Offset(162f, 112f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.7f, Offset(30f, 40f))
        }
    }
}

/** Folded map with a coral location pin. */
@Composable
fun NearbyIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(36f, 122f), Size(128f, 8f))

            // Folded map panels.
            val left = Path().apply {
                moveTo(38f, 50f)
                lineTo(78f, 42f)
                lineTo(78f, 112f)
                lineTo(38f, 120f)
                close()
            }
            val middle = Path().apply {
                moveTo(78f, 42f)
                lineTo(122f, 50f)
                lineTo(122f, 120f)
                lineTo(78f, 112f)
                close()
            }
            val right = Path().apply {
                moveTo(122f, 50f)
                lineTo(160f, 42f)
                lineTo(160f, 112f)
                lineTo(122f, 120f)
                close()
            }
            drawEditorialFill(left, p.cream, outline, 1.35f)
            drawEditorialFill(middle, p.sagePale, outline, 1.35f)
            drawEditorialFill(right, p.cream, outline, 1.35f)
            drawEditorialLine(
                Path().apply {
                    moveTo(78f, 44f)
                    lineTo(78f, 111f)
                },
                p.ink.copy(alpha = 0.25f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(122f, 52f)
                    lineTo(122f, 118f)
                },
                p.ink.copy(alpha = 0.25f),
                0.9f,
            )
            // Little contour lines on the map.
            drawEditorialLine(
                Path().apply {
                    moveTo(46f, 76f)
                    cubicTo(54f, 68f, 62f, 72f, 78f, 66f)
                    cubicTo(92f, 61f, 106f, 66f, 122f, 60f)
                    cubicTo(134f, 56f, 144f, 60f, 153f, 57f)
                },
                p.ink.copy(alpha = 0.22f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(46f, 98f)
                    cubicTo(58f, 92f, 68f, 96f, 82f, 90f)
                    cubicTo(96f, 84f, 106f, 90f, 122f, 84f)
                    cubicTo(132f, 81f, 142f, 84f, 152f, 82f)
                },
                p.ink.copy(alpha = 0.2f),
                0.9f,
            )
            // Dotted route.
            for ((x, y) in listOf(
                48f to 108f,
                58f to 101f,
                69f to 96f,
                81f to 92f,
                94f to 88f,
                106f to 82f,
                116f to 78f,
            )) {
                drawCircle(p.yellow, 1.9f, Offset(x, y))
            }
            // Coral location pin.
            val pin = Path().apply {
                moveTo(134f, 88f)
                cubicTo(128f, 78f, 120f, 70f, 120f, 59f)
                cubicTo(120f, 50f, 126f, 44f, 135f, 44f)
                cubicTo(144f, 44f, 150f, 50f, 150f, 59f)
                cubicTo(150f, 70f, 141f, 78f, 134f, 88f)
                close()
            }
            drawEditorialFill(pin, p.coral, p.ink.copy(alpha = 0.65f), 1.25f)
            drawCircle(p.cream, 4.6f, Offset(135f, 59f))

            // Dots.
            drawCircle(p.yellow, 2.4f, Offset(28f, 66f))
            drawCircle(p.coral, 2.4f, Offset(170f, 74f))
            drawCircle(p.sage, 2.0f, Offset(164f, 104f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.8f, Offset(28f, 100f))
        }
    }
}

/** Hourglass for periodic review. */
@Composable
fun ReviewIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(60f, 130f), Size(80f, 8f))

            // Hourglass caps.
            val topCap = Path().apply {
                moveTo(66f, 32f)
                lineTo(134f, 32f)
                cubicTo(138f, 32f, 140f, 35f, 140f, 38f)
                lineTo(140f, 41f)
                cubicTo(140f, 44f, 138f, 46f, 134f, 46f)
                lineTo(66f, 46f)
                cubicTo(62f, 46f, 60f, 44f, 60f, 41f)
                lineTo(60f, 38f)
                cubicTo(60f, 35f, 62f, 32f, 66f, 32f)
                close()
            }
            val bottomCap = Path().apply {
                moveTo(66f, 108f)
                lineTo(134f, 108f)
                cubicTo(138f, 108f, 140f, 110f, 140f, 113f)
                lineTo(140f, 117f)
                cubicTo(140f, 120f, 138f, 123f, 134f, 123f)
                lineTo(66f, 123f)
                cubicTo(62f, 123f, 60f, 120f, 60f, 117f)
                lineTo(60f, 113f)
                cubicTo(60f, 110f, 62f, 108f, 66f, 108f)
                close()
            }
            drawEditorialFill(topCap, p.coral, p.ink.copy(alpha = 0.65f), 1.1f)
            drawEditorialFill(bottomCap, p.coral, p.ink.copy(alpha = 0.65f), 1.1f)

            // Glass bulbs.
            val topGlass = Path().apply {
                moveTo(72f, 46f)
                lineTo(128f, 46f)
                cubicTo(126f, 60f, 112f, 70f, 102f, 77f)
                lineTo(100f, 80f)
                lineTo(98f, 77f)
                cubicTo(88f, 70f, 74f, 60f, 72f, 46f)
                close()
            }
            val bottomGlass = Path().apply {
                moveTo(72f, 108f)
                cubicTo(74f, 94f, 88f, 84f, 98f, 83f)
                lineTo(100f, 80f)
                lineTo(102f, 83f)
                cubicTo(112f, 84f, 126f, 94f, 128f, 108f)
                close()
            }
            drawEditorialFill(bottomGlass, p.sagePale, outline, 1.25f)
            drawEditorialFill(topGlass, p.sagePale, outline, 1.25f)
            // Sand.
            val topSand = Path().apply {
                moveTo(81f, 64f)
                lineTo(119f, 64f)
                cubicTo(115f, 71f, 106f, 75f, 100f, 80f)
                cubicTo(94f, 75f, 85f, 71f, 81f, 64f)
                close()
            }
            drawPath(topSand, p.yellow)
            val bottomSand = Path().apply {
                moveTo(76f, 106f)
                cubicTo(84f, 98f, 92f, 92f, 100f, 90f)
                cubicTo(108f, 92f, 116f, 98f, 124f, 106f)
                close()
            }
            drawPath(bottomSand, p.yellow)
            drawLine(p.yellow, Offset(100f, 80f), Offset(100f, 92f), 1.4f, StrokeCap.Round)
            drawCircle(p.yellow, 1.5f, Offset(100f, 87f))
            // Glass highlight.
            drawEditorialLine(
                Path().apply {
                    moveTo(80f, 51f)
                    cubicTo(82f, 57f, 86f, 62f, 91f, 66f)
                },
                p.cream.copy(alpha = 0.7f),
                1.4f,
            )

            // Sprig beside the glass.
            val leaf = Path().apply {
                moveTo(46f, 122f)
                cubicTo(34f, 116f, 28f, 102f, 33f, 86f)
                cubicTo(46f, 94f, 52f, 108f, 52f, 122f)
                close()
            }
            drawPath(leaf, p.sage)
            drawEditorialLine(
                Path().apply {
                    moveTo(46f, 120f)
                    cubicTo(41f, 110f, 37f, 101f, 35f, 92f)
                },
                p.ink.copy(alpha = 0.28f),
                0.85f,
            )

            // Dots.
            drawCircle(p.yellow, 2.4f, Offset(142f, 56f))
            drawCircle(p.coral, 2.4f, Offset(152f, 78f))
            drawCircle(p.sage, 2.0f, Offset(30f, 64f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.7f, Offset(146f, 102f))
        }
    }
}

/** Lidded waste bin with tucked paper for Trash. */
@Composable
fun TrashIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(46f, 119f), Size(108f, 9f))

            // Paper tucked under the lid.
            val paper = Path().apply {
                moveTo(88f, 42f)
                lineTo(114f, 36f)
                lineTo(126f, 60f)
                lineTo(96f, 66f)
                close()
            }
            drawEditorialFill(paper, p.cream, outline, 1.2f)
            drawEditorialLine(
                Path().apply {
                    moveTo(97f, 47f)
                    lineTo(115f, 43f)
                },
                p.ink.copy(alpha = 0.3f),
                0.9f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(100f, 54f)
                    lineTo(112f, 51f)
                },
                p.ink.copy(alpha = 0.24f),
                0.85f,
            )

            // Bin body.
            val body = Path().apply {
                moveTo(58f, 62f)
                lineTo(150f, 62f)
                lineTo(141f, 108f)
                cubicTo(140f, 113f, 136f, 116f, 131f, 116f)
                lineTo(77f, 116f)
                cubicTo(72f, 116f, 68f, 113f, 67f, 108f)
                close()
            }
            drawEditorialFill(body, p.sagePale, outline, 1.4f)
            // Vertical ribs.
            for (x in listOf(86f, 104f, 122f)) {
                drawEditorialLine(
                    Path().apply {
                        moveTo(x, 76f)
                        lineTo(x - 1.5f, 104f)
                    },
                    p.ink.copy(alpha = 0.24f),
                    0.9f,
                )
            }
            // Lid.
            val lid = Path().apply {
                moveTo(52f, 52f)
                lineTo(156f, 52f)
                lineTo(152f, 65f)
                lineTo(56f, 65f)
                close()
            }
            drawEditorialFill(lid, p.sage, outline, 1.3f)
            // Lid handle.
            val handle = Path().apply {
                moveTo(88f, 44f)
                lineTo(120f, 44f)
                cubicTo(123f, 44f, 125f, 46f, 125f, 50f)
                lineTo(83f, 50f)
                cubicTo(83f, 46f, 85f, 44f, 88f, 44f)
                close()
            }
            drawEditorialFill(handle, p.cream, outline, 1.15f)
            // Small coral tag and dots.
            drawCircle(p.coral, 3.2f, Offset(145f, 86f))
            drawCircle(p.yellow, 2.4f, Offset(36f, 68f))
            drawCircle(p.coral, 2.2f, Offset(164f, 78f))
            drawCircle(p.sage, 2.0f, Offset(32f, 102f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.8f, Offset(164f, 104f))
        }
    }
}

/** Lidded storage box for Archive. */
@Composable
fun ArchiveIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(38f, 120f), Size(124f, 9f))

            // Small leaf behind the box.
            val leaf = Path().apply {
                moveTo(56f, 118f)
                cubicTo(41f, 114f, 30f, 102f, 31f, 84f)
                cubicTo(46f, 90f, 56f, 102f, 60f, 114f)
                close()
            }
            drawPath(leaf, p.sagePale)
            drawEditorialLine(
                Path().apply {
                    moveTo(55f, 116f)
                    cubicTo(48f, 108f, 42f, 100f, 36f, 90f)
                },
                p.ink.copy(alpha = 0.28f),
                0.85f,
            )

            // Box body.
            val body = Path().apply {
                moveTo(46f, 70f)
                lineTo(154f, 70f)
                lineTo(146f, 111f)
                cubicTo(145f, 116f, 141f, 120f, 136f, 120f)
                lineTo(64f, 120f)
                cubicTo(59f, 120f, 55f, 116f, 54f, 111f)
                close()
            }
            drawEditorialFill(body, p.cream, outline, 1.4f)
            // Lid.
            val lid = Path().apply {
                moveTo(40f, 58f)
                lineTo(160f, 58f)
                lineTo(158f, 74f)
                lineTo(42f, 74f)
                close()
            }
            drawEditorialFill(lid, p.sage, outline, 1.35f)
            // Lid handle.
            val handle = Path().apply {
                moveTo(84f, 50f)
                lineTo(116f, 50f)
                cubicTo(120f, 50f, 122f, 52f, 122f, 56f)
                lineTo(122f, 58f)
                lineTo(78f, 58f)
                lineTo(78f, 56f)
                cubicTo(78f, 52f, 80f, 50f, 84f, 50f)
                close()
            }
            drawEditorialFill(handle, p.sagePale, outline, 1.1f)
            // Front label.
            val label = Path().apply {
                moveTo(70f, 84f)
                lineTo(120f, 84f)
                cubicTo(123f, 84f, 125f, 86f, 125f, 89f)
                lineTo(125f, 104f)
                cubicTo(125f, 107f, 123f, 109f, 120f, 109f)
                lineTo(70f, 109f)
                cubicTo(67f, 109f, 65f, 107f, 65f, 104f)
                lineTo(65f, 89f)
                cubicTo(65f, 86f, 67f, 84f, 70f, 84f)
                close()
            }
            drawEditorialFill(label, p.sagePale, p.ink.copy(alpha = 0.4f), 0.9f)
            drawEditorialLine(
                Path().apply {
                    moveTo(76f, 93f)
                    lineTo(112f, 93f)
                },
                p.ink.copy(alpha = 0.32f),
                0.95f,
            )
            drawEditorialLine(
                Path().apply {
                    moveTo(76f, 100f)
                    lineTo(100f, 100f)
                },
                p.ink.copy(alpha = 0.26f),
                0.9f,
            )
            // Coral seal dot.
            drawCircle(p.coral, 3.6f, Offset(140f, 96f))

            // Dots.
            drawCircle(p.yellow, 2.4f, Offset(38f, 62f))
            drawCircle(p.coral, 2.4f, Offset(166f, 74f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.8f, Offset(164f, 104f))
            drawCircle(p.sage, 2.0f, Offset(28f, 108f))
        }
    }
}

/** Finished papers with a hand-stamped check. */
@Composable
fun CompletedIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(44f, 124f), Size(116f, 8f))

            // Back sheet.
            val backSheet = Path().apply {
                moveTo(64f, 34f)
                lineTo(142f, 28f)
                lineTo(154f, 108f)
                lineTo(76f, 116f)
                close()
            }
            drawEditorialFill(backSheet, p.sagePale, outline, 1.25f)
            // Front sheet.
            val frontSheet = Path().apply {
                moveTo(54f, 42f)
                lineTo(132f, 36f)
                lineTo(144f, 116f)
                lineTo(66f, 122f)
                close()
            }
            drawEditorialFill(frontSheet, p.cream, outline, 1.4f)
            // Ruled checklist lines.
            for ((i, y) in listOf(58f, 72f, 86f).withIndex()) {
                drawEditorialLine(
                    Path().apply {
                        moveTo(70f, y)
                        lineTo(if (i == 2) 108f else 122f - i * 5f, y - 2f)
                    },
                    p.ink.copy(alpha = 0.3f),
                    0.95f,
                )
                drawCircle(p.sage, 2.2f, Offset(63f, y - 0.5f))
            }
            // Coral stamp ring.
            drawCircle(p.coral, 22f, Offset(122f, 82f), style = Stroke(2.3f))
            drawCircle(p.coral.copy(alpha = 0.35f), 17.5f, Offset(122f, 82f), style = Stroke(0.9f))
            // Bold stamped check.
            val check = Path().apply {
                moveTo(111f, 82f)
                lineTo(119f, 90f)
                cubicTo(125f, 82f, 132f, 74f, 138f, 68f)
            }
            drawEditorialLine(check, p.coral, 3.2f)
            // Tiny stamp stars.
            drawCircle(p.yellow, 2.4f, Offset(148f, 48f))
            drawCircle(p.coral.copy(alpha = 0.85f), 2.0f, Offset(154f, 62f))
            drawCircle(p.yellow, 2.2f, Offset(38f, 78f))
            drawCircle(p.sage, 2.0f, Offset(42f, 100f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.8f, Offset(28f, 56f))
        }
    }
}

/** A coral pennant flag planted on a calm little hill. */
@Composable
fun FlaggedIllustration(modifier: Modifier = Modifier) {
    val dark = flow.background.luminance() < 0.45f
    val p = remember(dark) { editorialPalette(dark) }
    Canvas(modifier.size(168.dp, 126.dp)) {
        scaleEditorial {
            val outline = p.ink.copy(alpha = if (dark) 0.72f else 0.62f)
            drawOval(p.shadow, Offset(48f, 123f), Size(104f, 8f))

            // Soft hill mound.
            val hillBack = Path().apply {
                moveTo(38f, 120f)
                cubicTo(54f, 104f, 78f, 98f, 100f, 98f)
                cubicTo(124f, 98f, 148f, 105f, 164f, 120f)
                cubicTo(144f, 125f, 120f, 126f, 100f, 126f)
                cubicTo(76f, 126f, 54f, 125f, 38f, 120f)
                close()
            }
            drawEditorialFill(hillBack, p.sagePale, outline, 1.3f)
            val hillFront = Path().apply {
                moveTo(50f, 123f)
                cubicTo(64f, 113f, 82f, 109f, 100f, 109f)
                cubicTo(120f, 109f, 138f, 113f, 152f, 123f)
                cubicTo(134f, 127f, 112f, 128f, 100f, 128f)
                cubicTo(82f, 128f, 64f, 127f, 50f, 123f)
                close()
            }
            drawPath(hillFront, p.sage)
            // Grass blades on the mound.
            for ((x, h) in listOf(72f to 7f, 79f to 10f, 125f to 8f, 133f to 6f)) {
                drawEditorialLine(
                    Path().apply {
                        moveTo(x, 113f)
                        cubicTo(x - 2f, 113f - h * 0.5f, x + 1f, 113f - h, x + 3f, 113f - h)
                    },
                    p.leaf,
                    1.2f,
                )
            }

            // Flag pole and finial.
            drawLine(p.ink.copy(alpha = 0.8f), Offset(96f, 111f), Offset(96f, 34f), 2.2f, StrokeCap.Round)
            drawCircle(p.yellow, 3.4f, Offset(96f, 31f))
            drawCircle(p.ink.copy(alpha = 0.35f), 3.4f, Offset(96f, 31f), style = Stroke(0.8f))

            // Waving coral pennant.
            val flag = Path().apply {
                moveTo(99f, 39f)
                cubicTo(113f, 45f, 126f, 33f, 149f, 39f)
                lineTo(140f, 53f)
                lineTo(149f, 67f)
                cubicTo(126f, 61f, 113f, 73f, 99f, 67f)
                close()
            }
            drawEditorialFill(flag, p.coral, p.ink.copy(alpha = 0.65f), 1.3f)
            drawEditorialLine(
                Path().apply {
                    moveTo(105f, 45f)
                    cubicTo(115f, 47f, 123f, 41f, 138f, 43f)
                },
                p.ink.copy(alpha = 0.22f),
                0.9f,
            )
            drawCircle(p.yellow, 3.1f, Offset(121f, 54f))
            drawCircle(p.cream, 1.2f, Offset(121f, 54f))

            // Small leaf sprig beside the pole.
            val leafLeft = Path().apply {
                moveTo(90f, 110f)
                cubicTo(79f, 105f, 70f, 96f, 67f, 84f)
                cubicTo(80f, 87f, 89f, 96f, 93f, 108f)
                close()
            }
            drawPath(leafLeft, p.leaf)
            drawEditorialLine(
                Path().apply {
                    moveTo(90f, 108f)
                    cubicTo(82f, 101f, 75f, 94f, 71f, 88f)
                },
                p.ink.copy(alpha = 0.28f),
                0.85f,
            )
            val leafRight = Path().apply {
                moveTo(102f, 110f)
                cubicTo(111f, 106f, 118f, 100f, 122f, 92f)
                cubicTo(111f, 93f, 103f, 99f, 99f, 108f)
                close()
            }
            drawPath(leafRight, p.sage)

            // Dots.
            drawCircle(p.yellow, 2.4f, Offset(54f, 58f))
            drawCircle(p.coral, 2.4f, Offset(152f, 90f))
            drawCircle(p.sage, 2.0f, Offset(44f, 90f))
            drawCircle(p.yellow.copy(alpha = 0.8f), 1.7f, Offset(160f, 52f))
            drawCircle(p.coral.copy(alpha = 0.75f), 1.6f, Offset(162f, 72f))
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
