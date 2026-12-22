package dev.flowlist.android.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color as AndroidColor
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.TagDto
import kotlinx.coroutines.delay
import kotlin.math.roundToInt
import org.maplibre.android.MapLibre
import org.maplibre.android.annotations.Icon
import org.maplibre.android.annotations.IconFactory
import org.maplibre.android.annotations.Marker
import org.maplibre.android.annotations.MarkerOptions
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style

private const val LIGHT_STYLE_URL = "https://tiles.openfreemap.org/styles/liberty"
private const val DARK_STYLE_URL = "https://tiles.openfreemap.org/styles/dark"

/**
 * Keyless street map (MapLibre + OpenFreeMap). Pan, pinch and double-tap are
 * native map gestures; the overlay chips match the schematic map so switching
 * between Map and Radar stays in one place.
 */
@Composable
internal fun NearbyStreetMap(
    origin: GeoDto,
    places: List<NearbyMapPlace>,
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
    val dark = colors.background.luminance() < 0.5f
    val styleUrl = if (dark) DARK_STYLE_URL else LIGHT_STYLE_URL
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    val shape = if (rounded) RoundedCornerShape(22.dp) else RoundedCornerShape(0.dp)
    val lifecycleOwner = LocalLifecycleOwner.current
    val placesState = rememberUpdatedState(places)
    val selectedTagState = rememberUpdatedState(selectedTagId)
    val onSelectState = rememberUpdatedState(onSelect)

    val mapState = remember { mutableStateOf<MapLibreMap?>(null) }
    val styleLoaded = remember { mutableStateOf(false) }
    val mapFailed = remember { mutableStateOf(false) }
    var retryNonce by remember { mutableIntStateOf(0) }
    var cameraNonce by remember { mutableIntStateOf(0) }
    val markerTags = remember { mutableMapOf<Marker, TagDto>() }
    val markersByTag = remember { mutableMapOf<String, Marker>() }
    val accentArgb = colors.accent.toArgb()
    val normalMarkerIcon = remember(context) {
        runCatching { IconFactory.getInstance(context).defaultMarker() }.getOrNull()
    }
    val selectedMarkerIcon = remember(context, accentArgb) {
        runCatching { selectedStreetMarkerIcon(context, accentArgb) }.getOrNull()
    }
    val originMarkerIcon = remember(context, accentArgb) {
        runCatching { originStreetMarkerIcon(context, accentArgb) }.getOrNull()
    }

    val mapView = remember {
        runCatching { MapLibre.getInstance(context.applicationContext) }
        val options = MapLibreMapOptions()
            .logoEnabled(false)
            .attributionEnabled(false)
            .compassEnabled(false)
            .rotateGesturesEnabled(false)
            .tiltGesturesEnabled(false)
        MapView(context, options).apply { onCreate(null) }
    }

    DisposableEffect(lifecycleOwner, mapView) {
        val observer = LifecycleEventObserver { _, event ->
            runCatching {
                when (event) {
                    Lifecycle.Event.ON_START -> mapView.onStart()
                    Lifecycle.Event.ON_RESUME -> mapView.onResume()
                    Lifecycle.Event.ON_PAUSE -> mapView.onPause()
                    Lifecycle.Event.ON_STOP -> mapView.onStop()
                    Lifecycle.Event.ON_DESTROY -> mapView.onDestroy()
                    else -> {}
                }
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        runCatching {
            when {
                lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED) -> {
                    mapView.onStart()
                    mapView.onResume()
                }
                lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED) -> {
                    mapView.onStart()
                }
            }
        }
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
            runCatching {
                mapView.onPause()
                mapView.onStop()
                mapView.onDestroy()
            }
        }
    }

    LaunchedEffect(mapState.value, retryNonce, dark) {
        val map = mapState.value ?: return@LaunchedEffect
        styleLoaded.value = false
        mapFailed.value = false
        runCatching {
            map.setStyle(Style.Builder().fromUri(styleUrl)) { _ ->
                styleLoaded.value = true
                mapFailed.value = false
            }
        }.onFailure {
            mapFailed.value = true
        }
        delay(9_000)
        if (!styleLoaded.value) mapFailed.value = true
    }

    LaunchedEffect(
        styleLoaded.value,
        dark,
        homeTagId,
        origin.lat,
        origin.lon,
        accentArgb,
        places.map { Triple(it.tag.id, it.tag.location?.lat, it.tag.location?.lon) },
    ) {
        markerTags.clear()
        markersByTag.clear()
        val map = mapState.value ?: return@LaunchedEffect
        if (!styleLoaded.value) return@LaunchedEffect
        runCatching {
            map.removeAnnotations()
            val originOptions = MarkerOptions().position(LatLng(origin.lat, origin.lon))
            originMarkerIcon?.let { originOptions.icon(it) }
            map.addMarker(originOptions)
            places.forEach { place ->
                val location = place.tag.location ?: return@forEach
                val options = MarkerOptions()
                    .position(LatLng(location.lat, location.lon))
                    .title(place.tag.name)
                    .snippet(nearbyDistanceLine(place, homeTagId))
                val icon = if (place.tag.id == selectedTagState.value) {
                    selectedMarkerIcon ?: normalMarkerIcon
                } else {
                    normalMarkerIcon
                }
                icon?.let { options.icon(it) }
                val marker = map.addMarker(options)
                markerTags[marker] = place.tag
                markersByTag[place.tag.id] = marker
            }
        }
    }

    LaunchedEffect(selectedTagId, styleLoaded.value, places.map { it.tag.id }, normalMarkerIcon, selectedMarkerIcon) {
        if (!styleLoaded.value) return@LaunchedEffect
        markersByTag.forEach { (tagId, marker) ->
            val icon = if (tagId == selectedTagId) {
                selectedMarkerIcon ?: normalMarkerIcon
            } else {
                normalMarkerIcon
            }
            icon?.let { selected ->
                runCatching { marker.setIcon(selected) }
            }
        }
    }

    LaunchedEffect(
        mapState.value,
        styleLoaded.value,
        origin.lat,
        origin.lon,
        places.map { Triple(it.tag.id, it.tag.location?.lat, it.tag.location?.lon) },
        fullMap,
        cameraNonce,
    ) {
        val map = mapState.value ?: return@LaunchedEffect
        if (!styleLoaded.value) return@LaunchedEffect
        fitStreetCamera(map, origin, places)
    }

    LaunchedEffect(selectedTagId, focusNonce, styleLoaded.value) {
        val map = mapState.value ?: return@LaunchedEffect
        if (!styleLoaded.value) return@LaunchedEffect
        val tagId = selectedTagId ?: return@LaunchedEffect
        val place = placesState.value.firstOrNull { it.tag.id == tagId } ?: return@LaunchedEffect
        val location = place.tag.location ?: return@LaunchedEffect
        runCatching {
            map.animateCamera(
                CameraUpdateFactory.newLatLng(LatLng(location.lat, location.lon)),
                320,
            )
        }
    }

    Box(
        modifier = modifier
            .observeMapTouch(onMapTouchChange)
            .clip(shape)
            .background(colors.field)
            .then(
                if (rounded) Modifier.border(1.dp, colors.hairline, shape) else Modifier,
            ),
    ) {
        AndroidView(
            factory = { _ ->
                mapView.getMapAsync { map ->
                    mapState.value = map
                    map.uiSettings.setRotateGesturesEnabled(false)
                    map.uiSettings.setTiltGesturesEnabled(false)
                    map.uiSettings.setCompassEnabled(false)
                    map.uiSettings.setAttributionEnabled(false)
                    map.uiSettings.setLogoEnabled(false)
                    map.setOnMarkerClickListener { marker ->
                        markerTags[marker]?.let { tag -> onSelectState.value(tag) }
                        false
                    }
                    map.setOnInfoWindowClickListener { marker ->
                        markerTags[marker]?.let { tag -> onSelectState.value(tag) }
                        true
                    }
                    map.addOnMapClickListener { false }
                }
                mapView
            },
            modifier = Modifier.fillMaxSize(),
        )

        val selectedPlace = places.firstOrNull { it.tag.id == selectedTagId }

        // Loading or failed style: keep the offline radar one tap away.
        if (!styleLoaded.value) {
            Box(
                modifier = Modifier.fillMaxSize().background(colors.field.copy(alpha = 0.82f)),
                contentAlignment = Alignment.Center,
            ) {
                if (mapFailed.value) {
                    Column(
                        modifier = Modifier.padding(horizontal = 24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(
                            text = "Map couldn't load",
                            style = MaterialTheme.typography.titleSmall,
                            color = colors.ink,
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = "Check your connection, or use the offline radar view.",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.faint,
                            textAlign = TextAlign.Center,
                        )
                        Spacer(modifier = Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            MapChip(
                                label = "Retry",
                                selected = true,
                                contentDescription = "Retry loading the map",
                                onClick = { retryNonce += 1 },
                            )
                            MapChip(
                                label = "Use radar",
                                selected = false,
                                contentDescription = "Switch to the offline radar map",
                                onClick = { onMapKindChange(NearbyMapKind.Radar) },
                            )
                        }
                    }
                } else {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(22.dp),
                            strokeWidth = 2.dp,
                            color = colors.accent,
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        Text(
                            text = "Loading map…",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.faint,
                        )
                    }
                }
            }
        }

        Row(
            modifier = Modifier.align(Alignment.TopStart).padding(10.dp),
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
        Box(modifier = Modifier.align(Alignment.TopCenter).padding(top = 10.dp)) {
            MapChip(
                label = "Radar",
                selected = false,
                contentDescription = "Switch to the offline radar map",
                onClick = { onMapKindChange(NearbyMapKind.Radar) },
            )
        }
        Box(modifier = Modifier.align(Alignment.TopEnd).padding(10.dp)) {
            MapChip(
                label = if (fullMap) "Show list" else "Full map",
                selected = false,
                contentDescription = if (fullMap) "Show the nearby list" else "Expand the map",
                onClick = { onFullMapChange(!fullMap) },
            )
        }

        Row(
            modifier = Modifier.align(Alignment.BottomStart).padding(10.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            MapIconButton(
                text = "−",
                contentDescription = "Zoom out",
                onClick = {
                    mapState.value?.let { map ->
                        runCatching { map.animateCamera(CameraUpdateFactory.zoomOut(), 250) }
                    }
                },
            )
            MapIconButton(
                text = "+",
                contentDescription = "Zoom in",
                onClick = {
                    mapState.value?.let { map ->
                        runCatching { map.animateCamera(CameraUpdateFactory.zoomIn(), 250) }
                    }
                },
            )
            MapIconButton(
                contentDescription = "Recenter the map on nearby places",
                onClick = { cameraNonce += 1 },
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

        // Attribution is always visible on the street map.
        Text(
            text = "© OpenStreetMap · OpenFreeMap",
            style = MaterialTheme.typography.labelSmall.copy(fontSize = 9.sp),
            fontWeight = FontWeight.Medium,
            color = colors.faint,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 2.dp)
                .clip(CircleShape)
                .background(colors.sheet.copy(alpha = 0.78f))
                .clickable { uriHandler.openUri("https://openfreemap.org") }
                .padding(horizontal = 6.dp, vertical = 1.dp),
        )
    }
}

/**
 * The default MapLibre marker tinted to the Flowlist accent with a white halo,
 * so the selected pin stands out on both light and dark street maps.
 */
private fun originStreetMarkerIcon(context: Context, accent: Int): Icon {
    val factory = IconFactory.getInstance(context)
    val density = context.resources.displayMetrics.density
    val size = (28f * density).roundToInt().coerceAtLeast(28)
    val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val canvas = android.graphics.Canvas(bitmap)
    val center = size / 2f
    val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
    paint.color = AndroidColor.WHITE
    canvas.drawCircle(center, center, size * 0.44f, paint)
    paint.color = accent
    canvas.drawCircle(center, center, size * 0.31f, paint)
    paint.color = AndroidColor.WHITE
    canvas.drawCircle(center, center, size * 0.10f, paint)
    return factory.fromBitmap(bitmap)
}

private fun selectedStreetMarkerIcon(context: Context, accent: Int): Icon {
    val factory = IconFactory.getInstance(context)
    val base = factory.defaultMarker()
    val source = base.bitmap
    val width = source.width
    val height = source.height
    val src = IntArray(width * height)
    source.getPixels(src, 0, width, 0, 0, width, height)
    val alpha = IntArray(width * height) { AndroidColor.alpha(src[it]) }
    val out = IntArray(width * height)
    val radius = 2
    for (y in 0 until height) {
        for (x in 0 until width) {
            val index = y * width + x
            val p = src[index]
            val a = alpha[index]
            if (a > 0) {
                val r = AndroidColor.red(p)
                val g = AndroidColor.green(p)
                val b = AndroidColor.blue(p)
                val maxC = maxOf(r, g, b)
                val minC = minOf(r, g, b)
                val neutral = maxC - minC < 22
                val rgb = when {
                    // The neutral white center becomes the accent dot.
                    neutral && maxC > 200 -> accent
                    // Leave the soft gray drop shadow neutral.
                    neutral -> p
                    // Red fill becomes a white pin body; the darker rim and
                    // center ring take the accent, so a selected pin is
                    // clearly different from the default red pin even when
                    // the app accent is red.
                    (r * 299 + g * 587 + b * 114) / 1000 > 95 -> 0x00FFFFFF
                    else -> accent
                }
                out[index] = (a shl 24) or (rgb and 0x00FFFFFF)
            } else {
                var maxAlpha = 0
                for (dy in -radius..radius) {
                    val ny = y + dy
                    if (ny !in 0 until height) continue
                    for (dx in -radius..radius) {
                        val nx = x + dx
                        if (nx !in 0 until width) continue
                        val na = alpha[ny * width + nx]
                        if (na > maxAlpha) maxAlpha = na
                    }
                }
                if (maxAlpha > 24) {
                    val glow = minOf(150, maxAlpha)
                    out[index] = (glow shl 24) or (accent and 0x00FFFFFF)
                }
            }
        }
    }
    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    bitmap.setPixels(out, 0, width, 0, 0, width, height)
    return factory.fromBitmap(bitmap)
}

private fun fitStreetCamera(
    map: MapLibreMap,
    origin: GeoDto,
    places: List<NearbyMapPlace>,
) {
    val points = buildList {
        add(LatLng(origin.lat, origin.lon))
        places.forEach { place ->
            place.tag.location?.let { add(LatLng(it.lat, it.lon)) }
        }
    }
    // Move immediately so a following selected-pin centering animation starts
    // from the fitted zoom instead of cancelling a bounds animation mid-flight.
    runCatching {
        if (points.size <= 1 || points.all { it.latitude == points[0].latitude && it.longitude == points[0].longitude }) {
            map.moveCamera(CameraUpdateFactory.newLatLngZoom(LatLng(origin.lat, origin.lon), 14.0))
        } else {
            val bounds = LatLngBounds.Builder().includes(points).build()
            map.moveCamera(CameraUpdateFactory.newLatLngBounds(bounds, 72))
        }
    }.onFailure {
        runCatching {
            map.moveCamera(CameraUpdateFactory.newLatLngZoom(LatLng(origin.lat, origin.lon), 12.0))
        }
    }
}
