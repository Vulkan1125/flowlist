package dev.flowlist.android.ui

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp

/**
 * Mac-style freeform accent picker: a saturation/brightness square and a hue
 * strip. The phone skips the desktop's screen-sampling eyedropper; presets,
 * the wallpaper accent and these two controls cover it without another
 * permission or dialog.
 */
@Composable
fun CustomAccentPicker(
    accent: Color,
    onAccentChange: (Int) -> Unit,
) {
    val colors = flow
    val initialArgb = accent.toArgb()
    val initialHsv = remember(initialArgb) {
        FloatArray(3).also { AndroidColor.colorToHSV(initialArgb, it) }
    }
    var hue by remember { mutableFloatStateOf(initialHsv[0] / 360f) }
    var saturation by remember { mutableFloatStateOf(initialHsv[1]) }
    var brightness by remember { mutableFloatStateOf(initialHsv[2]) }
    var lastPicked by remember { mutableStateOf(initialArgb) }
    var svSize by remember { mutableStateOf(IntSize.Zero) }
    var hueWidth by remember { mutableFloatStateOf(1f) }

    LaunchedEffect(initialArgb) {
        if (initialArgb != lastPicked) {
            val hsv = FloatArray(3).also { AndroidColor.colorToHSV(initialArgb, it) }
            hue = hsv[0] / 360f
            saturation = hsv[1]
            brightness = hsv[2]
            lastPicked = initialArgb
        }
    }

    fun apply(h: Float = hue, s: Float = saturation, v: Float = brightness) {
        val safeHue = h.coerceIn(0f, 0.9999f) * 360f
        val argb = AndroidColor.HSVToColor(
            floatArrayOf(safeHue, s.coerceIn(0f, 1f), v.coerceIn(0f, 1f)),
        ) or 0xFF000000.toInt()
        lastPicked = argb
        onAccentChange(argb)
    }

    fun updateSv(position: Offset) {
        if (svSize.width <= 0 || svSize.height <= 0) return
        val s = (position.x / svSize.width).coerceIn(0f, 1f)
        val v = (1f - position.y / svSize.height).coerceIn(0f, 1f)
        saturation = s
        brightness = v
        apply(s = s, v = v)
    }

    fun updateHue(position: Offset) {
        if (hueWidth <= 0f) return
        val h = (position.x / hueWidth).coerceIn(0f, 0.9999f)
        hue = h
        val s = if (saturation < 0.08f) 0.65f else saturation
        val v = if (brightness < 0.08f) 0.65f else brightness
        saturation = s
        brightness = v
        apply(h = h, s = s, v = v)
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(110.dp)
                .clip(RoundedCornerShape(14.dp))
                .onSizeChanged { svSize = it }
                .pointerInput(Unit) {
                    detectTapGestures { updateSv(it) }
                }
                .pointerInput(Unit) {
                    detectDragGestures(onDragStart = { updateSv(it) }) { change, _ ->
                        change.consume()
                        updateSv(change.position)
                    }
                },
        ) {
            val hueColor = Color(
                AndroidColor.HSVToColor(
                    floatArrayOf(hue.coerceIn(0f, 0.9999f) * 360f, 1f, 1f),
                ),
            )
            drawRect(hueColor)
            drawRect(Brush.horizontalGradient(listOf(Color.White, Color.Transparent)))
            drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
            val center = Offset(saturation * size.width, (1f - brightness) * size.height)
            drawCircle(
                color = Color.Black.copy(alpha = 0.35f),
                radius = 8.dp.toPx(),
                center = center,
                style = Stroke(width = 3.dp.toPx()),
            )
            drawCircle(
                color = Color.White,
                radius = 7.dp.toPx(),
                center = center,
                style = Stroke(width = 2.dp.toPx()),
            )
        }
        Spacer(modifier = Modifier.height(8.dp))
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(18.dp)
                .clip(CircleShape)
                .onSizeChanged { hueWidth = it.width.toFloat().coerceAtLeast(1f) }
                .pointerInput(Unit) {
                    detectTapGestures { updateHue(it) }
                }
                .pointerInput(Unit) {
                    detectDragGestures(onDragStart = { updateHue(it) }) { change, _ ->
                        change.consume()
                        updateHue(change.position)
                    }
                },
        ) {
            val stops = (0..6).map { step ->
                val h = (step / 6f * 360f).coerceAtMost(359.999f)
                Color(AndroidColor.HSVToColor(floatArrayOf(h, 1f, 1f)))
            }
            drawRect(Brush.horizontalGradient(stops))
            val x = hue.coerceIn(0f, 0.9999f) * size.width
            drawLine(
                color = Color.Black.copy(alpha = 0.35f),
                start = Offset(x, 0f),
                end = Offset(x, size.height),
                strokeWidth = 5.dp.toPx(),
            )
            drawLine(
                color = Color.White,
                start = Offset(x, 0f),
                end = Offset(x, size.height),
                strokeWidth = 2.dp.toPx(),
            )
        }
        Spacer(modifier = Modifier.height(10.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(CircleShape)
                    .background(accent)
                    .border(1.dp, colors.hairline, CircleShape),
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "#%06X".format(initialArgb and 0xFFFFFF),
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.ink,
                )
                Text(
                    text = "Custom accent · ${if (colors.dark) "Dark" else "Light"}",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                )
            }
        }
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = "Square: saturation and brightness. Strip: hue.",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
        )
    }
}
