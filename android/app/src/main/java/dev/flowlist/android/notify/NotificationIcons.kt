package dev.flowlist.android.notify

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Rect
import android.graphics.RectF
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import androidx.core.graphics.drawable.IconCompat
import dev.flowlist.android.R
import dev.flowlist.android.icon.AppIcons
import dev.flowlist.android.icon.IconTone
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Notification icons follow the icon chosen in Appearance instead of a fixed
 * legacy drawable. Android tints the status-bar small icon as a monochrome
 * mask, so it uses the selected shape's silhouette; the shade's large icon
 * keeps the full colour.
 */
internal object NotificationIcons {
    private val smallCache = mutableMapOf<String, IconCompat>()
    private val largeCache = mutableMapOf<String, Bitmap>()

    fun small(context: Context): IconCompat {
        val (selection, tone) = AppIcons.currentSelectionWithTone(context)
        val key = "${selection.shape.key}:${tone.key}"
        smallCache[key]?.let { return it }
        val generated = runCatching { silhouette(context, selection, tone) }.getOrNull()
            ?.let { IconCompat.createWithBitmap(it) }
            ?: IconCompat.createWithResource(context, R.drawable.ic_stat_flowlist)
        smallCache[key] = generated
        return generated
    }

    fun large(context: Context): Bitmap? {
        val (selection, tone) = AppIcons.currentSelectionWithTone(context)
        val key = "${selection.shape.key}:${tone.key}"
        largeCache[key]?.let { return it }
        val bitmap = runCatching { coloredIcon(context) }.getOrNull() ?: return null
        largeCache[key] = bitmap
        return bitmap
    }

    private fun silhouette(
        context: Context,
        selection: dev.flowlist.android.icon.IconSelection,
        tone: IconTone,
    ): Bitmap? {
        val resId = AppIcons.foregroundResId(context, selection.shape, tone)
        if (resId == 0) return null
        val source = ContextCompat.getDrawable(context, resId) ?: return null
        val raster = max(192, (24 * context.resources.displayMetrics.density).roundToInt())
        val artwork = Bitmap.createBitmap(raster, raster, Bitmap.Config.ARGB_8888)
        source.setBounds(0, 0, raster, raster)
        source.draw(Canvas(artwork))
        val pixels = IntArray(raster * raster)
        artwork.getPixels(pixels, 0, raster, 0, 0, raster, raster)
        var minX = raster
        var minY = raster
        var maxX = -1
        var maxY = -1
        for (y in 0 until raster) {
            for (x in 0 until raster) {
                val alpha = (pixels[y * raster + x] ushr 24) and 0xFF
                if (alpha > 24) {
                    if (x < minX) minX = x
                    if (x > maxX) maxX = x
                    if (y < minY) minY = y
                    if (y > maxY) maxY = y
                }
            }
        }
        if (maxX < minX || maxY < minY) return null
        val size = (24 * context.resources.displayMetrics.density).roundToInt().coerceAtLeast(24)
        val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val cropW = maxX - minX + 1
        val cropH = maxY - minY + 1
        val side = max(cropW, cropH).coerceAtLeast(1)
        val target = size * 0.88f
        val scale = target / side
        val drawW = cropW * scale
        val drawH = cropH * scale
        val left = (size - drawW) / 2f
        val top = (size - drawH) / 2f
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
            colorFilter = PorterDuffColorFilter(AndroidColor.WHITE, PorterDuff.Mode.SRC_IN)
        }
        Canvas(out).drawBitmap(
            artwork,
            Rect(minX, minY, maxX + 1, maxY + 1),
            RectF(left, top, left + drawW, top + drawH),
            paint,
        )
        return out
    }

    private fun coloredIcon(context: Context): Bitmap? {
        val drawable = ContextCompat.getDrawable(context, AppIcons.currentResId(context))
            ?: return null
        val size = 144
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        drawable.setBounds(0, 0, size, size)
        drawable.draw(Canvas(bitmap))
        return bitmap
    }
}

internal fun NotificationCompat.Builder.flowlistIcons(context: Context): NotificationCompat.Builder {
    setSmallIcon(NotificationIcons.small(context))
    NotificationIcons.large(context)?.let { setLargeIcon(it) }
    return this
}
