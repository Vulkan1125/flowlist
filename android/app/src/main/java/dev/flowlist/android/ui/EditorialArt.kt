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

            // Arched window with morning sun (or a crescent moon at night).
            val window = Path().apply {
                moveTo(60f, 94f)
                lineTo(60f, 46f)
                cubicTo(60f, 25f, 76f, 13f, 100f, 13f)
                cubicTo(124f, 13f, 140f, 25f, 140f, 46f)
                lineTo(140f, 94f)
                close()
            }
            drawEditorialFill(window, p.cream, outline, 1.35f)
            // Subtle inner arch line for depth.
            drawEditorialLine(
                Path().apply {
                    moveTo(64f, 92f)
                    lineTo(64f, 47f)
                    cubicTo(64f, 29f, 78f, 18f, 100f, 18f)
                    cubicTo(122f, 18f, 136f, 29f, 136f, 47f)
                    lineTo(136f, 92f)
                },
                p.ink.copy(alpha = 0.16f),
                0.9f,
            )
            if (dark) {
                // Crescent moon carved from the window sky.
                drawCircle(p.yellow, 12.5f, Offset(109f, 38f))
                drawCircle(p.cream, 11f, Offset(103.5f, 33f))
                // Little stars.
                drawCircle(p.yellow, 1.25f, Offset(78f, 31f))
                drawCircle(p.yellow, 1.0f, Offset(88f, 23f))
                drawCircle(p.yellow, 1.45f, Offset(127f, 28f))
                drawCircle(p.yellow.copy(alpha = 0.75f), 0.9f, Offset(83f, 40f))
                drawEditorialLine(
                    Path().apply {
                        moveTo(120f, 42f)
                        lineTo(124f, 42f)
                    },
                    p.yellow.copy(alpha = 0.8f),
                    0.9f,
                )
                drawEditorialLine(
                    Path().apply {
                        moveTo(122f, 40f)
                        lineTo(122f, 44f)
                    },
                    p.yellow.copy(alpha = 0.8f),
                    0.9f,
                )
            } else {
                // Warm morning sun with a couple of tiny rays.
                drawCircle(p.yellow, 13f, Offset(107f, 38f))
                drawEditorialLine(
                    Path().apply {
                        moveTo(88f, 26f)
                        lineTo(85f, 22f)
                    },
                    p.yellow,
                    1.2f,
                )
                drawEditorialLine(
                    Path().apply {
                        moveTo(119f, 21f)
                        lineTo(121f, 17f)
                    },
                    p.yellow,
                    1.2f,
                )
                drawEditorialLine(
                    Path().apply {
                        moveTo(126f, 33f)
                        lineTo(130f, 31f)
                    },
                    p.yellow,
                    1.2f,
                )
                // Two tiny birds in the distance.
                val bird1 = Path().apply {
                    moveTo(73f, 30f)
                    cubicTo(75f, 27.5f, 77f, 27.5f, 78.5f, 30f)
                    cubicTo(80f, 27.5f, 82f, 27.5f, 84f, 30f)
                }
                val bird2 = Path().apply {
                    moveTo(83f, 23f)
                    cubicTo(84.5f, 21f, 86f, 21f, 87f, 23f)
                    cubicTo(88f, 21f, 89.5f, 21f, 91f, 23f)
                }
                drawEditorialLine(bird1, p.ink.copy(alpha = 0.42f), 0.85f)
                drawEditorialLine(bird2, p.ink.copy(alpha = 0.34f), 0.8f)
            }
            // Soft cloud.
            val cloud = Path().apply {
                moveTo(70f, 50f)
                cubicTo(68f, 44f, 76f, 41f, 81f, 45f)
                cubicTo(84f, 38f, 96f, 40f, 97f, 47f)
                cubicTo(104f, 46f, 107f, 53f, 101f, 55f)
                lineTo(73f, 55f)
                cubicTo(69f, 55f, 68f, 52f, 70f, 50f)
                close()
            }
            drawPath(cloud, p.sagePale)
            // Window mullions and latch.
            drawLine(softLine, Offset(100f, 13f), Offset(100f, 94f), 1.1f, StrokeCap.Round)
            drawLine(softLine, Offset(60f, 57f), Offset(140f, 57f), 1.1f, StrokeCap.Round)
            drawCircle(p.ink.copy(alpha = 0.35f), 1.4f, Offset(100f, 57f))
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

            // Yellow pencil resting across the desk.
            val pencil = Path().apply {
                moveTo(142f, 125f)
                lineTo(166f, 118f)
                lineTo(167f, 121f)
                lineTo(143f, 128f)
                close()
            }
            drawEditorialFill(pencil, p.yellow, p.ink.copy(alpha = 0.55f), 1.0f)
            // Eraser and ferrule at the left end.
            val eraser = Path().apply {
                moveTo(138f, 126f)
                lineTo(142f, 125f)
                lineTo(143f, 128f)
                lineTo(139f, 129f)
                close()
            }
            drawEditorialFill(eraser, p.coral, p.ink.copy(alpha = 0.5f), 0.9f)
            drawEditorialLine(
                Path().apply {
                    moveTo(143.5f, 124.7f)
                    lineTo(144.5f, 127.8f)
                },
                p.ink.copy(alpha = 0.45f),
                0.8f,
            )
            // Tip.
            drawEditorialLine(
                Path().apply {
                    moveTo(166f, 118f)
                    lineTo(173f, 116.5f)
                    lineTo(167f, 121f)
                },
                p.ink.copy(alpha = 0.65f),
                0.95f,
            )
            drawCircle(p.ink.copy(alpha = 0.75f), 1.0f, Offset(172f, 116.8f))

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
