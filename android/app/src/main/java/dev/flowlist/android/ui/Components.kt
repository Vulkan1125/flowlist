package dev.flowlist.android.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.Flag
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.TextButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.isOverdue
import dev.flowlist.android.data.isToday
import dev.flowlist.android.data.label
import dev.flowlist.android.data.repeatRowLabel
import java.time.Instant

@Composable
fun CheckCircle(
    checked: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    priority: String? = null,
    enabled: Boolean = true,
) {
    val colors = flow
    val background by animateColorAsState(
        if (checked) colors.accent else Color.Transparent,
        animationSpec = FlowMotion.effects,
        label = "check-background",
    )
    val scale by animateFloatAsState(
        targetValue = if (checked) 1f else 0.94f,
        animationSpec = FlowMotion.expressive,
        label = "check-scale",
    )
    val priorityTone = when (priority) {
        "high" -> colors.danger
        "medium" -> colors.warning
        "low" -> LowPriorityBlue
        else -> colors.faint.copy(alpha = 0.55f)
    }
    val ring = if (checked) colors.accent else priorityTone
    val ringWidth = if (!checked && (priority == "high" || priority == "medium")) 2.25.dp else 1.8.dp
    Box(
        modifier = modifier
            .size(24.dp)
            .scale(scale)
            .alpha(if (enabled) 1f else 0.45f)
            .clip(CircleShape)
            .background(background)
            .border(
                width = ringWidth,
                color = ring,
                shape = CircleShape,
            )
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        if (checked) {
            Icon(
                imageVector = Icons.Rounded.Check,
                contentDescription = "Completed",
                tint = colors.onAccent,
                modifier = Modifier.size(14.dp),
            )
        }
    }
}

/// Low priority stays blue in every theme, so it never reads as high (red).
internal val LowPriorityBlue = androidx.compose.ui.graphics.Color(0xFF3B82F6)

/** Set while the list is in select mode; rows then toggle ids instead of opening. */
class TaskSelection(val ids: Set<String>, val toggle: (String) -> Unit)
val LocalTaskSelection = compositionLocalOf<TaskSelection?> { null }

/** Touch-and-hold on a row enters selection mode and selects that task. */
val LocalTaskLongPress = compositionLocalOf<((TaskView) -> Unit)?> { null }

/// Settings → Tasks → Haptics gates the tick on completion, drag and swipe.
val LocalHapticsEnabled = compositionLocalOf { true }

/// Settings → Tasks controls the metadata line under each task title.
data class RowMetadataOptions(
    val show: Boolean = true,
    val project: Boolean = true,
    val dates: Boolean = true,
    val tags: Boolean = true,
    val progress: Boolean = true,
)

val LocalRowMetadata = compositionLocalOf { RowMetadataOptions() }

/// Settings → Tasks → Compact rows trims row air without hiding content.
val LocalCompactRows = compositionLocalOf { false }

/// One segment of a row's metadata line: text, or a glyph the Mac also draws
/// (the defer mark and the repeat arrow).
private sealed interface DetailPart {
    data class Label(val text: String, val color: Color) : DetailPart
    data class Glyph(val icon: ImageVector, val description: String) : DetailPart
}

private fun isUpcoming(stamp: dev.flowlist.android.data.StampDto?): Boolean =
    stamp?.instantMillis()?.let { it > System.currentTimeMillis() } == true

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TaskRow(
    task: TaskView,
    onToggle: () -> Unit,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    depth: Int = 0,
    hasChildren: Boolean = false,
    childCount: Int = 0,
    childDone: Int = 0,
    expanded: Boolean = false,
    onToggleExpanded: (() -> Unit)? = null,
    dragging: Boolean = false,
    nestTarget: Boolean = false,
    rootTarget: Boolean = false,
    nested: Boolean = false,
) {
    val colors = flow
    val selection = LocalTaskSelection.current
    val selected = selection?.ids?.contains(task.id) == true
    val sequenceBlocked = !task.completed && task.blockedByTask != null
    val onHold = !task.completed && task.blockedByProject != null
    val dimmed = sequenceBlocked || onHold
    val meta = LocalRowMetadata.current
    val compact = LocalCompactRows.current || nested
    val longPress = LocalTaskLongPress.current
    val clickModifier = if (longPress != null && selection == null) {
        Modifier.combinedClickable(
            onClick = onClick,
            onLongClick = { longPress(task) },
        )
    } else {
        Modifier.clickable {
            if (selection != null) selection.toggle(task.id) else onClick()
        }
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = if (compact) 36.dp else 42.dp)
            .background(
                when {
                    dragging -> colors.raised
                    rootTarget -> colors.accent.copy(alpha = 0.15f)
                    selected -> colors.accent.copy(alpha = 0.10f)
                    else -> Color.Transparent
                },
            )
            .then(
                if (dragging || nestTarget) {
                    Modifier.border(1.5.dp, colors.accent, RoundedCornerShape(18.dp))
                } else {
                    Modifier
                },
            )
            .alpha(if (dimmed) 0.55f else 1f)
            .then(clickModifier)
            .padding(
                start = (16 + depth * 18).dp,
                end = 12.dp,
                top = if (compact) 6.dp else 9.dp,
                bottom = if (compact) 6.dp else 9.dp,
            ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (selection != null) {
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .border(
                        2.dp,
                        if (selected) colors.accent else colors.faint.copy(alpha = 0.55f),
                        CircleShape,
                    )
                    .background(if (selected) colors.accent else Color.Transparent)
                    .clickable { selection.toggle(task.id) },
                contentAlignment = Alignment.Center,
            ) {
                if (selected) {
                    Icon(
                        imageVector = Icons.Rounded.Check,
                        contentDescription = "Selected",
                        tint = colors.onAccent,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
        } else {
            CheckCircle(
                checked = task.completed,
                onClick = onToggle,
                priority = task.priority,
                enabled = !sequenceBlocked,
            )
        }
        Spacer(modifier = Modifier.width(12.dp))
        Column(
            modifier = Modifier.weight(1f),
        ) {
            Row(verticalAlignment = Alignment.Top) {
                Text(
                    text = task.title,
                    style = MaterialTheme.typography.bodyLarge.copy(
                        fontWeight = if (hasChildren) FontWeight.SemiBold else FontWeight.Medium,
                        fontSize = if (compact) 14.5.sp else 15.sp,
                        lineHeight = if (compact) 19.sp else 20.sp,
                    ),
                    color = if (task.completed) colors.faint else colors.ink,
                    textDecoration = if (task.completed) TextDecoration.LineThrough else null,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                if (task.pending) {
                    Spacer(modifier = Modifier.width(8.dp))
                    PendingChip()
                }
                // The chevron and the flag share one 20dp-tall row so their
                // centres land on the task title's first line together.
                Row(
                    modifier = Modifier.height(20.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (hasChildren && onToggleExpanded != null) {
                        Box(
                            modifier = Modifier
                                .height(20.dp)
                                .width(30.dp)
                                .clickable {
                                    if (selection != null) {
                                        selection.toggle(task.id)
                                    } else {
                                        onToggleExpanded()
                                    }
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = if (expanded) {
                                    Icons.Rounded.ExpandMore
                                } else {
                                    Icons.Rounded.ChevronRight
                                },
                                contentDescription = if (expanded) {
                                    "Collapse subtasks"
                                } else {
                                    "Expand subtasks"
                                },
                                tint = colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                    if (task.flagged && !task.completed) {
                        Spacer(modifier = Modifier.width(6.dp))
                        Icon(
                            imageVector = Icons.Rounded.Flag,
                            contentDescription = "Flagged",
                            tint = colors.warning,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
            val dueColor = when {
                task.due?.isOverdue() == true && !task.completed -> colors.danger
                task.due?.isToday() == true && !task.completed -> colors.success
                else -> colors.faint
            }
            val details = buildList {
                if (!meta.show) return@buildList
                if (meta.project && !nested) task.projectName?.let { add(DetailPart.Label(it, colors.faint)) }
                if (task.blockedByTag != null && !task.completed) {
                    add(DetailPart.Label("Blocked by #${task.blockedByTag}", colors.warning))
                }
                if (task.blockedByTask != null && !task.completed) {
                    add(DetailPart.Label("Blocked by “${task.blockedByTask}”", colors.warning))
                }
                if (task.blockedByProject != null && !task.completed) {
                    add(DetailPart.Label("Project on hold", colors.warning))
                }
                if (meta.dates) {
                    task.due?.let { add(DetailPart.Label(it.label(), dueColor)) }
                    task.planned?.let { add(DetailPart.Label("Plan ${it.label()}", colors.faint)) }
                    val defer = task.defer
                    if (defer != null && isUpcoming(defer)) {
                        add(DetailPart.Glyph(Icons.Outlined.Schedule, "Deferred"))
                        add(DetailPart.Label(defer.label(), colors.faint))
                    }
                    repeatRowLabel(task.repeat)?.let { label ->
                        add(DetailPart.Glyph(Icons.Outlined.Repeat, "Repeats"))
                        add(DetailPart.Label(label, colors.faint))
                    }
                }
                if (meta.progress) {
                    if (task.checklistTotal > 0) {
                        add(DetailPart.Label("${task.checklistDone}/${task.checklistTotal}", colors.faint))
                    }
                    task.estimateMin?.let { add(DetailPart.Label(formatEstimate(it), colors.faint)) }
                }
                if (meta.tags && task.tags.isNotEmpty()) {
                    add(DetailPart.Label(task.tags.joinToString(" ") { "#$it" }, colors.faint))
                }
            }
            if (meta.show && details.isNotEmpty()) {
                Spacer(modifier = Modifier.height(2.dp))
                val inline = buildMap {
                    details.forEachIndexed { index, part ->
                        if (part is DetailPart.Glyph) {
                            put(
                                "glyph-$index",
                                InlineTextContent(
                                    Placeholder(
                                        width = 12.sp,
                                        height = 12.sp,
                                        placeholderVerticalAlign = PlaceholderVerticalAlign.Center,
                                    ),
                                ) {
                                    Icon(
                                        imageVector = part.icon,
                                        contentDescription = null,
                                        tint = colors.faint,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                },
                            )
                        }
                    }
                }
                val text = buildAnnotatedString {
                    details.forEachIndexed { index, part ->
                        // A glyph and its label are one unit; only separate the
                        // units from each other.
                        if (index > 0 && details[index - 1] !is DetailPart.Glyph) {
                            withStyle(SpanStyle(color = colors.faint)) { append("  ·  ") }
                        }
                        when (part) {
                            is DetailPart.Label -> withStyle(SpanStyle(color = part.color)) {
                                append(part.text)
                            }
                            is DetailPart.Glyph -> {
                                appendInlineContent("glyph-$index", part.description)
                                append(" ")
                            }
                        }
                    }
                }
                Text(
                    text = text,
                    inlineContent = inline,
                    style = MaterialTheme.typography.labelMedium.copy(
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (hasChildren && childCount > 0) {
                Spacer(
                    modifier = Modifier.height(
                        if (meta.show && details.isNotEmpty()) 5.dp else 3.dp,
                    ),
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(3.dp)
                            .clip(CircleShape)
                            .background(colors.hairline),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth((childDone.toFloat() / childCount).coerceIn(0f, 1f))
                                .height(3.dp)
                                .clip(CircleShape)
                                .background(colors.accent),
                        )
                    }
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = "$childDone/$childCount",
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontSize = 10.sp,
                            lineHeight = 12.sp,
                        ),
                        color = colors.faint,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SwipeTaskRow(
    task: TaskView,
    pending: Boolean,
    onToggle: () -> Unit,
    onTrash: () -> Unit,
    onClick: () -> Unit,
    depth: Int = 0,
    hasChildren: Boolean = false,
    childCount: Int = 0,
    childDone: Int = 0,
    expanded: Boolean = false,
    onToggleExpanded: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    dragging: Boolean = false,
    nestTarget: Boolean = false,
    rootTarget: Boolean = false,
    horizontalPadding: Dp = 12.dp,
) {
    val colors = flow
    val selection = LocalTaskSelection.current
    val haptics = LocalHapticFeedback.current
    val hapticsEnabled = LocalHapticsEnabled.current
    val blockedFromSwipe = !task.completed && (task.blockedByTask != null || task.blockedByProject != null)
    fun tick() {
        if (hapticsEnabled) haptics.performHapticFeedback(HapticFeedbackType.LongPress)
    }
    // Material may confirm the same swipe twice while it settles; run the
    // action once and replay the first answer for the duplicate.
    var lastActionAt by remember { mutableStateOf(0L) }
    var lastResult by remember { mutableStateOf(false) }
    val state = rememberSwipeToDismissBoxState(
        confirmValueChange = { value ->
            if (value == SwipeToDismissBoxValue.Settled) {
                false
            } else {
                val now = System.currentTimeMillis()
                if (now - lastActionAt < 600) {
                    lastResult
                } else {
                    lastActionAt = now
                    val result = when (value) {
                        SwipeToDismissBoxValue.StartToEnd -> {
                            if (blockedFromSwipe) {
                                false
                            } else {
                                tick()
                                onToggle()
                                true
                            }
                        }
                        else -> {
                            tick()
                            onTrash()
                            true
                        }
                    }
                    lastResult = result
                    result
                }
            }
        },
    )
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = horizontalPadding, vertical = 3.dp)
            .then(
                if (!dragging) Modifier.clip(RoundedCornerShape(18.dp)) else Modifier,
            )
            .background(colors.card),
    ) {
        SwipeToDismissBox(
            state = state,
            modifier = Modifier.fillMaxWidth(),
            enableDismissFromStartToEnd = selection == null && !blockedFromSwipe,
            enableDismissFromEndToStart = selection == null,
            backgroundContent = {
                val start = state.dismissDirection == SwipeToDismissBoxValue.StartToEnd
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(if (start) colors.success else colors.danger)
                        .padding(horizontal = 24.dp),
                    contentAlignment = if (start) Alignment.CenterStart else Alignment.CenterEnd,
                ) {
                    Icon(
                        imageVector = if (start) Icons.Rounded.Check else Icons.Rounded.Delete,
                        contentDescription = if (start) "Complete" else "Move to Trash",
                        tint = Color.White,
                        modifier = Modifier.size(22.dp),
                    )
                }
            },
        ) {
            TaskRow(
                task = task.copy(pending = pending),
                onToggle = onToggle,
                onClick = onClick,
                modifier = Modifier.background(colors.card).then(modifier),
                depth = depth,
                hasChildren = hasChildren,
                childCount = childCount,
                childDone = childDone,
                expanded = expanded,
                onToggleExpanded = onToggleExpanded,
                dragging = dragging,
                nestTarget = nestTarget,
                rootTarget = rootTarget,
            )
        }
    }
}

@Composable
fun TaskTreeItem(
    task: TaskView,
    children: Map<String, List<TaskView>>,
    pending: Boolean,
    swipeActions: Boolean,
    depth: Int,
    onToggle: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    horizontalPadding: Dp = 12.dp,
) {
    val kids = if (task.singleActionProject) emptyList() else children[task.id].orEmpty()
    var opened by rememberSaveable(task.id) { mutableStateOf(false) }
    val expanded = opened
    val hasChildren = kids.isNotEmpty()
    val toggleExpanded = { opened = !opened }
    val colors = flow
    if (swipeActions && depth == 0) {
        SwipeTaskRow(
            task = task,
            pending = pending,
            onToggle = { onToggle(task) },
            onTrash = { onTrash(task) },
            onClick = { onClick(task) },
            hasChildren = hasChildren,
            childCount = kids.size,
            childDone = kids.count { it.completed },
            expanded = expanded,
            onToggleExpanded = toggleExpanded,
            horizontalPadding = horizontalPadding,
        )
    } else {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = horizontalPadding, vertical = 3.dp)
                .clip(RoundedCornerShape(18.dp))
                .background(colors.card),
        ) {
            TaskRow(
                task = task.copy(pending = pending),
                onToggle = { onToggle(task) },
                onClick = { onClick(task) },
                modifier = Modifier.background(colors.card),
                depth = depth,
                hasChildren = hasChildren,
                childCount = kids.size,
                childDone = kids.count { it.completed },
                expanded = expanded,
                onToggleExpanded = toggleExpanded,
            )
        }
    }
    if (expanded && kids.isNotEmpty()) {
        SubtaskGroup(
            tasks = kids,
            children = children,
            pending = pending,
            onToggle = onToggle,
            onTrash = onTrash,
            onClick = onClick,
        )
    }
}

@Composable
private fun SubtaskGroup(
    tasks: List<TaskView>,
    children: Map<String, List<TaskView>>,
    pending: Boolean,
    onToggle: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    insetStart: Dp = 28.dp,
    insetEnd: Dp = 12.dp,
) {
    val colors = flow
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = insetStart, end = insetEnd, top = 2.dp, bottom = 2.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(colors.field)
            .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(16.dp)),
    ) {
        tasks.forEachIndexed { index, child ->
            val kids = if (child.singleActionProject) emptyList() else children[child.id].orEmpty()
            var opened by rememberSaveable(child.id) { mutableStateOf(false) }
            if (index > 0) {
                HorizontalDivider(
                    color = colors.hairline.copy(alpha = 0.55f),
                    modifier = Modifier.padding(start = 42.dp),
                )
            }
            TaskRow(
                task = child.copy(pending = pending),
                onToggle = { onToggle(child) },
                onClick = { onClick(child) },
                modifier = Modifier.background(colors.field),
                depth = 0,
                hasChildren = kids.isNotEmpty(),
                childCount = kids.size,
                childDone = kids.count { it.completed },
                expanded = opened,
                onToggleExpanded = { opened = !opened },
                nested = true,
            )
            if (opened && kids.isNotEmpty()) {
                SubtaskGroup(
                    tasks = kids,
                    children = children,
                    pending = pending,
                    onToggle = onToggle,
                    onTrash = onTrash,
                    onClick = onClick,
                    insetStart = 14.dp,
                    insetEnd = 8.dp,
                )
            }
        }
    }
}

@Composable
fun PendingChip() {
    val colors = flow
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(50))
            .background(colors.card)
            .padding(horizontal = 9.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(5.dp)
                .clip(CircleShape)
                .background(colors.warning),
        )
        Spacer(modifier = Modifier.width(5.dp))
        Text(
            text = "Waiting",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
        )
    }
}

@Composable
fun Hairline(modifier: Modifier = Modifier) {
    HorizontalDivider(
        modifier = modifier,
        thickness = 1.dp,
        color = flow.hairline.copy(alpha = 0.75f),
    )
}

/** Compact human duration for task estimates: 45m, 1h, 1h 30m, 5h. */
fun formatEstimate(minutes: Int?): String {
    val value = minutes?.takeIf { it > 0 } ?: return ""
    val hours = value / 60
    val remainder = value % 60
    return when {
        hours == 0 -> "${remainder}m"
        remainder == 0 -> "${hours}h"
        else -> "${hours}h ${remainder}m"
    }
}

@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 1.05.sp),
        fontWeight = FontWeight.W700,
        color = flow.faint,
        modifier = modifier.padding(start = 20.dp, end = 20.dp, top = 18.dp, bottom = 6.dp),
    )
}

/** Rounded tonal surface used for standalone task rows outside swipe lists. */
@Composable
fun TaskCardSurface(
    modifier: Modifier = Modifier,
    background: Color? = null,
    content: @Composable () -> Unit,
) {
    val colors = flow
    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 3.dp)
            .clip(RoundedCornerShape(18.dp))
            .background(background ?: colors.card),
    ) {
        content()
    }
}

@Composable
fun EmptyState(
    title: String,
    body: String,
    modifier: Modifier = Modifier,
    framed: Boolean = true,
    doodle: @Composable () -> Unit,
) {
    val colors = flow
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (framed) {
            Box(
                modifier = Modifier
                    .size(152.dp)
                    .clip(RoundedCornerShape(44.dp))
                    .background(colors.card),
                contentAlignment = Alignment.Center,
            ) {
                doodle()
            }
        } else {
            Box(
                modifier = Modifier.fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                doodle()
            }
        }
        Spacer(modifier = Modifier.height(if (framed) 18.dp else 8.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            color = colors.ink,
        )
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = colors.faint,
            lineHeight = 22.sp,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
    }
}

@Composable
fun FlowSnackbarHost(hostState: SnackbarHostState) {
    val colors = flow
    SnackbarHost(hostState = hostState) { data ->
        // A fresh dismiss state per message, so a swiped-away toast cannot
        // leave the next one already half off screen.
        key(data) {
            val dismissState = rememberSwipeToDismissBoxState(
                confirmValueChange = { value ->
                    if (value == SwipeToDismissBoxValue.Settled) {
                        false
                    } else {
                        data.dismiss()
                        true
                    }
                },
            )
            SwipeToDismissBox(
                state = dismissState,
                backgroundContent = {},
            ) {
                Row(
                    modifier = Modifier
                        .padding(horizontal = 16.dp, vertical = 10.dp)
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(20.dp))
                        .background(colors.ink)
                        .padding(start = 18.dp, end = 8.dp, top = 10.dp, bottom = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = data.visuals.message,
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.background,
                        modifier = Modifier.weight(1f),
                    )
                    data.visuals.actionLabel?.let { label ->
                        TextButton(onClick = { data.performAction() }) {
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = FontWeight.SemiBold,
                                color = colors.background,
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * One snackbar at a time. A new message replaces the visible one instead of
 * queueing behind it, so repeated taps cannot leave a minutes-long parade of
 * toasts. Swipe a toast left or right to dismiss it.
 */
class Toasts(private val scope: CoroutineScope) {
    val host = SnackbarHostState()
    private var job: Job? = null

    fun show(
        message: String,
        actionLabel: String? = null,
        duration: SnackbarDuration = SnackbarDuration.Short,
        onAction: (suspend () -> Unit)? = null,
    ) {
        job?.cancel()
        host.currentSnackbarData?.dismiss()
        job = scope.launch {
            val result = host.showSnackbar(
                message = message,
                actionLabel = actionLabel,
                duration = duration,
            )
            if (result == SnackbarResult.ActionPerformed) {
                onAction?.invoke()
            }
        }
    }
}

@Composable
fun SyncDot(label: String, color: Color, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Box(
            modifier = Modifier
                .size(6.dp)
                .clip(CircleShape)
                .background(color),
        )
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
        )
    }
}

/** The fixed project icon set, mirrored from the Mac's `ProjectIcon`. */
val projectIconChoices = listOf(
    "project" to "Project",
    "folder" to "Folder",
    "star" to "Star",
    "briefcase" to "Briefcase",
    "home" to "Home",
    "heart" to "Heart",
    "book" to "Book",
    "code" to "Code",
    "rocket" to "Rocket",
    "coffee" to "Coffee",
    "hash" to "Hash",
    "plane" to "Plane",
    "apple" to "Apple",
    "basketball" to "Basketball",
    "beach_ball" to "Beach ball",
    "cake" to "Cake",
    "book_open" to "Open book",
    "garden" to "Garden",
    "record" to "Record",
    "square" to "Square",
    "growth" to "Growth",
    "checklist" to "Checklist",
    "terminal" to "Terminal",
    "analytics" to "Analytics",
    "document" to "Document",
    "dog" to "Dog",
    "money" to "Dollar",
    "rupee" to "Rupee",
    "euro" to "Euro",
    "pound" to "Pound",
    "yen" to "Yen",
    "won" to "Won",
    "ruble" to "Ruble",
    "bitcoin" to "Bitcoin",
    "franc" to "Franc",
    "lira" to "Lira",
    "mail" to "Mail",
    "smile" to "Smile",
    "flag" to "Flag",
    "gift" to "Gift",
    "support" to "Support",
    "flask" to "Science",
    "laptop" to "Laptop",
    "phone" to "Phone",
    "lightbulb" to "Idea",
    "podcast" to "Podcast",
    "moon" to "Moon",
    "paintbrush" to "Design",
    "palette" to "Palette",
    "person" to "Person",
    "team" to "Team",
    "pill" to "Health",
    "pin" to "Pin",
    "pizza" to "Pizza",
    "puzzle" to "Puzzle",
    "study" to "Study",
    "sofa" to "Home life",
    "sparkles" to "Sparkles",
    "stethoscope" to "Doctor",
    "sun" to "Sun",
    "telescope" to "Telescope",
    "video" to "Video",
    "clock" to "Clock",
)
