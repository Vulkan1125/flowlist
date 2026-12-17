package dev.flowlist.android.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp
import java.util.concurrent.ConcurrentHashMap

/// One vector path copied from the Mac icon set (`crates/flowlist/src/gui/icons.rs`).
internal data class ProjectIconPath(
    val data: String,
    val filled: Boolean,
    val stroked: Boolean,
)

/// Project glyphs are built from the exact Lucide paths the Mac draws, so the
/// same project looks identical on both platforms (including the Apple mark).
internal val projectIconPaths: Map<String, List<ProjectIconPath>> = mapOf(
    "analytics" to listOf(
        ProjectIconPath("M21 12c.552 0 1.005-.449.95-.998a10 10 0 0 0-8.953-8.951c-.55-.055-.998.398-.998.95v8a1 1 0 0 0 1 1z", filled = false, stroked = true),
        ProjectIconPath("M21.21 15.89A10 10 0 1 1 8 2.83", filled = false, stroked = true),
    ),
    "apple" to listOf(
        ProjectIconPath("M12 20.94c1.5 0 2.75 1.06 4 1.06 3 0 6-8 6-12.22A4.91 4.91 0 0 0 17 5c-2.22 0-4 1.44-5 2-1-.56-2.78-2-5-2a4.9 4.9 0 0 0-5 4.78C2 14 5 22 8 22c1.25 0 2.5-1.06 4-1.06Z", filled = false, stroked = true),
        ProjectIconPath("M10 2c1 .5 2 2 2 5", filled = false, stroked = true),
    ),
    "basketball" to listOf(
        ProjectIconPath("M 2 12 a 10 10 0 1 0 20 0 a 10 10 0 1 0 -20 0 Z", filled = false, stroked = true),
        ProjectIconPath("M19.13 5.09C15.22 9.14 10 10.44 2.25 10.94", filled = false, stroked = true),
        ProjectIconPath("M21.75 12.84c-6.62-1.41-12.14 1-16.38 6.32", filled = false, stroked = true),
        ProjectIconPath("M8.56 2.75c4.37 6 6 9.42 8 17.72", filled = false, stroked = true),
    ),
    "beach_ball" to listOf(
        ProjectIconPath("M11.1 7.1a16.55 16.55 0 0 1 10.9 4", filled = false, stroked = true),
        ProjectIconPath("M12 12a12.6 12.6 0 0 1-8.7 5", filled = false, stroked = true),
        ProjectIconPath("M16.8 13.6a16.55 16.55 0 0 1-9 7.5", filled = false, stroked = true),
        ProjectIconPath("M20.7 17a12.8 12.8 0 0 0-8.7-5 13.3 13.3 0 0 1 0-10", filled = false, stroked = true),
        ProjectIconPath("M6.3 3.8a16.55 16.55 0 0 0 1.9 11.5", filled = false, stroked = true),
        ProjectIconPath("M 2 12 a 10 10 0 1 0 20 0 a 10 10 0 1 0 -20 0 Z", filled = false, stroked = true),
    ),
    "bitcoin" to listOf(
        ProjectIconPath("M11.767 19.089c4.924.868 6.14-6.025 1.216-6.894m-1.216 6.894L5.86 18.047m5.908 1.042-.347 1.97m1.563-8.864c4.924.869 6.14-6.025 1.215-6.893m-1.215 6.893-3.94-.694m5.155-6.2L8.29 4.26m5.908 1.042.348-1.97M7.48 20.364l3.126-17.727", filled = false, stroked = true),
    ),
    "book" to listOf(
        ProjectIconPath("M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20", filled = false, stroked = true),
    ),
    "book_open" to listOf(
        ProjectIconPath("M12 7v14", filled = false, stroked = true),
        ProjectIconPath("M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z", filled = false, stroked = true),
    ),
    "briefcase" to listOf(
        ProjectIconPath("M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16", filled = false, stroked = true),
        ProjectIconPath("M 4 6 H 20 A 2 2 0 0 1 22 8 V 18 A 2 2 0 0 1 20 20 H 4 A 2 2 0 0 1 2 18 V 8 A 2 2 0 0 1 4 6 Z", filled = false, stroked = true),
    ),
    "cake" to listOf(
        ProjectIconPath("M20 21v-8a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8", filled = false, stroked = true),
        ProjectIconPath("M4 16s.5-1 2-1 2.5 2 4 2 2.5-2 4-2 2.5 2 4 2 2-1 2-1", filled = false, stroked = true),
        ProjectIconPath("M2 21h20", filled = false, stroked = true),
        ProjectIconPath("M7 8v3", filled = false, stroked = true),
        ProjectIconPath("M12 8v3", filled = false, stroked = true),
        ProjectIconPath("M17 8v3", filled = false, stroked = true),
        ProjectIconPath("M7 4h.01", filled = false, stroked = true),
        ProjectIconPath("M12 4h.01", filled = false, stroked = true),
        ProjectIconPath("M17 4h.01", filled = false, stroked = true),
    ),
    "checklist" to listOf(
        ProjectIconPath("m3 17 2 2 4-4", filled = false, stroked = true),
        ProjectIconPath("m3 7 2 2 4-4", filled = false, stroked = true),
        ProjectIconPath("M13 6h8", filled = false, stroked = true),
        ProjectIconPath("M13 12h8", filled = false, stroked = true),
        ProjectIconPath("M13 18h8", filled = false, stroked = true),
    ),
    "clock" to listOf(
        ProjectIconPath("M 2 12 a 10 10 0 1 0 20 0 a 10 10 0 1 0 -20 0 Z", filled = false, stroked = true),
        ProjectIconPath("M 12 6 L 12 12 L 16 14", filled = false, stroked = true),
    ),
    "code" to listOf(
        ProjectIconPath("m16 18 6-6-6-6", filled = false, stroked = true),
        ProjectIconPath("m8 6-6 6 6 6", filled = false, stroked = true),
    ),
    "coffee" to listOf(
        ProjectIconPath("M10 2v2", filled = false, stroked = true),
        ProjectIconPath("M14 2v2", filled = false, stroked = true),
        ProjectIconPath("M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1", filled = false, stroked = true),
        ProjectIconPath("M6 2v2", filled = false, stroked = true),
    ),
    "document" to listOf(
        ProjectIconPath("M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z", filled = false, stroked = true),
        ProjectIconPath("M14 2v4a2 2 0 0 0 2 2h4", filled = false, stroked = true),
        ProjectIconPath("M10 9H8", filled = false, stroked = true),
        ProjectIconPath("M16 13H8", filled = false, stroked = true),
        ProjectIconPath("M16 17H8", filled = false, stroked = true),
    ),
    "dog" to listOf(
        ProjectIconPath("M11.25 16.25h1.5L12 17z", filled = false, stroked = true),
        ProjectIconPath("M16 14v.5", filled = false, stroked = true),
        ProjectIconPath("M4.42 11.247A13.152 13.152 0 0 0 4 14.556C4 18.728 7.582 21 12 21s8-2.272 8-6.444a11.702 11.702 0 0 0-.493-3.309", filled = false, stroked = true),
        ProjectIconPath("M8 14v.5", filled = false, stroked = true),
        ProjectIconPath("M8.5 8.5c-.384 1.05-1.083 2.028-2.344 2.5-1.931.722-3.576-.297-3.656-1-.113-.994 1.177-6.53 4-7 1.923-.321 3.651.845 3.651 2.235A7.497 7.497 0 0 1 14 5.277c0-1.39 1.844-2.598 3.767-2.277 2.823.47 4.113 6.006 4 7-.08.703-1.725 1.722-3.656 1-1.261-.472-1.855-1.45-2.239-2.5", filled = false, stroked = true),
    ),
    "euro" to listOf(
        ProjectIconPath("M4 10h12", filled = false, stroked = true),
        ProjectIconPath("M4 14h9", filled = false, stroked = true),
        ProjectIconPath("M19 6a7.7 7.7 0 0 0-5.2-2A7.9 7.9 0 0 0 6 12c0 4.4 3.5 8 7.8 8 2 0 3.8-.7 5.2-2", filled = false, stroked = true),
    ),
    "flag" to listOf(
        ProjectIconPath("M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z", filled = false, stroked = true),
        ProjectIconPath("M4 22v-7", filled = false, stroked = true),
    ),
    "flask" to listOf(
        ProjectIconPath("M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2", filled = false, stroked = true),
        ProjectIconPath("M6.453 15h11.094", filled = false, stroked = true),
        ProjectIconPath("M8.5 2h7", filled = false, stroked = true),
    ),
    "folder" to listOf(
        ProjectIconPath("M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z", filled = false, stroked = true),
    ),
    "franc" to listOf(
        ProjectIconPath("M10 21V3h8", filled = false, stroked = true),
        ProjectIconPath("M6 16h9", filled = false, stroked = true),
        ProjectIconPath("M10 9.5h7", filled = false, stroked = true),
    ),
    "garden" to listOf(
        ProjectIconPath("M2 22v-5l5-5 5 5-5 5z", filled = false, stroked = true),
        ProjectIconPath("M9.5 14.5 16 8", filled = false, stroked = true),
        ProjectIconPath("m17 2 5 5-.5.5a3.53 3.53 0 0 1-5 0s0 0 0 0a3.53 3.53 0 0 1 0-5L17 2", filled = false, stroked = true),
    ),
    "gift" to listOf(
        ProjectIconPath("M 4 8 H 20 A 1 1 0 0 1 21 9 V 11 A 1 1 0 0 1 20 12 H 4 A 1 1 0 0 1 3 11 V 9 A 1 1 0 0 1 4 8 Z", filled = false, stroked = true),
        ProjectIconPath("M12 8v13", filled = false, stroked = true),
        ProjectIconPath("M19 12v7a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-7", filled = false, stroked = true),
        ProjectIconPath("M7.5 8a2.5 2.5 0 0 1 0-5A4.8 8 0 0 1 12 8a4.8 8 0 0 1 4.5-5 2.5 2.5 0 0 1 0 5", filled = false, stroked = true),
    ),
    "growth" to listOf(
        ProjectIconPath("M3 3v16a2 2 0 0 0 2 2h16", filled = false, stroked = true),
        ProjectIconPath("m19 9-5 5-4-4-3 3", filled = false, stroked = true),
    ),
    "hash" to listOf(
        ProjectIconPath("M 4 9 L 20 9", filled = false, stroked = true),
        ProjectIconPath("M 4 15 L 20 15", filled = false, stroked = true),
        ProjectIconPath("M 10 3 L 8 21", filled = false, stroked = true),
        ProjectIconPath("M 16 3 L 14 21", filled = false, stroked = true),
    ),
    "heart" to listOf(
        ProjectIconPath("M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z", filled = false, stroked = true),
    ),
    "home" to listOf(
        ProjectIconPath("M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8", filled = false, stroked = true),
        ProjectIconPath("M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z", filled = false, stroked = true),
    ),
    "laptop" to listOf(
        ProjectIconPath("M20 16V7a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v9m16 0H4m16 0 1.28 2.55a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L4 16", filled = false, stroked = true),
    ),
    "lightbulb" to listOf(
        ProjectIconPath("M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5", filled = false, stroked = true),
        ProjectIconPath("M9 18h6", filled = false, stroked = true),
        ProjectIconPath("M10 22h4", filled = false, stroked = true),
    ),
    "lira" to listOf(
        ProjectIconPath("M15 4 5 9", filled = false, stroked = true),
        ProjectIconPath("m15 8.5-10 5", filled = false, stroked = true),
        ProjectIconPath("M18 12a9 9 0 0 1-9 9V3", filled = false, stroked = true),
    ),
    "mail" to listOf(
        ProjectIconPath("M 4 4 H 20 A 2 2 0 0 1 22 6 V 18 A 2 2 0 0 1 20 20 H 4 A 2 2 0 0 1 2 18 V 6 A 2 2 0 0 1 4 4 Z", filled = false, stroked = true),
        ProjectIconPath("m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7", filled = false, stroked = true),
    ),
    "money" to listOf(
        ProjectIconPath("M 12 2 L 12 22", filled = false, stroked = true),
        ProjectIconPath("M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6", filled = false, stroked = true),
    ),
    "moon" to listOf(
        ProjectIconPath("M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z", filled = false, stroked = true),
    ),
    "paintbrush" to listOf(
        ProjectIconPath("m14.622 17.897-10.68-2.913", filled = false, stroked = true),
        ProjectIconPath("M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0z", filled = false, stroked = true),
        ProjectIconPath("M9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15", filled = false, stroked = true),
    ),
    "palette" to listOf(
        ProjectIconPath("M 13 6.5 a 0.5 0.5 0 1 0 1 0 a 0.5 0.5 0 1 0 -1 0 Z", filled = true, stroked = true),
        ProjectIconPath("M 17 10.5 a 0.5 0.5 0 1 0 1 0 a 0.5 0.5 0 1 0 -1 0 Z", filled = true, stroked = true),
        ProjectIconPath("M 8 7.5 a 0.5 0.5 0 1 0 1 0 a 0.5 0.5 0 1 0 -1 0 Z", filled = true, stroked = true),
        ProjectIconPath("M 6 12.5 a 0.5 0.5 0 1 0 1 0 a 0.5 0.5 0 1 0 -1 0 Z", filled = true, stroked = true),
        ProjectIconPath("M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z", filled = false, stroked = true),
    ),
    "person" to listOf(
        ProjectIconPath("M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2", filled = false, stroked = true),
        ProjectIconPath("M 8 7 a 4 4 0 1 0 8 0 a 4 4 0 1 0 -8 0 Z", filled = false, stroked = true),
    ),
    "phone" to listOf(
        ProjectIconPath("M 7 2 H 17 A 2 2 0 0 1 19 4 V 20 A 2 2 0 0 1 17 22 H 7 A 2 2 0 0 1 5 20 V 4 A 2 2 0 0 1 7 2 Z", filled = false, stroked = true),
        ProjectIconPath("M12 18h.01", filled = false, stroked = true),
    ),
    "pill" to listOf(
        ProjectIconPath("m10.5 20.5 10-10a4.95 4.95 0 1 0-7-7l-10 10a4.95 4.95 0 1 0 7 7Z", filled = false, stroked = true),
        ProjectIconPath("m8.5 8.5 7 7", filled = false, stroked = true),
    ),
    "pin" to listOf(
        ProjectIconPath("M12 17v5", filled = false, stroked = true),
        ProjectIconPath("M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z", filled = false, stroked = true),
    ),
    "pizza" to listOf(
        ProjectIconPath("m12 14-1 1", filled = false, stroked = true),
        ProjectIconPath("m13.75 18.25-1.25 1.42", filled = false, stroked = true),
        ProjectIconPath("M17.775 5.654a15.68 15.68 0 0 0-12.121 12.12", filled = false, stroked = true),
        ProjectIconPath("M18.8 9.3a1 1 0 0 0 2.1 7.7", filled = false, stroked = true),
        ProjectIconPath("M21.964 20.732a1 1 0 0 1-1.232 1.232l-18-5a1 1 0 0 1-.695-1.232A19.68 19.68 0 0 1 15.732 2.037a1 1 0 0 1 1.232.695z", filled = false, stroked = true),
    ),
    "plane" to listOf(
        ProjectIconPath("M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z", filled = false, stroked = true),
    ),
    "podcast" to listOf(
        ProjectIconPath("M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z", filled = false, stroked = true),
        ProjectIconPath("M19 10v2a7 7 0 0 1-14 0v-2", filled = false, stroked = true),
        ProjectIconPath("M 12 19 L 12 22", filled = false, stroked = true),
    ),
    "pound" to listOf(
        ProjectIconPath("M18 7c0-5.333-8-5.333-8 0", filled = false, stroked = true),
        ProjectIconPath("M10 7v14", filled = false, stroked = true),
        ProjectIconPath("M6 21h12", filled = false, stroked = true),
        ProjectIconPath("M6 13h10", filled = false, stroked = true),
    ),
    "project" to listOf(
        ProjectIconPath("M 5 3 H 19 A 2 2 0 0 1 21 5 V 19 A 2 2 0 0 1 19 21 H 5 A 2 2 0 0 1 3 19 V 5 A 2 2 0 0 1 5 3 Z", filled = false, stroked = true),
        ProjectIconPath("M8 7v7", filled = false, stroked = true),
        ProjectIconPath("M12 7v4", filled = false, stroked = true),
        ProjectIconPath("M16 7v9", filled = false, stroked = true),
    ),
    "puzzle" to listOf(
        ProjectIconPath("M15.39 4.39a1 1 0 0 0 1.68-.474 2.5 2.5 0 1 1 3.014 3.015 1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474 2.5 2.5 0 1 0-3.014 3.015 1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474 2.5 2.5 0 1 1-3.014-3.015 1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474 2.5 2.5 0 1 0 3.014-3.015 1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z", filled = false, stroked = true),
    ),
    "record" to listOf(
        ProjectIconPath("M 2 12 a 10 10 0 1 0 20 0 a 10 10 0 1 0 -20 0 Z", filled = false, stroked = true),
        ProjectIconPath("M 10 12 a 2 2 0 1 0 4 0 a 2 2 0 1 0 -4 0 Z", filled = false, stroked = true),
    ),
    "rocket" to listOf(
        ProjectIconPath("M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z", filled = false, stroked = true),
        ProjectIconPath("m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z", filled = false, stroked = true),
        ProjectIconPath("M9 12H4s.55-3.03 2-4c1.62-1.08 5 0 5 0", filled = false, stroked = true),
        ProjectIconPath("M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5", filled = false, stroked = true),
    ),
    "ruble" to listOf(
        ProjectIconPath("M6 11h8a4 4 0 0 0 0-8H9v18", filled = false, stroked = true),
        ProjectIconPath("M6 15h8", filled = false, stroked = true),
    ),
    "rupee" to listOf(
        ProjectIconPath("M6 3h12", filled = false, stroked = true),
        ProjectIconPath("M6 8h12", filled = false, stroked = true),
        ProjectIconPath("m6 13 8.5 8", filled = false, stroked = true),
        ProjectIconPath("M6 13h3", filled = false, stroked = true),
        ProjectIconPath("M9 13c6.667 0 6.667-10 0-10", filled = false, stroked = true),
    ),
    "smile" to listOf(
        ProjectIconPath("M 2 12 a 10 10 0 1 0 20 0 a 10 10 0 1 0 -20 0 Z", filled = false, stroked = true),
        ProjectIconPath("M8 14s1.5 2 4 2 4-2 4-2", filled = false, stroked = true),
        ProjectIconPath("M 9 9 L 9.01 9", filled = false, stroked = true),
        ProjectIconPath("M 15 9 L 15.01 9", filled = false, stroked = true),
    ),
    "sofa" to listOf(
        ProjectIconPath("M20 9V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v3", filled = false, stroked = true),
        ProjectIconPath("M2 16a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-5a2 2 0 0 0-4 0v1.5a.5.5 0 0 1-.5.5h-11a.5.5 0 0 1-.5-.5V11a2 2 0 0 0-4 0z", filled = false, stroked = true),
        ProjectIconPath("M4 18v2", filled = false, stroked = true),
        ProjectIconPath("M20 18v2", filled = false, stroked = true),
        ProjectIconPath("M12 4v9", filled = false, stroked = true),
    ),
    "sparkles" to listOf(
        ProjectIconPath("M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z", filled = false, stroked = true),
        ProjectIconPath("M20 3v4", filled = false, stroked = true),
        ProjectIconPath("M22 5h-4", filled = false, stroked = true),
        ProjectIconPath("M4 17v2", filled = false, stroked = true),
        ProjectIconPath("M5 18H3", filled = false, stroked = true),
    ),
    "square" to listOf(
        ProjectIconPath("M 5 3 H 19 A 2 2 0 0 1 21 5 V 19 A 2 2 0 0 1 19 21 H 5 A 2 2 0 0 1 3 19 V 5 A 2 2 0 0 1 5 3 Z", filled = false, stroked = true),
    ),
    "star" to listOf(
        ProjectIconPath("M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z", filled = false, stroked = true),
    ),
    "stethoscope" to listOf(
        ProjectIconPath("M11 2v2", filled = false, stroked = true),
        ProjectIconPath("M5 2v2", filled = false, stroked = true),
        ProjectIconPath("M5 3H4a2 2 0 0 0-2 2v4a6 6 0 0 0 12 0V5a2 2 0 0 0-2-2h-1", filled = false, stroked = true),
        ProjectIconPath("M8 15a6 6 0 0 0 12 0v-3", filled = false, stroked = true),
        ProjectIconPath("M 18 10 a 2 2 0 1 0 4 0 a 2 2 0 1 0 -4 0 Z", filled = false, stroked = true),
    ),
    "study" to listOf(
        ProjectIconPath("M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z", filled = false, stroked = true),
        ProjectIconPath("M22 10v6", filled = false, stroked = true),
        ProjectIconPath("M6 12.5V16a6 3 0 0 0 12 0v-3.5", filled = false, stroked = true),
    ),
    "sun" to listOf(
        ProjectIconPath("M 8 12 a 4 4 0 1 0 8 0 a 4 4 0 1 0 -8 0 Z", filled = false, stroked = true),
        ProjectIconPath("M12 2v2", filled = false, stroked = true),
        ProjectIconPath("M12 20v2", filled = false, stroked = true),
        ProjectIconPath("m4.93 4.93 1.41 1.41", filled = false, stroked = true),
        ProjectIconPath("m17.66 17.66 1.41 1.41", filled = false, stroked = true),
        ProjectIconPath("M2 12h2", filled = false, stroked = true),
        ProjectIconPath("M20 12h2", filled = false, stroked = true),
        ProjectIconPath("m6.34 17.66-1.41 1.41", filled = false, stroked = true),
        ProjectIconPath("m19.07 4.93-1.41 1.41", filled = false, stroked = true),
    ),
    "support" to listOf(
        ProjectIconPath("M3 11h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-5Zm0 0a9 9 0 1 1 18 0m0 0v5a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3Z", filled = false, stroked = true),
        ProjectIconPath("M21 16v2a4 4 0 0 1-4 4h-5", filled = false, stroked = true),
    ),
    "team" to listOf(
        ProjectIconPath("M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2", filled = false, stroked = true),
        ProjectIconPath("M 5 7 a 4 4 0 1 0 8 0 a 4 4 0 1 0 -8 0 Z", filled = false, stroked = true),
        ProjectIconPath("M22 21v-2a4 4 0 0 0-3-3.87", filled = false, stroked = true),
        ProjectIconPath("M16 3.13a4 4 0 0 1 0 7.75", filled = false, stroked = true),
    ),
    "telescope" to listOf(
        ProjectIconPath("m10.065 12.493-6.18 1.318a.934.934 0 0 1-1.108-.702l-.537-2.15a1.07 1.07 0 0 1 .691-1.265l13.504-4.44", filled = false, stroked = true),
        ProjectIconPath("m13.56 11.747 4.332-.924", filled = false, stroked = true),
        ProjectIconPath("m16 21-3.105-6.21", filled = false, stroked = true),
        ProjectIconPath("M16.485 5.94a2 2 0 0 1 1.455-2.425l1.09-.272a1 1 0 0 1 1.212.727l1.515 6.06a1 1 0 0 1-.727 1.213l-1.09.272a2 2 0 0 1-2.425-1.455z", filled = false, stroked = true),
        ProjectIconPath("m6.158 8.633 1.114 4.456", filled = false, stroked = true),
        ProjectIconPath("m8 21 3.105-6.21", filled = false, stroked = true),
        ProjectIconPath("M 10 13 a 2 2 0 1 0 4 0 a 2 2 0 1 0 -4 0 Z", filled = false, stroked = true),
    ),
    "terminal" to listOf(
        ProjectIconPath("m7 11 2-2-2-2", filled = false, stroked = true),
        ProjectIconPath("M11 13h4", filled = false, stroked = true),
        ProjectIconPath("M 5 3 H 19 A 2 2 0 0 1 21 5 V 19 A 2 2 0 0 1 19 21 H 5 A 2 2 0 0 1 3 19 V 5 A 2 2 0 0 1 5 3 Z", filled = false, stroked = true),
    ),
    "video" to listOf(
        ProjectIconPath("m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5", filled = false, stroked = true),
        ProjectIconPath("M 4 6 H 14 A 2 2 0 0 1 16 8 V 16 A 2 2 0 0 1 14 18 H 4 A 2 2 0 0 1 2 16 V 8 A 2 2 0 0 1 4 6 Z", filled = false, stroked = true),
    ),
    "won" to listOf(
        ProjectIconPath("m5 5 3 14 4-9 4 9 3-14", filled = false, stroked = true),
        ProjectIconPath("M4 10h16", filled = false, stroked = true),
        ProjectIconPath("M4 14h16", filled = false, stroked = true),
    ),
    "yen" to listOf(
        ProjectIconPath("M12 9.5V21m0-11.5L6 3m6 6.5L18 3", filled = false, stroked = true),
        ProjectIconPath("M6 15h12", filled = false, stroked = true),
        ProjectIconPath("M6 11h12", filled = false, stroked = true),
    ),
)

private val projectIconCache = ConcurrentHashMap<String, ImageVector>()

fun projectIcon(slug: String): ImageVector {
    val key = when (slug) {
        "running" -> "person"
        else -> slug
    }
    return projectIconCache.getOrPut(key) {
        val paths = projectIconPaths[key] ?: projectIconPaths.getValue("project")
        ImageVector.Builder(
            name = if (key in projectIconPaths) key else "project",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            paths.forEach { path ->
                addPath(
                    pathData = PathParser().parsePathString(path.data).toNodes(),
                    fill = if (path.filled) SolidColor(Color.Black) else null,
                    stroke = if (path.stroked) SolidColor(Color.Black) else null,
                    strokeLineWidth = 1.75f,
                    strokeLineCap = StrokeCap.Round,
                    strokeLineJoin = StrokeJoin.Round,
                )
            }
        }.build()
    }
}
