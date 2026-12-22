package dev.flowlist.android

import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.ui.NearbyMapPlace
import dev.flowlist.android.ui.RadarLabelItem
import dev.flowlist.android.ui.RadarLabelObstacle
import dev.flowlist.android.ui.ScreenPoint
import dev.flowlist.android.ui.fitMap
import dev.flowlist.android.ui.formatNearbyDistance
import dev.flowlist.android.ui.mapScreenPoint
import dev.flowlist.android.ui.mercatorPoint
import dev.flowlist.android.ui.nearbyDistanceLine
import dev.flowlist.android.ui.niceRingStepKm
import dev.flowlist.android.ui.pixelsPerKm
import dev.flowlist.android.ui.radarLabelPositions
import dev.flowlist.android.ui.ringDistancesKm
import dev.flowlist.android.ui.scopeAllPlaces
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

    @Test
    fun nearby_distance_line_names_home_and_here() {
        val home = NearbyMapPlace(TagDto(id = "home", name = "Edlapadu"), 0.0, 2)
        val here = NearbyMapPlace(TagDto(id = "other", name = "Guntur"), 0.0, 0)
        val away = NearbyMapPlace(TagDto(id = "far", name = "Field"), 0.053, 1)
        assertEquals("At home · 2 tasks", nearbyDistanceLine(home, "home"))
        assertEquals("Here · 0 tasks", nearbyDistanceLine(here, "home"))
        assertEquals("53 m away · 1 task", nearbyDistanceLine(away, "home"))
    }

    @Test
    fun all_places_stays_in_the_origin_country_or_falls_back_to_a_regional_radius() {
        val india = TagDto(id = "in", name = "India tag")
        val chinaNear = TagDto(id = "cn-near", name = "Beijing trip")
        val chinaFar = TagDto(id = "cn-far", name = "Shanghai office")
        val unknownNear = TagDto(id = "unknown-near", name = "Unresolved nearby")
        val unknownFar = TagDto(id = "unknown-far", name = "Unresolved far")
        val located = listOf(
            india to 100.0,
            chinaNear to 900.0,
            chinaFar to 2800.0,
            unknownNear to 1200.0,
            unknownFar to 2500.0,
        )
        val countries = mapOf(
            "in" to "IN",
            "cn-near" to "CN",
            "cn-far" to "CN",
            "unknown-near" to null,
            "unknown-far" to null,
        )
        // Same country wins even beyond the fallback radius; another known
        // country is dropped even when close.
        assertEquals(
            listOf("cn-near", "cn-far", "unknown-near"),
            scopeAllPlaces(located, "CN", countries).map { it.first.id },
        )
        // Without country metadata, only the country-sized neighbourhood stays.
        assertEquals(
            listOf("in", "cn-near", "unknown-near"),
            scopeAllPlaces(located, null, emptyMap()).map { it.first.id },
        )
    }

    @Test
    fun radar_name_moves_when_a_pin_blocks_the_spot_below() {
        val anchor = ScreenPoint(100f, 100f)
        val blocker = ScreenPoint(100f, 150f)
        val pinHalf = 20f
        val gap = 5f
        val height = 22f
        val width = 60f
        val pins = listOf(anchor, blocker).map { p ->
            RadarLabelObstacle(p.x - pinHalf, p.y - pinHalf, p.x + pinHalf, p.y + pinHalf)
        }
        val positions = radarLabelPositions(
            items = listOf(RadarLabelItem("a", anchor, width)),
            height = height,
            pinHalf = pinHalf,
            gap = gap,
            bounds = RadarLabelObstacle(0f, 50f, 300f, 250f),
            pins = pins,
        )
        val pos = positions.getValue("a")
        val preferredTop = anchor.y + pinHalf + gap
        assertTrue(pos.y != preferredTop || pos.x != anchor.x - width / 2f)
        val rect = RadarLabelObstacle(pos.x, pos.y, pos.x + width, pos.y + height)
        pins.forEach { pin ->
            val overlapW = minOf(rect.right, pin.right) - maxOf(rect.left, pin.left)
            val overlapH = minOf(rect.bottom, pin.bottom) - maxOf(rect.top, pin.top)
            assertTrue(overlapW <= 0f || overlapH <= 0f)
        }
    }

    @Test
    fun radar_names_do_not_overlap_each_other() {
        val items = listOf(
            RadarLabelItem("a", ScreenPoint(100f, 100f), 60f),
            RadarLabelItem("b", ScreenPoint(120f, 100f), 70f),
        )
        val pins = items.map { item ->
            RadarLabelObstacle(
                item.point.x - 20f,
                item.point.y - 20f,
                item.point.x + 20f,
                item.point.y + 20f,
            )
        }
        val positions = radarLabelPositions(
            items = items,
            height = 22f,
            pinHalf = 20f,
            gap = 5f,
            bounds = RadarLabelObstacle(0f, 50f, 320f, 250f),
            pins = pins,
        )
        val rects = items.map { item ->
            val pos = positions.getValue(item.tagId)
            RadarLabelObstacle(pos.x, pos.y, pos.x + item.width, pos.y + 22f)
        }
        val w = minOf(rects[0].right, rects[1].right) - maxOf(rects[0].left, rects[1].left)
        val h = minOf(rects[0].bottom, rects[1].bottom) - maxOf(rects[0].top, rects[1].top)
        assertTrue(w <= 0f || h <= 0f)
    }
}
