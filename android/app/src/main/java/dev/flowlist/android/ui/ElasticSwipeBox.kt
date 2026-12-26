package dev.flowlist.android.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.exp

enum class ElasticSwipeDirection { StartToEnd, EndToStart, Settled }

/** Damped travel while the swipe is still elastic, before the threshold. */
internal fun elasticSwipeOffset(raw: Float, breakPx: Float): Float {
    if (raw == 0f || breakPx <= 0f) return 0f
    val distance = abs(raw)
    val atBreak = breakPx * ELASTIC_BREAK_FRACTION * (1f - exp(-1f))
    val visual = if (distance <= breakPx) {
        breakPx * ELASTIC_BREAK_FRACTION * (1f - exp(-distance / breakPx))
    } else {
        atBreak + (distance - breakPx) * 0.95f
    }
    return if (raw > 0f) visual else -visual
}

private const val ELASTIC_BREAK_FRACTION = 0.72f

/**
 * A swipe container with rubber-band resistance until the gesture crosses
 * [threshold], a haptic tick when that tension breaks, and a springy snap back
 * when released early. [onSwipe] returns true when the row should slide out
 * (the action removes it); false snaps the row back.
 */
@Composable
fun ElasticSwipeBox(
    startToEndEnabled: Boolean,
    endToStartEnabled: Boolean,
    onSwipe: (ElasticSwipeDirection) -> Boolean,
    modifier: Modifier = Modifier,
    threshold: Dp = 72.dp,
    background: @Composable (direction: ElasticSwipeDirection, armed: Boolean, progress: Float) -> Unit,
    content: @Composable () -> Unit,
) {
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val hapticsEnabled by rememberUpdatedState(LocalHapticsEnabled.current)
    val startEnabled by rememberUpdatedState(startToEndEnabled)
    val endEnabled by rememberUpdatedState(endToStartEnabled)
    val latestOnSwipe by rememberUpdatedState(onSwipe)
    val breakPx = with(density) { threshold.toPx() }
    var widthPx by remember { mutableIntStateOf(0) }
    var offset by remember { mutableFloatStateOf(0f) }
    var raw by remember { mutableFloatStateOf(0f) }
    var armed by remember { mutableStateOf<ElasticSwipeDirection?>(null) }
    var animation by remember { mutableStateOf<Job?>(null) }

    fun settle(expand: Boolean) {
        animation?.cancel()
        val from = offset
        val target = if (expand) (if (from > 0f) 1f else -1f) * (widthPx + 32f) else 0f
        animation = scope.launch {
            animate(
                initialValue = from,
                targetValue = target,
                animationSpec = if (expand) {
                    tween(durationMillis = 170)
                } else {
                    spring(
                        dampingRatio = 0.62f,
                        stiffness = Spring.StiffnessMediumLow,
                    )
                },
            ) { value, _ ->
                offset = value
            }
            if (expand) {
                // If the action kept the row in the list (for example a
                // completed task still shown in a project), bring it back
                // rather than leaving an invisible off-screen row.
                delay(180)
                offset = 0f
            }
        }
    }

    val dragModifier = if (!startToEndEnabled && !endToStartEnabled) {
        Modifier
    } else {
        Modifier.pointerInput(threshold) {
            detectHorizontalDragGestures(
                onDragStart = {
                    animation?.cancel()
                    raw = 0f
                    offset = 0f
                    armed = null
                },
                onDragCancel = {
                    raw = 0f
                    armed = null
                    settle(expand = false)
                },
                onDragEnd = {
                    val direction = armed
                    val directionEnabled = when (direction) {
                        ElasticSwipeDirection.StartToEnd -> startEnabled
                        ElasticSwipeDirection.EndToStart -> endEnabled
                        else -> false
                    }
                    raw = 0f
                    armed = null
                    if (direction != null && directionEnabled) {
                        settle(expand = latestOnSwipe(direction))
                    } else {
                        settle(expand = false)
                    }
                },
                onHorizontalDrag = { change, dragAmount ->
                    change.consume()
                    val nextRaw = raw + dragAmount
                    val direction = when {
                        nextRaw > 0f -> ElasticSwipeDirection.StartToEnd
                        nextRaw < 0f -> ElasticSwipeDirection.EndToStart
                        else -> ElasticSwipeDirection.Settled
                    }
                    val enabled = when (direction) {
                        ElasticSwipeDirection.StartToEnd -> startEnabled
                        ElasticSwipeDirection.EndToStart -> endEnabled
                        else -> false
                    }
                    if (!enabled) {
                        raw = 0f
                        offset = 0f
                        armed = null
                        return@detectHorizontalDragGestures
                    }
                    raw = nextRaw
                    offset = elasticSwipeOffset(nextRaw, breakPx)
                    val crossed = abs(nextRaw) >= breakPx
                    val wasArmed = armed != null
                    armed = if (crossed) direction else null
                    if (crossed && !wasArmed && hapticsEnabled) {
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    }
                },
            )
        }
    }

    Box(
        modifier = modifier
            .onSizeChanged { widthPx = it.width }
            .then(dragModifier),
    ) {
        val direction = when {
            offset > 0.5f -> ElasticSwipeDirection.StartToEnd
            offset < -0.5f -> ElasticSwipeDirection.EndToStart
            else -> ElasticSwipeDirection.Settled
        }
        val progress = (abs(offset) / (breakPx * ELASTIC_BREAK_FRACTION)).coerceIn(0f, 1f)
        if (direction != ElasticSwipeDirection.Settled) {
            Box(Modifier.matchParentSize()) {
                background(direction, armed == direction, progress)
            }
        }
        Box(Modifier.graphicsLayer { translationX = offset }) {
            content()
        }
    }
}
