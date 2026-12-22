package dev.flowlist.android.ui
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import kotlinx.coroutines.delay

import android.graphics.Paint
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.material.icons.rounded.Place
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.TagDto
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.tan

internal enum class NearbyMapKind { Street, Radar }

/** One located tag shown on the schematic Nearby map. */
data class NearbyMapPlace(
    val tag: TagDto,
    val distanceKm: Double,
    val taskCount: Int,
)

internal data class MercPoint(val x: Double, val y: Double)

internal data class MapFit(val center: MercPoint, val scale: Double)

internal data class ScreenPoint(val x: Float, val y: Float)

private const val EARTH_RADIUS_KM = 6371.0
private const val MIN_MERCATOR_SPAN = 0.00006
private const val MIN_ZOOM = 0.6f
private const val MAX_ZOOM = 14f

/** Web Mercator coordinates; NaN-safe for latitudes near the poles. */
internal fun mercatorPoint(lat: Double, lon: Double): MercPoint {
    val safeLat = lat.coerceIn(-85.05112878, 85.05112878)
    val latRad = Math.toRadians(safeLat)
    return MercPoint(
        x = Math.toRadians(lon),
        y = ln(tan(PI / 4 + latRad / 2)),
    )
}

/** Fit the given points into a viewport with room for pins and controls. */
internal fun fitMap(
    points: List<GeoDto>,
    widthPx: Float,
    heightPx: Float,
    paddingPx: Float,
): MapFit = fitMap(points, widthPx, heightPx, paddingPx, paddingPx, paddingPx, paddingPx)

internal fun fitMap(
    points: List<GeoDto>,
    widthPx: Float,
    heightPx: Float,
    leftPx: Float,
    topPx: Float,
    rightPx: Float,
    bottomPx: Float,
): MapFit {
    if (points.isEmpty()) return MapFit(MercPoint(0.0, 0.0), 1.0)
    val projected = points.map { mercatorPoint(it.lat, it.lon) }
    val minX = projected.minOf { it.x }
    val maxX = projected.maxOf { it.x }
    val minY = projected.minOf { it.y }
    val maxY = projected.maxOf { it.y }
    val center = MercPoint((minX + maxX) / 2.0, (minY + maxY) / 2.0)
    val spanX = max(maxX - minX, MIN_MERCATOR_SPAN)
    val spanY = max(maxY - minY, MIN_MERCATOR_SPAN)
    val availableW = max(widthPx - leftPx - rightPx, 1f).toDouble()
    val availableH = max(heightPx - topPx - bottomPx, 1f).toDouble()
    return MapFit(center, min(availableW / spanX, availableH / spanY))
}

/** Project a coordinate into the map Box, with the current zoom and pan. */
internal fun mapScreenPoint(
    lat: Double,
    lon: Double,
    fit: MapFit,
    zoom: Float,
    panX: Float,
    panY: Float,
    widthPx: Float,
    heightPx: Float,
): ScreenPoint {
    val point = mercatorPoint(lat, lon)
    return ScreenPoint(
        x = widthPx / 2f + ((point.x - fit.center.x) * fit.scale * zoom).toFloat() + panX,
        y = heightPx / 2f - ((point.y - fit.center.y) * fit.scale * zoom).toFloat() + panY,
    )
}

/** Pixels per kilometre at a latitude for the current map fit and zoom. */
internal fun pixelsPerKm(fit: MapFit, zoom: Float, latitude: Double): Double {
    val safeLat = latitude.coerceIn(-85.0, 85.0)
    return fit.scale * zoom / (EARTH_RADIUS_KM * cos(Math.toRadians(safeLat)))
}

/** A human-friendly ring interval (1, 2, 5 × 10ⁿ km). */
internal fun niceRingStepKm(maxKm: Double): Double {
    if (maxKm <= 0.0 || !maxKm.isFinite()) return 1.0
    val target = maxKm / 3.0
    if (target <= 0.0) return 0.1
    val power = 10.0.pow(floor(log10(target)))
    val fraction = target / power
    val nice = when {
        fraction <= 1.0 -> 1.0
        fraction <= 2.0 -> 2.0
        fraction <= 5.0 -> 5.0
        else -> 10.0
    }
    return nice * power
}

internal fun ringDistancesKm(maxKm: Double): List<Double> {
    if (maxKm <= 0.0 || !maxKm.isFinite()) return emptyList()
    val step = niceRingStepKm(maxKm)
    val rings = mutableListOf<Double>()
    var km = step
    while (km <= maxKm + 1e-9 && rings.size < 4) {
        rings += km
        km += step
    }
    return rings
}

internal fun formatNearbyDistance(km: Double): String {
    if (!km.isFinite() || km <= 0.0) return "here"
    return if (km < 1.0) {
        "${max(1, (km * 1000.0).roundToInt())} m"
    } else if (km < 10.0) {
        String.format(Locale.getDefault(), "%.1f km", km)
    } else {
        "${km.roundToInt()} km"
    }
}

/**
 * All places stays in the origin's country so a far-away search such as
 * Beijing never tries to fit every saved place across the world. Until the
 * reverse-geocoded countries arrive (or when Geocoder is unavailable), a
 * country-sized fallback radius keeps the map centred on the origin.
 */
internal const val ALL_PLACES_FALLBACK_KM = 1500.0

internal fun scopeAllPlaces(
    located: List<Pair<TagDto, Double>>,
    originCountry: String?,
    placeCountries: Map<String, String?>,
    fallbackKm: Double = ALL_PLACES_FALLBACK_KM,
): List<Pair<TagDto, Double>> =
    located.filter { (tag, km) ->
        val tagCountry = placeCountries[tag.id]
        if (!originCountry.isNullOrBlank() && !tagCountry.isNullOrBlank()) {
            tagCountry.equals(originCountry, ignoreCase = true)
        } else {
            km <= fallbackKm
        }
    }

internal fun nearbyDistanceLine(place: NearbyMapPlace, homeTagId: String?): String {
    val where = if (place.distanceKm < 0.05) {
        if (place.tag.id == homeTagId) "At home" else "Here"
    } else {
        "${formatNearbyDistance(place.distanceKm)} away"
    }
    val count = place.taskCount
    return "$where · $count task${if (count == 1) "" else "s"}"
}

internal data class RadarLabelObstacle(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float,
)

internal data class RadarLabelItem(
    val tagId: String,
    val point: ScreenPoint,
    val width: Float,
)

private fun overlapArea(a: RadarLabelObstacle, b: RadarLabelObstacle): Float {
    val w = min(a.right, b.right) - max(a.left, b.left)
    val h = min(a.bottom, b.bottom) - max(a.top, b.top)
    return if (w > 0f && h > 0f) w * h else 0f
}

private fun outsideArea(rect: RadarLabelObstacle, bounds: RadarLabelObstacle): Float {
    val w = rect.right - rect.left
    val h = rect.bottom - rect.top
    val insideW = min(rect.right, bounds.right) - max(rect.left, bounds.left)
    val insideH = min(rect.bottom, bounds.bottom) - max(rect.top, bounds.top)
    val inside = if (insideW > 0f && insideH > 0f) insideW * insideH else 0f
    return (w * h - inside).coerceAtLeast(0f)
}

/**
 * Places radar name pills around their pins without covering pins or each
 * other. Items are placed in priority order (selected first), trying the
 * preferred spot under the pin before moving above, beside or nudging sideways.
 * When every spot is crowded the least-overlapping one is clamped on-screen;
 * the labels are also drawn above pins so a name is never hidden.
 */
internal fun radarLabelPositions(
    items: List<RadarLabelItem>,
    height: Float,
    pinHalf: Float,
    gap: Float,
    bounds: RadarLabelObstacle,
    pins: List<RadarLabelObstacle>,
): Map<String, ScreenPoint> {
    val placed = mutableListOf<RadarLabelObstacle>()
    val result = mutableMapOf<String, ScreenPoint>()
    val nudge = max(gap * 1.6f, pinHalf * 0.85f)
    items.forEach { item ->
        val w = item.width
        val x = item.point.x
        val y = item.point.y
        val below = y + pinHalf + gap
        val above = y - pinHalf - gap - height
        val candidates = listOf(
            ScreenPoint(x - w / 2f, below),
            ScreenPoint(x - w / 2f, above),
            ScreenPoint(x + pinHalf + gap, y - height / 2f),
            ScreenPoint(x - pinHalf - gap - w, y - height / 2f),
            ScreenPoint(x - w / 2f + nudge, below),
            ScreenPoint(x - w / 2f - nudge, below),
            ScreenPoint(x - w / 2f + nudge, above),
            ScreenPoint(x - w / 2f - nudge, above),
        )
        val obstacles = pins + placed
        var best = candidates.first()
        var bestScore = Float.POSITIVE_INFINITY
        for (candidate in candidates) {
            val rect = RadarLabelObstacle(
                candidate.x,
                candidate.y,
                candidate.x + w,
                candidate.y + height,
            )
            var score = outsideArea(rect, bounds)
            obstacles.forEach { obstacle -> score += overlapArea(rect, obstacle) * 4f }
            if (score <= 0f) {
                best = candidate
                bestScore = 0f
                break
            }
            if (score < bestScore) {
                bestScore = score
                best = candidate
            }
        }
        val topLeft = ScreenPoint(
            best.x.coerceIn(bounds.left, max(bounds.left, bounds.right - w)),
            best.y.coerceIn(bounds.top, max(bounds.top, bounds.bottom - height)),
        )
        result[item.tagId] = topLeft
        val pad = gap * 0.35f
        placed += RadarLabelObstacle(
            topLeft.x - pad,
            topLeft.y - pad,
            topLeft.x + w + pad,
            topLeft.y + height + pad,
        )
    }
    return result
}

internal fun formatRingDistance(km: Double): String {
    val rounded = (km * 1000.0).roundToInt() / 1000.0
    return if (rounded >= 1.0 && rounded == rounded.roundToInt().toDouble()) {
        "${rounded.roundToInt()} km"
    } else if (rounded >= 1.0) {
        String.format(Locale.getDefault(), "%.1f km", rounded)
    } else {
        "${(rounded * 1000.0).roundToInt()} m"
    }
}

/**
 * Reports touches inside the map box so the parent navigation drawer can turn
 * off its edge-swipe gesture only while a finger is on the map.
 */
@Composable
internal fun Modifier.observeMapTouch(onChange: (Boolean) -> Unit): Modifier {
    val current = rememberUpdatedState(onChange)
    return pointerInput(Unit) {
        awaitPointerEventScope {
            var pressed = false
            try {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val next = event.changes.any { it.pressed }
                    if (next != pressed) {
                        pressed = next
                        current.value(pressed)
                    }
                }
            } finally {
                if (pressed) current.value(false)
            }
        }
    }
}

/**
 * Offline schematic Nearby map. No map provider, API key, network or billing
 * is used: tags are projected from their coordinates around the current origin,
 * with distance rings, task-count pins, pan/zoom and selection sync.
 */
@Composable
internal fun NearbySchematicMap(
    origin: GeoDto,
    places: List<NearbyMapPlace>,
    radiusKm: Double,
    allPlaces: Boolean,
    onAllPlacesChange: (Boolean) -> Unit,
    selectedTagId: String?,
    onSelect: (TagDto) -> Unit,
    onOpen: (TagDto) -> Unit,
    fullMap: Boolean,
    onFullMapChange: (Boolean) -> Unit,
    onMapKindChange: (NearbyMapKind) -> Unit,
    homeTagId: String? = null,
    focusNonce: Int = 0,
    onMapTouchChange: (Boolean) -> Unit = {},
    modifier: Modifier = Modifier,
    rounded: Boolean = !fullMap,
) {
    val colors = flow
    val density = LocalDensity.current
    val shape = if (rounded) RoundedCornerShape(22.dp) else RoundedCornerShape(0.dp)
    val fitPoints = remember(origin.lat, origin.lon, places.map { Triple(it.tag.id, it.tag.location?.lat, it.tag.location?.lon) }) {
        buildList {
            add(origin)
            places.forEach { place -> place.tag.location?.let { add(it) } }
        }
    }
    val selectedPlace = places.firstOrNull { it.tag.id == selectedTagId }

    BoxWithConstraints(
        modifier = modifier
            .observeMapTouch(onMapTouchChange)
            .clip(shape)
            .background(colors.field)
            .then(
                if (rounded) {
                    Modifier.border(1.dp, colors.hairline, shape)
                } else {
                    Modifier
                },
            ),
    ) {
        val widthPx = with(density) { maxWidth.toPx() }.coerceAtLeast(1f)
        val heightPx = with(density) { maxHeight.toPx() }.coerceAtLeast(1f)
        val leftInset = with(density) { 48.dp.toPx() }
        val topInset = with(density) { 66.dp.toPx() }
        val rightInset = with(density) { 48.dp.toPx() }
        val bottomInset = with(density) { 72.dp.toPx() }
        val fit = remember(fitPoints, widthPx, heightPx, leftInset, topInset, rightInset, bottomInset) {
            fitMap(fitPoints, widthPx, heightPx, leftInset, topInset, rightInset, bottomInset)
        }
        var zoom by remember { mutableStateOf(1f) }
        var pan by remember { mutableStateOf(Offset.Zero) }
        LaunchedEffect(fit, widthPx, heightPx) {
            zoom = 1f
            pan = Offset.Zero
        }
        LaunchedEffect(selectedTagId, focusNonce, fit, widthPx, heightPx) {
            val tagId = selectedTagId ?: return@LaunchedEffect
            val place = places.firstOrNull { it.tag.id == tagId } ?: return@LaunchedEffect
            val location = place.tag.location ?: return@LaunchedEffect
            val base = mapScreenPoint(location.lat, location.lon, fit, zoom, 0f, 0f, widthPx, heightPx)
            val target = Offset(widthPx / 2f - base.x, heightPx / 2f - base.y)
            val start = pan
            if ((target - start).getDistance() < 0.5f) {
                pan = target
                return@LaunchedEffect
            }
            val startNanos = withFrameNanos { it }
            while (true) {
                val now = withFrameNanos { it }
                val t = ((now - startNanos) / 280_000_000f).coerceIn(0f, 1f)
                val eased = 1f - (1f - t) * (1f - t) * (1f - t)
                pan = Offset(
                    start.x + (target.x - start.x) * eased,
                    start.y + (target.y - start.y) * eased,
                )
                if (t >= 1f) break
            }
        }

        val maxDistance = places.maxOfOrNull { it.distanceKm } ?: radiusKm
        val ringMax = maxDistance.coerceAtLeast(0.3)
        val rings = ringDistancesKm(ringMax)
        val labelPaint = remember(colors.faint, density) {
            Paint().apply {
                isAntiAlias = true
                color = colors.faint.toArgb()
                textSize = with(density) { 10.sp.toPx() }
            }
        }
        val originPoint = mapScreenPoint(
            origin.lat,
            origin.lon,
            fit,
            zoom,
            pan.x,
            pan.y,
            widthPx,
            heightPx,
        )
        val pxPerKm = pixelsPerKm(fit, zoom, origin.lat)

        Canvas(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(fit, widthPx, heightPx) {
                    detectTransformGestures { centroid, panChange, zoomChange, _ ->
                        val oldZoom = zoom
                        val newZoom = (oldZoom * zoomChange).coerceIn(MIN_ZOOM, MAX_ZOOM)
                        val actual = newZoom / oldZoom
                        val center = Offset(widthPx / 2f, heightPx / 2f)
                        pan = centroid - center - (centroid - center - pan) * actual + panChange
                        zoom = newZoom
                    }
                },
        ) {
            val w = size.width
            val h = size.height
            val grid = 40.dp.toPx()
            var gx = (w / 2f) % grid
            while (gx < w) {
                drawLine(
                    color = colors.hairline.copy(alpha = 0.28f),
                    start = Offset(gx, 0f),
                    end = Offset(gx, h),
                    strokeWidth = 1.dp.toPx(),
                )
                gx += grid
            }
            var gy = (h / 2f) % grid
            while (gy < h) {
                drawLine(
                    color = colors.hairline.copy(alpha = 0.28f),
                    start = Offset(0f, gy),
                    end = Offset(w, gy),
                    strokeWidth = 1.dp.toPx(),
                )
                gy += grid
            }
            if (originPoint.x.isFinite() && originPoint.y.isFinite()) {
                val halo = max(w, h) * 0.7f
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            colors.accent.copy(alpha = 0.10f),
                            Color.Transparent,
                        ),
                        center = Offset(originPoint.x, originPoint.y),
                        radius = halo,
                    ),
                    radius = halo,
                    center = Offset(originPoint.x, originPoint.y),
                )
            }
            // Faint spokes from the current origin to each pinned place.
            places.forEach { place ->
                val loc = place.tag.location ?: return@forEach
                val point = mapScreenPoint(
                    loc.lat,
                    loc.lon,
                    fit,
                    zoom,
                    pan.x,
                    pan.y,
                    widthPx,
                    heightPx,
                )
                drawLine(
                    color = colors.accent.copy(alpha = 0.12f),
                    start = Offset(originPoint.x, originPoint.y),
                    end = Offset(point.x, point.y),
                    strokeWidth = 1.dp.toPx(),
                )
            }
            val originOffset = Offset(originPoint.x, originPoint.y)
            val maxCorner = kotlin.math.hypot(
                max(originPoint.x, w - originPoint.x).toDouble(),
                max(originPoint.y, h - originPoint.y).toDouble(),
            ).toFloat() + 2f
            // Distance rings around the origin, labelled where they stay on-screen.
            // Work from the outer ring in and skip labels that would crowd the
            // previous label when zoomed in tightly.
            var lastLabelRadius = Float.POSITIVE_INFINITY
            val minLabelGap = 56.dp.toPx()
            rings.asReversed().forEach { km ->
                val radius = (km * pxPerKm).toFloat()
                if (radius.isFinite() && radius > 4.dp.toPx() && radius < maxCorner) {
                    drawCircle(
                        color = colors.accent.copy(alpha = 0.16f),
                        radius = radius,
                        center = originOffset,
                        style = Stroke(width = 1.dp.toPx()),
                    )
                    if (radius <= lastLabelRadius - minLabelGap) {
                        val candidates = listOf(
                            Offset(originPoint.x + radius + 4.dp.toPx(), originPoint.y - 3.dp.toPx()),
                            Offset(originPoint.x, originPoint.y + radius + 12.dp.toPx()),
                            Offset(originPoint.x - radius - 4.dp.toPx(), originPoint.y - 3.dp.toPx()),
                            Offset(originPoint.x, originPoint.y - radius - 3.dp.toPx()),
                        )
                        val label = formatRingDistance(km)
                        val textWidth = labelPaint.measureText(label)
                        val spot = candidates.firstOrNull { point ->
                            point.x >= 8.dp.toPx() &&
                                point.x + textWidth <= w - 8.dp.toPx() &&
                                point.y >= 18.dp.toPx() &&
                                point.y <= h - 8.dp.toPx()
                        }
                        if (spot != null) {
                            drawContext.canvas.nativeCanvas.drawText(label, spot.x, spot.y, labelPaint)
                            lastLabelRadius = radius
                        }
                    }
                }
            }
            if (!allPlaces && radiusKm > 0.0) {
                val radius = (radiusKm * pxPerKm).toFloat()
                if (radius.isFinite() && radius > 4.dp.toPx() && radius < maxCorner) {
                    drawCircle(
                        color = colors.accent.copy(alpha = 0.42f),
                        radius = radius,
                        center = originOffset,
                        style = Stroke(
                            width = 1.25.dp.toPx(),
                            pathEffect = PathEffect.dashPathEffect(
                                floatArrayOf(6.dp.toPx(), 5.dp.toPx()),
                            ),
                        ),
                    )
                }
            }
            // Origin marker.
            drawCircle(
                color = colors.accent.copy(alpha = 0.18f),
                radius = 13.dp.toPx(),
                center = Offset(originPoint.x, originPoint.y),
            )
            drawCircle(
                color = colors.accent,
                radius = 5.5.dp.toPx(),
                center = Offset(originPoint.x, originPoint.y),
            )
            drawCircle(
                color = colors.onAccent,
                radius = 2.dp.toPx(),
                center = Offset(originPoint.x, originPoint.y),
            )
        }

        // Pins sit on the map; name pills are placed around them, moving above
        // or beside a pin when the preferred spot would be covered.
        val pinSizePx = with(density) { 48.dp.toPx() }
        val pinHalfPx = with(density) { 20.dp.toPx() }
        val labelHeightPx = with(density) { 22.dp.toPx() }
        val labelGapPx = with(density) { 5.dp.toPx() }
        val labelEdgePx = with(density) { 4.dp.toPx() }
        val labelMaxPx = with(density) { 132.dp.toPx() }
        val labelPadPx = with(density) { 20.dp.toPx() }
        val homeIconPx = with(density) { 15.dp.toPx() }
        val measurePaint = remember(density) {
            Paint().apply {
                isAntiAlias = true
                textSize = with(density) { 10.sp.toPx() }
            }
        }
        val screenPoints = places.mapNotNull { place ->
            val location = place.tag.location ?: return@mapNotNull null
            val point = mapScreenPoint(
                location.lat,
                location.lon,
                fit,
                zoom,
                pan.x,
                pan.y,
                widthPx,
                heightPx,
            )
            place.tag.id to point
        }.toMap()

        places
            .sortedWith(compareBy({ it.tag.id == selectedTagId }, { -it.distanceKm }))
            .forEach { place ->
                val point = screenPoints[place.tag.id] ?: return@forEach
                val selected = place.tag.id == selectedTagId
                MapPin(
                    place = place,
                    selected = selected,
                    onClick = { onSelect(place.tag) },
                    modifier = Modifier.offset {
                        IntOffset(
                            (point.x - pinSizePx / 2f).roundToInt(),
                            (point.y - pinSizePx / 2f).roundToInt(),
                        )
                    },
                )
            }

        val labelOrder = places
            .filter { screenPoints.containsKey(it.tag.id) }
            .sortedWith(
                compareByDescending<NearbyMapPlace> { it.tag.id == selectedTagId }
                    .thenBy { it.distanceKm },
            )
        val labelWidths = labelOrder.associate { place ->
            val textWidth = measurePaint.measureText(place.tag.name)
            val homeExtra = if (place.tag.id == homeTagId) homeIconPx else 0f
            place.tag.id to (textWidth + labelPadPx + homeExtra)
                .coerceIn(with(density) { 44.dp.toPx() }, labelMaxPx)
        }
        val labelItems = labelOrder.mapNotNull { place ->
            val point = screenPoints[place.tag.id] ?: return@mapNotNull null
            RadarLabelItem(
                tagId = place.tag.id,
                point = point,
                width = labelWidths[place.tag.id] ?: labelMaxPx,
            )
        }
        val pinObstacles = screenPoints.values.map { point ->
            RadarLabelObstacle(
                point.x - pinHalfPx,
                point.y - pinHalfPx,
                point.x + pinHalfPx,
                point.y + pinHalfPx,
            )
        }
        val labelBounds = RadarLabelObstacle(
            left = labelEdgePx,
            top = with(density) { 54.dp.toPx() },
            right = widthPx - labelEdgePx,
            bottom = heightPx - with(density) { (if (fullMap) 122.dp else 56.dp).toPx() },
        )
        val labelPositions = radarLabelPositions(
            items = labelItems,
            height = labelHeightPx,
            pinHalf = pinHalfPx,
            gap = labelGapPx,
            bounds = labelBounds,
            pins = pinObstacles,
        )

        // Names are emitted after pins so a crowded label still sits on top.
        labelOrder.asReversed().forEach { place ->
            val point = labelPositions[place.tag.id] ?: return@forEach
            val widthPxForLabel = labelWidths[place.tag.id] ?: labelMaxPx
            val selected = place.tag.id == selectedTagId
            val isHome = place.tag.id == homeTagId
            Box(
                modifier = Modifier
                    .offset { IntOffset(point.x.roundToInt(), point.y.roundToInt()) }
                    .width(with(density) { widthPxForLabel.toDp() })
                    .height(with(density) { labelHeightPx.toDp() })
                    .clickable { onSelect(place.tag) }
                    .semantics {
                        contentDescription = buildString {
                            if (selected) append("Selected. ")
                            if (isHome) append("Home place ")
                            append(place.tag.name)
                            append(", ")
                            append(nearbyDistanceLine(place, homeTagId))
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (selected) colors.accent else colors.sheet.copy(alpha = 0.96f))
                        .border(
                            1.dp,
                            if (selected) colors.accent else colors.hairline,
                            CircleShape,
                        )
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                ) {
                    if (isHome) {
                        Icon(
                            imageVector = Icons.Rounded.Home,
                            contentDescription = null,
                            tint = if (selected) colors.onAccent else colors.accent,
                            modifier = Modifier.size(11.dp),
                        )
                        Spacer(modifier = Modifier.width(2.dp))
                    }
                    Text(
                        text = place.tag.name,
                        style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                        fontWeight = FontWeight.Medium,
                        color = if (selected) colors.onAccent else colors.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                }
            }
        }

        Row(
            modifier = Modifier
                .align(Alignment.TopStart)
                .padding(10.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            MapChip(
                label = "All places",
                selected = allPlaces,
                contentDescription = if (allPlaces) {
                    "Show only places within the nearby radius"
                } else {
                    "Show all located places"
                },
                onClick = { onAllPlacesChange(!allPlaces) },
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(top = 10.dp),
        ) {
            MapChip(
                label = "Map",
                selected = false,
                contentDescription = "Switch to the street map",
                onClick = { onMapKindChange(NearbyMapKind.Street) },
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(10.dp),
        ) {
            MapChip(
                label = if (fullMap) "Show list" else "Full map",
                selected = false,
                contentDescription = if (fullMap) {
                    "Show the nearby list"
                } else {
                    "Expand the map"
                },
                onClick = { onFullMapChange(!fullMap) },
            )
        }

        Row(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(10.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            MapIconButton(
                text = "−",
                contentDescription = "Zoom out",
                onClick = { zoom = (zoom / 1.25f).coerceIn(MIN_ZOOM, MAX_ZOOM) },
            )
            MapIconButton(
                text = "+",
                contentDescription = "Zoom in",
                onClick = { zoom = (zoom * 1.25f).coerceIn(MIN_ZOOM, MAX_ZOOM) },
            )
            MapIconButton(
                contentDescription = "Recenter the map on nearby places",
                onClick = {
                    zoom = 1f
                    pan = Offset.Zero
                },
                icon = Icons.Rounded.MyLocation,
            )
        }


        if (fullMap && selectedPlace != null) {
            NearbySelectedPlaceCard(
                place = selectedPlace,
                homeTagId = homeTagId,
                onOpen = onOpen,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(start = 14.dp, end = 14.dp, bottom = 56.dp)
                    .fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun MapPin(
    place: NearbyMapPlace,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val count = place.taskCount
    val pinSize = if (selected) 38.dp else 32.dp
    Box(
        modifier = modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(onClick = onClick)
            .semantics {
                contentDescription = buildString {
                    if (selected) append("Selected. ")
                    append("Tag ${place.tag.name}, ${formatNearbyDistance(place.distanceKm)} away, ")
                    append("$count task${if (count == 1) "" else "s"}")
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier.size(pinSize),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clip(CircleShape)
                    .background(if (selected) colors.accent else colors.sheet)
                    .border(
                        width = 1.dp,
                        color = if (selected) colors.accent else colors.accent.copy(alpha = 0.65f),
                        shape = CircleShape,
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Place,
                    contentDescription = null,
                    tint = if (selected) colors.onAccent else colors.accent,
                    modifier = Modifier.size(if (selected) 21.dp else 18.dp),
                )
            }
            if (count > 0) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .offset(x = 4.dp, y = (-4).dp)
                        .widthIn(min = 18.dp)
                        .clip(CircleShape)
                        .background(if (selected) colors.ink else colors.accent)
                        .padding(horizontal = 4.dp, vertical = 1.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = if (count > 99) "99+" else count.toString(),
                        style = MaterialTheme.typography.labelSmall.copy(fontSize = 9.sp),
                        fontWeight = FontWeight.SemiBold,
                        color = if (selected) colors.background else colors.onAccent,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@Composable
internal fun MapChip(
    label: String,
    selected: Boolean,
    contentDescription: String,
    onClick: () -> Unit,
) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) colors.accent else colors.sheet)
            .border(
                width = 1.dp,
                color = if (selected) colors.accent else colors.hairline,
                shape = CircleShape,
            )
            .clickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription }
            .padding(horizontal = 11.dp, vertical = 7.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.SemiBold,
            color = if (selected) colors.onAccent else colors.ink,
            maxLines = 1,
        )
    }
}

@Composable
internal fun MapIconButton(
    contentDescription: String,
    onClick: () -> Unit,
    text: String? = null,
    icon: ImageVector? = null,
) {
    val colors = flow
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(CircleShape)
            .background(colors.sheet)
            .border(1.dp, colors.hairline, CircleShape)
            .clickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = colors.ink,
                modifier = Modifier.size(18.dp),
            )
        } else {
            Text(
                text = text.orEmpty(),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                color = colors.ink,
            )
        }
    }
}




@Composable
internal fun NearbySelectedPlaceCard(
    place: NearbyMapPlace,
    homeTagId: String? = null,
    onOpen: (TagDto) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val isHome = place.tag.id == homeTagId
    Surface(
        onClick = { onOpen(place.tag) },
        modifier = modifier,
        shape = RoundedCornerShape(18.dp),
        color = colors.sheet,
        border = BorderStroke(1.dp, colors.hairline),
        shadowElevation = 3.dp,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = if (isHome) Icons.Rounded.Home else Icons.Rounded.Place,
                contentDescription = if (isHome) "Home tag" else null,
                tint = colors.accent,
                modifier = Modifier.size(19.dp),
            )
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = place.tag.name,
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.ink,
                    maxLines = 1,
                )
                Text(
                    text = nearbyDistanceLine(place, homeTagId),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    maxLines = 1,
                )
            }
            Icon(
                imageVector = Icons.Rounded.ChevronRight,
                contentDescription = "Open tag",
                tint = colors.faint,
                modifier = Modifier.size(19.dp),
            )
        }
    }
}

@Composable
internal fun NearbyPlaceSearchBar(
    activeName: String?,
    onClick: () -> Unit,
    onClear: () -> Unit,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 4.dp),
        shape = RoundedCornerShape(16.dp),
        color = colors.card,
        border = BorderStroke(1.dp, colors.hairline),
    ) {
        Row(
            modifier = Modifier.padding(start = 13.dp, end = 5.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = Icons.Rounded.Search,
                contentDescription = null,
                tint = colors.faint,
                modifier = Modifier.size(18.dp),
            )
            Spacer(modifier = Modifier.width(9.dp))
            Text(
                text = activeName ?: "Search for a place or address",
                style = MaterialTheme.typography.bodyMedium,
                color = if (activeName != null) colors.ink else colors.faint,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (activeName != null) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .clickable(onClick = onClear)
                        .semantics { contentDescription = "Clear searched place" },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(17.dp),
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun NearbyPlaceSearchSheet(
    savedPlaces: List<Pair<String, GeoDto>>,
    onSelect: (GeoDto, String, String?, String?) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by remember { mutableStateOf("") }
    var results by remember { mutableStateOf<List<PlaceSuggestion>>(emptyList()) }
    var searching by remember { mutableStateOf(false) }
    var attemptedQuery by remember { mutableStateOf<String?>(null) }
    val trimmedQuery = query.trim()

    LaunchedEffect(query) {
        if (trimmedQuery.length < 2) {
            results = emptyList()
            searching = false
            attemptedQuery = null
            return@LaunchedEffect
        }
        delay(450)
        searching = true
        val found = geocodePlaces(context, trimmedQuery)
        results = found
        attemptedQuery = trimmedQuery
        searching = false
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheet,
        containerColor = colors.sheet,
        shape = FlowSheetShape,
        dragHandle = { SheetHandle() },
        modifier = Modifier.flowSheetInsets(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 540.dp)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp),
        ) {
            Text(
                text = "Find a place",
                style = MaterialTheme.typography.headlineMedium,
                color = colors.ink,
            )
            Spacer(modifier = Modifier.height(3.dp))
            Text(
                text = "View Nearby around a city, address or saved place.",
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
            )
            Spacer(modifier = Modifier.height(14.dp))
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("City, address or place", color = colors.faint) },
                singleLine = true,
                leadingIcon = {
                    Icon(
                        imageVector = Icons.Rounded.Search,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(18.dp),
                    )
                },
                trailingIcon = {
                    when {
                        searching -> CircularProgressIndicator(
                            modifier = Modifier.size(16.dp),
                            strokeWidth = 2.dp,
                            color = colors.accent,
                        )
                        query.isNotEmpty() -> Box(
                            modifier = Modifier
                                .size(32.dp)
                                .clip(CircleShape)
                                .clickable { query = "" },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "Clear place search",
                                tint = colors.faint,
                                modifier = Modifier.size(17.dp),
                            )
                        }
                    }
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = colors.accent,
                    unfocusedBorderColor = Color.Transparent,
                    focusedContainerColor = colors.field,
                    unfocusedContainerColor = colors.field,
                    cursorColor = colors.accent,
                    focusedTextColor = colors.ink,
                    unfocusedTextColor = colors.ink,
                    focusedPlaceholderColor = colors.faint,
                    unfocusedPlaceholderColor = colors.faint,
                ),
                modifier = Modifier.fillMaxWidth(),
            )

            if (trimmedQuery.length >= 2) {
                Spacer(modifier = Modifier.height(10.dp))
                when {
                    searching -> Row(
                        modifier = Modifier.padding(vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(14.dp),
                            strokeWidth = 2.dp,
                            color = colors.accent,
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "Searching…",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.faint,
                        )
                    }
                    attemptedQuery == trimmedQuery && results.isEmpty() -> Text(
                        text = "No places found. Try a nearby town, a full address or a saved place below.",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                        modifier = Modifier.padding(vertical = 6.dp),
                    )
                    results.isNotEmpty() -> Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(colors.field),
                    ) {
                        results.forEachIndexed { index, place ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                    onSelect(
                                        GeoDto(place.lat, place.lon),
                                        place.name,
                                        place.countryCode,
                                        place.countryName,
                                    )
                                }
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Place,
                                    contentDescription = null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(17.dp),
                                )
                                Spacer(modifier = Modifier.width(10.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = place.name,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = colors.ink,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "%.5f, %.5f".format(Locale.getDefault(), place.lat, place.lon),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.faint,
                                    )
                                }
                            }
                            if (index != results.lastIndex) {
                                Hairline(Modifier.padding(start = 39.dp))
                            }
                        }
                    }
                }
            }

            if (savedPlaces.isNotEmpty()) {
                Spacer(modifier = Modifier.height(16.dp))
                Text(
                    text = "SAVED PLACES",
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    color = colors.faint,
                    letterSpacing = 0.7.sp,
                )
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    savedPlaces.forEach { (name, geo) ->
                        Surface(
                            onClick = { onSelect(geo, name, null, null) },
                            shape = CircleShape,
                            color = colors.field,
                            border = BorderStroke(1.dp, colors.hairline),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Place,
                                    contentDescription = null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(14.dp),
                                )
                                Spacer(modifier = Modifier.width(6.dp))
                                Text(
                                    text = name.substringAfterLast(" / "),
                                    style = MaterialTheme.typography.labelMedium,
                                    color = colors.ink,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
