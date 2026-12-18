package dev.flowlist.android

import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.ui.fitMap
import dev.flowlist.android.ui.formatNearbyDistance
import dev.flowlist.android.ui.mapScreenPoint
import dev.flowlist.android.ui.mercatorPoint
import dev.flowlist.android.ui.niceRingStepKm
import dev.flowlist.android.ui.pixelsPerKm
import dev.flowlist.android.ui.ringDistancesKm
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NearbyMapTest {
    @Test
    fun mercator_keeps_north_up_and_east_right() {
        val origin = mercatorPoint(0.0, 0.0)
        val north = mercatorPoint(1.0, 0.0)
        val east = mercatorPoint(0.0, 1.0)
        assertTrue(north.y > origin.y)
        assertEquals(origin.x, north.x, 1e-9)
        assertTrue(east.x > origin.x)
        assertEquals(origin.y, east.y, 1e-9)
    }

    @Test
    fun fit_centres_points_and_projects_east_right_north_up() {
        val origin = GeoDto(0.0, 0.0)
        val east = GeoDto(0.0, 0.001)
        val north = GeoDto(0.001, 0.0)
        val fit = fitMap(listOf(origin, east, north), widthPx = 400f, heightPx = 300f, paddingPx = 30f)
        val originPoint = mapScreenPoint(origin.lat, origin.lon, fit, 1f, 0f, 0f, 400f, 300f)
        val eastPoint = mapScreenPoint(east.lat, east.lon, fit, 1f, 0f, 0f, 400f, 300f)
        val northPoint = mapScreenPoint(north.lat, north.lon, fit, 1f, 0f, 0f, 400f, 300f)
        assertTrue(eastPoint.x > originPoint.x)
        assertTrue(northPoint.y < originPoint.y)
        assertEquals(originPoint.x, northPoint.x, 0.001f)
        assertEquals(originPoint.y, eastPoint.y, 0.001f)
        assertTrue(originPoint.x in 30f..370f)
        assertTrue(eastPoint.x in 30f..370f)
        assertTrue(northPoint.y in 30f..270f)
        assertTrue(originPoint.y in 30f..270f)
    }

    @Test
    fun zoom_doubles_distance_from_viewport_centre_and_pan_shifts() {
        val origin = GeoDto(0.0, 0.0)
        val east = GeoDto(0.0, 0.002)
        val fit = fitMap(listOf(origin, east), 400f, 300f, 30f)
        val base = mapScreenPoint(east.lat, east.lon, fit, 1f, 0f, 0f, 400f, 300f)
        val zoomed = mapScreenPoint(east.lat, east.lon, fit, 2f, 0f, 0f, 400f, 300f)
        val dx = base.x - 200f
        val zoomDx = zoomed.x - 200f
        assertEquals(dx * 2f, zoomDx, 0.01f)
        val panned = mapScreenPoint(east.lat, east.lon, fit, 1f, 25f, -10f, 400f, 300f)
        assertEquals(base.x + 25f, panned.x, 0.01f)
        assertEquals(base.y - 10f, panned.y, 0.01f)
    }

    @Test
    fun pixels_per_km_scales_with_zoom_and_latitude() {
        val origin = GeoDto(0.0, 0.0)
        val tag = GeoDto(0.0, 0.001)
        val fit = fitMap(listOf(origin, tag), 500f, 500f, 30f)
        val atEquator = pixelsPerKm(fit, 1f, 0.0)
        assertEquals(atEquator * 2.0, pixelsPerKm(fit, 2f, 0.0), 1e-6)
        assertTrue(pixelsPerKm(fit, 1f, 60.0) > atEquator)
    }

    @Test
    fun ring_steps_use_nice_intervals_and_distance_wording() {
        assertEquals(20.0, niceRingStepKm(50.0), 1e-9)
        assertEquals(2.0, niceRingStepKm(5.0), 1e-9)
        assertEquals(0.2, niceRingStepKm(0.5), 1e-9)
        assertEquals(listOf(20.0, 40.0), ringDistancesKm(50.0))
        assertEquals("1 m", formatNearbyDistance(0.0004))
        assertEquals("500 m", formatNearbyDistance(0.5))
        assertEquals("1.2 km", formatNearbyDistance(1.2))
        assertEquals("15 km", formatNearbyDistance(15.4))
        assertEquals("here", formatNearbyDistance(0.0))
    }
}
