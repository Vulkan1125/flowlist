package dev.flowlist.android.ui

import android.Manifest
import android.app.DatePickerDialog
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import dev.flowlist.android.notify.DeviceLocation
import kotlinx.coroutines.launch
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Archive
import androidx.compose.material.icons.outlined.AttachFile
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Flag
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.LocalCafe
import androidx.compose.material.icons.outlined.NearMe
import androidx.compose.material.icons.outlined.SignalCellularAlt
import androidx.compose.material.icons.outlined.Tag
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Place
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Undo
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import java.time.LocalDate
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.tagPath
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.archivedProjects
import dev.flowlist.android.data.attachmentDisplayName
import dev.flowlist.android.data.attachmentTasks
import dev.flowlist.android.data.changedTasks
import dev.flowlist.android.data.geotaggedTaskCount
import dev.flowlist.android.data.taggedTaskCount
import dev.flowlist.android.data.completedTasks
import dev.flowlist.android.data.flaggedTasks
import dev.flowlist.android.data.priorityGroups
import dev.flowlist.android.data.reviewProjects
import dev.flowlist.android.data.tasksForTag
import dev.flowlist.android.data.tagUsageCount
import dev.flowlist.android.data.tagIsBlocked
import dev.flowlist.android.ui.sortTasks
import dev.flowlist.android.data.tagStatusLabel
import dev.flowlist.android.data.trashedTasks
import dev.flowlist.android.data.isArchived
import dev.flowlist.android.data.isOpen
import dev.flowlist.android.data.projectTaskIds
import dev.flowlist.android.data.nearbyPlaceCounts
import dev.flowlist.android.data.tagUsageCounts

enum class MoreView(val label: String, val icon: ImageVector) {
    Flagged("Flagged", Icons.Outlined.Flag),
    Review("Review", Icons.Outlined.LocalCafe),
    Completed("Completed", Icons.Outlined.CheckCircle),
    Archive("Archive", Icons.Outlined.Archive),
    Trash("Trash", Icons.Outlined.Delete),
    Tags("Tags", Icons.Outlined.Tag),
    Nearby("Nearby", Icons.Outlined.NearMe),
    Priorities("Priorities", Icons.Outlined.SignalCellularAlt),
    Changed("Changed", Icons.Outlined.History),
    Attachments("Attachments", Icons.Outlined.AttachFile),
}

@Composable
fun MoreScreen(db: Db?, onOpen: (MoreView) -> Unit) {
    val colors = flow
    val counts = remember(db) {
        if (db == null) emptyMap() else mapOf(
            MoreView.Flagged to db.flaggedTasks().size,
            MoreView.Review to db.reviewProjects().size,
            MoreView.Completed to db.completedTasks().size,
            MoreView.Archive to db.archivedProjects().size,
            MoreView.Trash to db.trashedTasks().size,
            MoreView.Tags to db.taggedTaskCount(),
            MoreView.Nearby to db.geotaggedTaskCount(),
            MoreView.Priorities to db.priorityGroups().sumOf { it.second.size },
            MoreView.Changed to db.changedTasks().size,
            MoreView.Attachments to db.attachmentTasks().size,
        )
    }
    LazyColumn(
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 110.dp),
    ) {
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(FlowCardShape)
                    .background(colors.card),
            ) {
                MoreView.entries.forEachIndexed { index, view ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onOpen(view) }
                            .padding(horizontal = 16.dp, vertical = 13.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(42.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(colors.accent.copy(alpha = 0.11f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = view.icon,
                                contentDescription = null,
                                tint = colors.accent,
                                modifier = Modifier.size(21.dp),
                            )
                        }
                        Spacer(modifier = Modifier.width(14.dp))
                        Text(
                            text = view.label,
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                            color = colors.ink,
                            modifier = Modifier.weight(1f),
                        )
                        val count = counts[view] ?: 0
                        if (count > 0) {
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(50))
                                    .background(colors.field)
                                    .padding(horizontal = 9.dp, vertical = 2.dp),
                            ) {
                                Text(
                                    text = "$count",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.faint,
                                )
                            }
                            Spacer(modifier = Modifier.width(4.dp))
                        }
                        Icon(
                            imageVector = Icons.Outlined.ChevronRight,
                            contentDescription = null,
                            tint = colors.faint,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                    if (index != MoreView.entries.lastIndex) {
                        HorizontalDivider(
                            color = colors.hairline.copy(alpha = 0.7f),
                            modifier = Modifier.padding(start = 72.dp, end = 16.dp),
                        )
                    }
                }
            }
        }
    }
}

private fun trashDeletedLabel(modifiedAt: String): String {
    val date = runCatching {
        java.time.Instant.parse(modifiedAt)
            .atZone(java.time.ZoneId.systemDefault())
            .toLocalDate()
    }.getOrNull() ?: return "In Trash"
    val today = LocalDate.now()
    return when (date) {
        today -> "Deleted today"
        today.minusDays(1) -> "Deleted yesterday"
        else -> if (date.year == today.year) {
            "Deleted " + date.format(DateTimeFormatter.ofPattern("d MMM", Locale.getDefault()))
        } else {
            "Deleted " + date.format(DateTimeFormatter.ofPattern("d MMM yyyy", Locale.getDefault()))
        }
    }
}

private fun trashMeta(task: TaskView): String = buildList {
    if (task.completed) add("Completed")
    task.projectName?.let { add(it) }
    add(trashDeletedLabel(task.modifiedAt))
}.joinToString(" · ")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TrashRow(
    task: TaskView,
    selected: Boolean,
    swipe: String,
    onSelect: () -> Unit,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = flow
    val selection = LocalTaskSelection.current
    val haptics = LocalHapticFeedback.current
    val hapticsEnabled = LocalHapticsEnabled.current
    fun tick() {
        if (hapticsEnabled) haptics.performHapticFeedback(HapticFeedbackType.LongPress)
    }
    // Material may confirm the same swipe twice while it settles; run the
    // action once and replay the first answer for the duplicate.
    var lastActionAt by remember { mutableStateOf(0L) }
    var lastResult by remember { mutableStateOf(false) }
    val restoreRight = swipe != "restore_left"
    val swipeEnabled = selection == null && swipe != "off"
    val currentRestoreRight by rememberUpdatedState(restoreRight)
    val currentSwipeEnabled by rememberUpdatedState(swipeEnabled)
    val currentRestore by rememberUpdatedState(onRestore)
    val currentDelete by rememberUpdatedState(onDelete)
    val state = rememberSwipeToDismissBoxState(
        confirmValueChange = { value ->
            if (!currentSwipeEnabled || value == SwipeToDismissBoxValue.Settled) {
                false
            } else {
                val now = System.currentTimeMillis()
                if (now - lastActionAt < 600) {
                    lastResult
                } else {
                    lastActionAt = now
                    val result = when (value) {
                        SwipeToDismissBoxValue.StartToEnd -> {
                            tick()
                            if (currentRestoreRight) {
                                currentRestore()
                                true
                            } else {
                                currentDelete()
                                false
                            }
                        }
                        else -> {
                            tick()
                            if (currentRestoreRight) {
                                currentDelete()
                                false
                            } else {
                                currentRestore()
                                true
                            }
                        }
                    }
                    lastResult = result
                    result
                }
            }
        },
    )
    if (!swipeEnabled) {
        TrashContent(
            task = task,
            selected = selected,
            showActions = selection == null,
            showMenu = false,
            onSelect = onSelect,
            onRestore = onRestore,
            onDelete = onDelete,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 3.dp),
        )
        return
    }
    SwipeToDismissBox(
        state = state,
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 3.dp)
            .clip(FlowSmallCardShape),
        enableDismissFromStartToEnd = true,
        enableDismissFromEndToStart = true,
        backgroundContent = {
            val direction = state.dismissDirection
            if (direction != SwipeToDismissBoxValue.Settled) {
                val start = direction == SwipeToDismissBoxValue.StartToEnd
                val restores = if (start) restoreRight else !restoreRight
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(if (restores) colors.success else colors.danger)
                        .padding(horizontal = 22.dp),
                    contentAlignment = if (start) Alignment.CenterStart else Alignment.CenterEnd,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = if (restores) Icons.Rounded.Undo else Icons.Outlined.Delete,
                            contentDescription = if (restores) "Restore" else "Delete",
                            tint = Color.White,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = if (restores) "Restore" else "Delete",
                            style = MaterialTheme.typography.labelLarge,
                            color = Color.White,
                        )
                    }
                }
            }
        },
    ) {
        TrashContent(
            task = task,
            selected = selected,
            showActions = false,
            showMenu = selection == null,
            onSelect = onSelect,
            onRestore = onRestore,
            onDelete = onDelete,
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TrashContent(
    task: TaskView,
    selected: Boolean,
    showActions: Boolean,
    showMenu: Boolean,
    onSelect: () -> Unit,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val selection = LocalTaskSelection.current
    val longPress = LocalTaskLongPress.current
    var menu by remember { mutableStateOf(false) }
    val clickModifier = if (longPress != null && selection == null) {
        Modifier.combinedClickable(
            onClick = {},
            onLongClick = { longPress(task) },
        )
    } else {
        Modifier.clickable(enabled = selection != null, onClick = onSelect)
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(FlowSmallCardShape)
            .background(
                if (selected) {
                    colors.accent.copy(alpha = 0.10f).compositeOver(colors.card)
                } else {
                    colors.card
                },
            )
            .border(
                1.dp,
                if (selected) colors.accent.copy(alpha = 0.45f) else colors.hairline.copy(alpha = 0.55f),
                FlowSmallCardShape,
            )
            .then(clickModifier)
            .padding(start = 12.dp, end = if (showActions || showMenu) 6.dp else 14.dp, top = 10.dp, bottom = 10.dp),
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
                    .background(if (selected) colors.accent else Color.Transparent),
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
            Spacer(modifier = Modifier.width(11.dp))
        } else {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(13.dp))
                    .background(colors.field),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.Delete,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(19.dp),
                )
            }
            Spacer(modifier = Modifier.width(11.dp))
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = task.title,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = trashMeta(task),
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (showActions) {
            TextButton(
                onClick = onRestore,
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
            ) {
                Text("Restore", color = colors.accent, maxLines = 1)
            }
            TextButton(
                onClick = onDelete,
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
            ) {
                Text("Delete", color = colors.danger, maxLines = 1)
            }
        } else if (showMenu) {
            Box {
                IconButton(
                    onClick = { menu = true },
                    modifier = Modifier.size(38.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.MoreVert,
                        contentDescription = "Trash actions",
                        tint = colors.faint,
                        modifier = Modifier.size(20.dp),
                    )
                }
                DropdownMenu(
                    expanded = menu,
                    onDismissRequest = { menu = false },
                    containerColor = colors.sheet,
                ) {
                    DropdownMenuItem(
                        text = { Text("Restore", color = colors.accent) },
                        onClick = {
                            menu = false
                            onRestore()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Delete forever", color = colors.danger) },
                        onClick = {
                            menu = false
                            onDelete()
                        },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ArchiveProjectRow(
    project: ProjectDto,
    done: Int,
    total: Int,
    restoreLabel: String?,
    onOpen: () -> Unit,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = flow
    val haptics = LocalHapticFeedback.current
    val hapticsEnabled = LocalHapticsEnabled.current
    val currentRestoreLabel by rememberUpdatedState(restoreLabel)
    val currentRestore by rememberUpdatedState(onRestore)
    val currentDelete by rememberUpdatedState(onDelete)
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
                            if (currentRestoreLabel == null) {
                                false
                            } else {
                                tick()
                                currentRestore()
                                // Snap back and let the list drop the row when
                                // the new status arrives; dismissing here lets
                                // the next row catch the tail of the gesture.
                                false
                            }
                        }
                        else -> {
                            tick()
                            currentDelete()
                            false
                        }
                    }
                    lastResult = result
                    result
                }
            }
        },
    )
    SwipeToDismissBox(
        state = state,
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 3.dp)
            .clip(FlowSmallCardShape),
        enableDismissFromStartToEnd = restoreLabel != null,
        enableDismissFromEndToStart = true,
        backgroundContent = {
            val direction = state.dismissDirection
            if (direction != SwipeToDismissBoxValue.Settled) {
                val start = direction == SwipeToDismissBoxValue.StartToEnd
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(if (start) colors.success else colors.danger)
                        .padding(horizontal = 20.dp),
                    contentAlignment = if (start) Alignment.CenterStart else Alignment.CenterEnd,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = if (start) Icons.Rounded.Undo else Icons.Outlined.Delete,
                            contentDescription = if (start) currentRestoreLabel else "Delete",
                            tint = Color.White,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = if (start) currentRestoreLabel.orEmpty() else "Delete",
                            style = MaterialTheme.typography.labelLarge,
                            color = Color.White,
                        )
                    }
                }
            }
        },
    ) {
        ArchiveProjectContent(
            project = project,
            done = done,
            total = total,
            onOpen = onOpen,
        )
    }
}

@Composable
private fun ArchiveProjectContent(
    project: ProjectDto,
    done: Int,
    total: Int,
    onOpen: () -> Unit,
) {
    val colors = flow
    val statusIcon = when (project.status) {
        "done" -> Icons.Rounded.Check
        "dropped" -> Icons.Rounded.Close
        "on_hold" -> Icons.Rounded.Pause
        else -> null
    }
    val statusColor = if (project.status == "done") colors.success else colors.faint
    val statusLabel = when (project.status) {
        "done" -> "Done"
        "dropped" -> "Dropped"
        "on_hold" -> "On Hold"
        else -> "Active"
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.card)
            .clickable { onOpen() }
            .padding(start = 12.dp, end = 14.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(13.dp))
                .background(colors.field),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = projectIcon(project.icon),
                contentDescription = null,
                tint = colors.faint,
                modifier = Modifier.size(19.dp),
            )
        }
        Spacer(modifier = Modifier.width(11.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                project.name,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "$done of $total done",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                )
                Spacer(modifier = Modifier.width(8.dp))
                if (statusIcon != null) {
                    Icon(
                        imageVector = statusIcon,
                        contentDescription = statusLabel,
                        tint = statusColor,
                        modifier = Modifier.size(12.dp),
                    )
                    Spacer(modifier = Modifier.width(3.dp))
                }
                Text(
                    statusLabel,
                    style = MaterialTheme.typography.labelSmall,
                    color = statusColor,
                )
            }
        }
    }
}

@Composable
fun MoreDestination(
    view: MoreView,
    db: Db,
    sort: String,
    priority: String = "all",
    availableOnly: Boolean = false,
    group: String = "none",
    trashSwipe: String,
    pending: Set<String>,
    onTask: (TaskView) -> Unit,
    onToggle: (TaskView) -> Unit,
    onRestore: (String) -> Unit,
    onPurge: (String) -> Unit,
    onReview: (ProjectDto) -> Unit,
    onRescheduleReview: (ProjectDto, LocalDate) -> Unit,
    onProject: (ProjectDto) -> Unit,
    onUnarchive: (ProjectDto) -> Unit,
    onReopen: (ProjectDto) -> Unit,
    onDeleteProject: (ProjectDto) -> Unit,
    onNewTag: () -> Unit,
    onEditTag: (TagDto) -> Unit,
    onDeleteTag: (TagDto) -> Unit,
    onOpenTag: (TagDto) -> Unit,
    nearbyMapKind: String = "street",
    onNearbyMapKindChange: (String) -> Unit = {},
    onMapTouchChange: (Boolean) -> Unit = {},
    onSetHomeTag: (TagDto?) -> Unit,
    weekStartsMonday: Boolean = true,
) {
    val colors = flow
    var tag by remember { mutableStateOf<TagDto?>(null) }
    var purgeTarget by remember { mutableStateOf<TaskView?>(null) }

    LaunchedEffect(view) {
        tag = null
        purgeTarget = null
    }
    BackHandler(enabled = tag != null) { tag = null }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(top = 4.dp, bottom = 20.dp),
    ) {
        if (tag != null) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "#${tag!!.name}",
                    style = MaterialTheme.typography.titleLarge,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { tag = null }) {
                    Text("All tags", color = colors.accent)
                }
            }
        }
        when {
            tag != null -> TaskList(
                tasks = sortTasks(
                    filterViewTasks(db, db.tasksForTag(tag!!.id), priority, availableOnly),
                    sort,
                ),
                sort = sort,
                group = group,
                db = db,
                pending = pending,
                onToggle = onToggle,
                onTask = onTask,
            )
            view == MoreView.Review -> ReviewPanel(
                db = db,
                weekStartsMonday = weekStartsMonday,
                onReview = onReview,
                onReschedule = onRescheduleReview,
                onProject = onProject,
            )
            view == MoreView.Flagged -> TaskList(
                tasks = sortTasks(
                    filterViewTasks(db, db.flaggedTasks(), priority, availableOnly),
                    sort,
                ),
                sort = sort,
                group = group,
                db = db,
                pending = pending,
                onToggle = onToggle,
                onTask = onTask,
                emptyTitle = "Nothing flagged",
                emptyBody = "Flag a task to keep it close in this view.",
                emptyArt = { FlaggedIllustration() },
            )
            view == MoreView.Completed -> TaskList(
                tasks = sortTasks(
                    filterViewTasks(db, db.completedTasks(), priority, availableOnly),
                    sort,
                ),
                sort = sort,
                group = group,
                db = db,
                pending = pending,
                onToggle = onToggle,
                onTask = onTask,
                emptyTitle = "Nothing completed yet",
                emptyBody = "Finished tasks will collect here.",
                emptyArt = { CompletedIllustration() },
            )
            view == MoreView.Archive -> LazyColumn {
                if (db.archivedProjects().isEmpty()) {
                    item(key = "archive-empty") {
                        Box(
                            modifier = Modifier.fillParentMaxSize(),
                            contentAlignment = Alignment.Center,
                        ) {
                            SpotEmptyState(
                                title = "Nothing archived",
                                body = "Archived projects will wait here.",
                                art = { ArchiveIllustration() },
                            )
                        }
                    }
                }
                items(db.archivedProjects(), key = { it.id }) { project ->
                    val ids = db.projectTaskIds(project.id, includeCompleted = true)
                    val projectTasks = ids.mapNotNull { db.tasks[it] }
                    val done = projectTasks.count { it.completed }
                    val restoreLabel = when {
                        project.isArchived && project.status == "active" -> "Unarchive"
                        project.status != "active" -> "Reopen"
                        else -> null
                    }
                    ArchiveProjectRow(
                        project = project,
                        done = done,
                        total = projectTasks.size,
                        restoreLabel = restoreLabel,
                        onOpen = { onProject(project) },
                        onRestore = {
                            if (restoreLabel == "Unarchive") {
                                onUnarchive(project)
                            } else {
                                onReopen(project)
                            }
                        },
                        onDelete = { onDeleteProject(project) },
                    )
                }
            }
            view == MoreView.Trash -> LazyColumn(
                contentPadding = PaddingValues(bottom = 16.dp),
            ) {
                val trashTasks = sortTasks(db.trashedTasks(), sort)
                if (trashTasks.isEmpty()) {
                    item(key = "trash-empty") {
                        Box(
                            modifier = Modifier.fillParentMaxSize(),
                            contentAlignment = Alignment.Center,
                        ) {
                            SpotEmptyState(
                                title = "Trash is empty",
                                body = "Deleted tasks wait here until you restore or delete them forever.",
                                art = { TrashIllustration() },
                            )
                        }
                    }
                } else {
                    item(key = "trash-hint") {
                        val hint = when (trashSwipe) {
                            "off" -> "Restore a task or delete it forever from the actions on each card."
                            "restore_left" -> "Swipe left to restore · right to delete forever"
                            else -> "Swipe right to restore · left to delete forever"
                        }
                        Text(
                            text = hint,
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.faint,
                            modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 4.dp),
                        )
                    }
                }
                taskSections(trashTasks, sort).forEach { section ->
                    section.label?.let { label ->
                        item(key = "trash-section-$label") { SectionLabel(label) }
                    }
                    items(section.tasks, key = { it.id }) { task ->
                        val selection = LocalTaskSelection.current
                        TrashRow(
                            task = task,
                            selected = selection?.ids?.contains(task.id) == true,
                            swipe = trashSwipe,
                            onSelect = { selection?.toggle(task.id) },
                            onRestore = { onRestore(task.id) },
                            onDelete = { purgeTarget = task },
                        )
                    }
                }
            }
            view == MoreView.Nearby -> NearbyList(
                db = db,
                onOpenTag = onOpenTag,
                nearbyMapKind = nearbyMapKind,
                onNearbyMapKindChange = onNearbyMapKindChange,
                onMapTouchChange = onMapTouchChange,
            )
            view == MoreView.Tags -> if (db.tags.isEmpty()) {
                Column(modifier = Modifier.fillMaxSize()) {
                    Box(
                        modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 4.dp),
                    ) {
                        NewTagRowCard(onNewTag)
                    }
                    Box(
                        modifier = Modifier.fillMaxWidth().weight(1f),
                        contentAlignment = Alignment.Center,
                    ) {
                        SpotEmptyState(
                            title = "No tags yet",
                            body = "Add tags to group tasks across projects.",
                            art = { TagsIllustration() },
                        )
                    }
                }
            } else {
                val tagCounts = remember(db) { db.tagUsageCounts() }
                val sortedTags = remember(db.tags, tagCounts) {
                    db.tags.values.sortedWith(
                        compareByDescending<TagDto> { tagValue ->
                            tagCounts[tagValue.id] ?: 0
                        }.thenBy { it.name.lowercase() },
                    )
                }
                LazyColumn(
                    contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = 20.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    item(key = "new-tag") { NewTagRowCard(onNewTag) }
                    items(sortedTags, key = { it.id }) { item ->
                        var menu by remember { mutableStateOf(false) }
                        val count = tagCounts[item.id] ?: 0
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(FlowSmallCardShape)
                                .background(colors.card),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .clickable { tag = item }
                                    .padding(start = 16.dp, top = 13.dp, bottom = 13.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                val rowIsHome = db.settings.homeTag == item.id
                                Row(
                                    modifier = Modifier.weight(1f),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    if (rowIsHome) {
                                        Icon(
                                            imageVector = Icons.Rounded.Home,
                                            contentDescription = "Home tag",
                                            tint = colors.accent,
                                            modifier = Modifier.size(17.dp),
                                        )
                                        Spacer(modifier = Modifier.width(5.dp))
                                    }
                                    Text(
                                        text = if (rowIsHome) item.name else "#${item.name}",
                                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                                        color = if (db.tagIsBlocked(item.id)) colors.faint else colors.ink,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                Spacer(modifier = Modifier.width(6.dp))
                                if (item.status != "available") {
                                    Text(
                                        tagStatusLabel(item.status),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.warning,
                                    )
                                    Spacer(modifier = Modifier.width(8.dp))
                                }
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(50))
                                        .background(colors.field)
                                        .padding(horizontal = 8.dp, vertical = 2.dp),
                                ) {
                                    Text(
                                        "$count",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.faint,
                                    )
                                }
                                Spacer(modifier = Modifier.width(4.dp))
                            }
                            Box {
                                IconButton(
                                    onClick = { menu = true },
                                    modifier = Modifier.size(38.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.MoreVert,
                                        contentDescription = "Tag actions",
                                        tint = colors.faint,
                                        modifier = Modifier.size(19.dp),
                                    )
                                }
                                DropdownMenu(
                                    expanded = menu,
                                    onDismissRequest = { menu = false },
                                    containerColor = colors.raised,
                                ) {
                                    val isHome = db.settings.homeTag == item.id
                                    DropdownMenuItem(
                                        text = { Text(if (isHome) "Clear home" else "Set as home") },
                                        onClick = {
                                            menu = false
                                            onSetHomeTag(if (isHome) null else item)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Edit tag") },
                                        onClick = {
                                            menu = false
                                            onEditTag(item)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Delete tag", color = colors.danger) },
                                        onClick = {
                                            menu = false
                                            onDeleteTag(item)
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
            view == MoreView.Priorities -> LazyColumn {
                db.priorityGroups().forEach { (label, rawTasks) ->
                    val tasks = sortTasks(
                        filterViewTasks(db, rawTasks, priority, availableOnly),
                        sort,
                    )
                    if (tasks.isEmpty()) return@forEach
                    item(key = "prio-$label") {
                        SectionLabel(label)
                    }
                    items(tasks, key = { it.id }) { task ->
                        TaskCardSurface {
                            TaskRow(
                                task = task.copy(pending = task.id in pending),
                                onToggle = { onToggle(task) },
                                onClick = { onTask(task) },
                            )
                        }
                    }
                }
            }
            view == MoreView.Changed -> TaskList(
                tasks = sortTasks(
                    filterViewTasks(db, db.changedTasks(), priority, availableOnly),
                    sort,
                ),
                sort = sort,
                group = group,
                db = db,
                pending = pending,
                onToggle = onToggle,
                onTask = onTask,
            )
            view == MoreView.Attachments -> LazyColumn {
                val attachments = sortTasks(
                    filterViewTasks(db, db.attachmentTasks(), priority, availableOnly),
                    sort,
                )
                if (attachments.isEmpty()) {
                    item(key = "attachments-empty") {
                        Box(
                            modifier = Modifier.fillParentMaxSize(),
                            contentAlignment = Alignment.Center,
                        ) {
                            SpotEmptyState(
                                title = "No attachments yet",
                                body = "Files and links attached to tasks will gather here.",
                                art = { AttachmentsIllustration() },
                            )
                        }
                    }
                }
                groupSections(db, attachments, group, sort).forEach { section ->
                    section.label?.let { label ->
                        item(key = "attach-section-$label") { AttachmentSectionLabel(label) }
                    }
                items(section.tasks, key = { it.id }) { task ->
                    val selection = LocalTaskSelection.current
                    val selected = selection?.ids?.contains(task.id) == true
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 3.dp),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(18.dp))
                                .background(
                                    if (selected) colors.accent.copy(alpha = 0.10f) else colors.card,
                                )
                                .border(
                                    1.dp,
                                    if (selected) colors.accent.copy(alpha = 0.4f) else colors.hairline.copy(alpha = 0.7f),
                                    RoundedCornerShape(18.dp),
                                )
                                .clickable {
                                    if (selection != null) {
                                        selection.toggle(task.id)
                                    } else {
                                        onTask(task)
                                    }
                                }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (selection != null) {
                                Box(
                                    modifier = Modifier
                                        .size(22.dp)
                                        .clip(CircleShape)
                                        .border(
                                            1.5.dp,
                                            if (selected) colors.accent else colors.hairline,
                                            CircleShape,
                                        )
                                        .background(if (selected) colors.accent else Color.Transparent),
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
                                Spacer(modifier = Modifier.width(10.dp))
                            }
                            Box(
                                modifier = Modifier
                                    .size(36.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(colors.accent.copy(alpha = 0.12f)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.AttachFile,
                                    contentDescription = null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            Spacer(modifier = Modifier.width(11.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = task.title,
                                    style = MaterialTheme.typography.bodyMedium.copy(
                                        fontWeight = FontWeight.Medium,
                                    ),
                                    color = colors.ink,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Spacer(modifier = Modifier.height(1.dp))
                                val names = task.attachments.map { attachmentDisplayName(it) }
                                Text(
                                    text = if (names.size == 1) {
                                        names.first()
                                    } else {
                                        "${names.size} attachments · ${names.first()}"
                                    },
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.faint,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (selection == null) {
                                Spacer(modifier = Modifier.width(6.dp))
                                Icon(
                                    imageVector = Icons.Rounded.ChevronRight,
                                    contentDescription = null,
                                    tint = colors.faint.copy(alpha = 0.7f),
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                }
                }
            }
        }
    }

    if (purgeTarget != null) {
        AlertDialog(
            onDismissRequest = { purgeTarget = null },
            title = { Text("Delete forever?") },
            text = { Text("“${purgeTarget!!.title}” cannot be recovered.") },
            confirmButton = {
                TextButton(onClick = { onPurge(purgeTarget!!.id); purgeTarget = null }) {
                    Text("Delete", color = colors.danger)
                }
            },
            dismissButton = { TextButton(onClick = { purgeTarget = null }) { Text("Cancel") } },
            containerColor = colors.sheet,
        )
    }
}

@Composable
private fun NewTagRowCard(onNewTag: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(FlowSmallCardShape)
            .background(colors.card)
            .clickable(onClick = onNewTag)
            .padding(horizontal = 14.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(colors.accent.copy(alpha = 0.12f)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Rounded.Add,
                contentDescription = null,
                tint = colors.accent,
                modifier = Modifier.size(19.dp),
            )
        }
        Spacer(modifier = Modifier.width(12.dp))
        Text(
            text = "New tag",
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
            color = colors.ink,
        )
    }
}

@Composable
private fun SpotEmptyState(
    title: String,
    body: String? = null,
    art: @Composable () -> Unit,
) {
    val colors = flow
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 32.dp, vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        art()
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = colors.ink,
            textAlign = TextAlign.Center,
        )
        if (body != null) {
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = body,
                style = MaterialTheme.typography.bodyMedium,
                color = colors.faint,
                lineHeight = 21.sp,
                textAlign = TextAlign.Center,
            )
        }
    }
}

@Composable
private fun AttachmentSectionLabel(label: String) {
    val colors = flow
    val pill = label == "No priority" || label.startsWith("No ")
    if (pill) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 6.dp),
        ) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(50))
                    .background(colors.card)
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = colors.faint,
                )
            }
        }
        return
    }
    val color = when (label) {
        "High priority" -> colors.danger
        "Medium priority" -> colors.warning
        "Low priority" -> LowPriorityBlue
        else -> colors.accent
    }
    Text(
        text = label.uppercase(),
        style = MaterialTheme.typography.labelSmall,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.8.sp,
        color = color,
        modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 6.dp),
    )
}

@Composable
private fun TaskList(
    tasks: List<TaskView>,
    sort: String,
    group: String,
    db: Db,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onTask: (TaskView) -> Unit,
    emptyTitle: String? = null,
    emptyBody: String? = null,
    emptyArt: (@Composable () -> Unit)? = null,
) {
    val sections = groupSections(db, tasks, group, sort)
    LazyColumn(contentPadding = PaddingValues(bottom = 20.dp)) {
        if (tasks.isEmpty()) {
            item(key = "empty") {
                if (emptyArt != null && emptyTitle != null) {
                    Box(
                        modifier = Modifier.fillParentMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        SpotEmptyState(title = emptyTitle, body = emptyBody, art = emptyArt)
                    }
                } else {
                    Text(
                        text = "Nothing here.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = flow.faint,
                        modifier = Modifier.padding(20.dp),
                    )
                }
            }
        }
        sections.forEach { section ->
            section.label?.let { label ->
                item(key = "section-$label") { SectionLabel(label) }
            }
            items(section.tasks, key = { it.id }) { task ->
                TaskCardSurface {
                    TaskRow(
                        task = task.copy(pending = task.id in pending),
                        onToggle = { onToggle(task) },
                        onClick = { onTask(task) },
                    )
                }
            }
        }
    }
}

private data class SearchedPlace(
    val geo: GeoDto,
    val name: String,
    val countryCode: String? = null,
    val countryName: String? = null,
)

@Composable
private fun NearbyList(
    db: Db,
    onOpenTag: (TagDto) -> Unit,
    nearbyMapKind: String,
    onNearbyMapKindChange: (String) -> Unit,
    onMapTouchChange: (Boolean) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var deviceLocation by remember { mutableStateOf<GeoDto?>(null) }
    var searchedPlace by remember { mutableStateOf<SearchedPlace?>(null) }
    var showPlaceSearch by remember { mutableStateOf(false) }
    var locationDenied by remember { mutableStateOf(false) }
    var permissionAsked by remember { mutableStateOf(false) }
    var allPlaces by remember { mutableStateOf(false) }
    var originCountry by remember { mutableStateOf<PlaceInfo?>(null) }
    var placeCountries by remember { mutableStateOf<Map<String, String?>>(emptyMap()) }
    var fullMap by remember { mutableStateOf(false) }
    val mapKind = if (nearbyMapKind == "radar") NearbyMapKind.Radar else NearbyMapKind.Street
    val changeMapKind: (NearbyMapKind) -> Unit = { kind ->
        onNearbyMapKindChange(if (kind == NearbyMapKind.Radar) "radar" else "street")
    }
    var focusNonce by remember { mutableStateOf(0) }
    var selectedTagId by remember { mutableStateOf<String?>(null) }
    val listState = rememberLazyListState()

    val homeTagId = db.settings.homeTag
    val homeTag = homeTagId?.let { db.tags[it] }
    val homeLocation = homeTag?.location
    val homeName = homeTag?.let { db.tagPath(it.id) ?: it.name }
    // A located home tag anchors Nearby until the user picks phone location
    // or searches for another place.
    var preferPhone by remember { mutableStateOf(homeLocation == null) }

    val locationPermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        if (grants.values.any { it }) {
            locationDenied = false
            scope.launch {
                var fix = DeviceLocation.current(context)
                if (fix == null) {
                    kotlinx.coroutines.delay(700)
                    fix = DeviceLocation.current(context)
                }
                if (fix != null) deviceLocation = fix
            }
        } else {
            locationDenied = true
        }
    }
    fun refreshPhoneLocation() {
        scope.launch {
            var fix = DeviceLocation.current(context)
            if (fix == null) {
                kotlinx.coroutines.delay(700)
                fix = DeviceLocation.current(context)
            }
            if (fix != null) {
                deviceLocation = fix
                locationDenied = false
            }
        }
    }
    fun choosePhoneLocation() {
        preferPhone = true
        if (DeviceLocation.hasForeground(context)) {
            refreshPhoneLocation()
        } else {
            locationPermission.launch(
                arrayOf(
                    Manifest.permission.ACCESS_FINE_LOCATION,
                    Manifest.permission.ACCESS_COARSE_LOCATION,
                ),
            )
        }
    }
    LaunchedEffect(Unit) {
        if (DeviceLocation.hasForeground(context)) {
            refreshPhoneLocation()
        } else if (!permissionAsked) {
            permissionAsked = true
            locationPermission.launch(
                arrayOf(
                    Manifest.permission.ACCESS_FINE_LOCATION,
                    Manifest.permission.ACCESS_COARSE_LOCATION,
                ),
            )
        }
    }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        if (DeviceLocation.hasForeground(context)) {
            refreshPhoneLocation()
        }
    }
    BackHandler(enabled = fullMap) { fullMap = false }

    val savedPlaces = db.tags.values
        .filter { it.location != null }
        .sortedBy { it.name.lowercase() }
        .map { (db.tagPath(it.id) ?: it.name) to it.location!! }
    val searchedName = searchedPlace?.name
    val resolvingWithPhone = searchedPlace == null && preferPhone && deviceLocation != null
    val resolvingWithHome = searchedPlace == null && !resolvingWithPhone && homeLocation != null
    val searched = searchedPlace
    val origin = when {
        searched != null -> searched.geo
        resolvingWithPhone -> deviceLocation
        resolvingWithHome -> homeLocation
        deviceLocation != null -> deviceLocation
        else -> db.settings.currentLocation
    }
    val radius = db.settings.nearbyRadiusKm
    val located = if (origin == null) {
        emptyList()
    } else {
        db.tags.values
            .mapNotNull { tag ->
                tag.location?.let { place -> tag to distanceKm(origin, place) }
            }
            .sortedBy { (_, km) -> km }
    }
    val nearby = located.filter { (_, km) -> km <= radius }
    val allPlacesShown = remember(located, originCountry?.countryCode, placeCountries) {
        scopeAllPlaces(located, originCountry?.countryCode, placeCountries)
    }
    val shown = if (allPlaces) allPlacesShown else nearby
    val placeCounts = remember(db, origin?.lat, origin?.lon) { db.nearbyPlaceCounts(origin) }
    val places = shown.map { (tag, km) ->
        NearbyMapPlace(tag = tag, distanceKm = km, taskCount = placeCounts[tag.id] ?: 0)
    }
    LaunchedEffect(origin?.lat, origin?.lon, searchedPlace?.countryCode, searchedPlace?.countryName) {
        val point = origin
        if (point == null) {
            originCountry = null
            return@LaunchedEffect
        }
        val picked = searchedPlace
        if (picked != null && picked.geo == point && !picked.countryCode.isNullOrBlank()) {
            originCountry = PlaceInfo(picked.countryCode, picked.countryName)
            return@LaunchedEffect
        }
        originCountry = null
        reverseGeocodeCountry(context, point)?.let { originCountry = it }
    }
    LaunchedEffect(
        allPlaces,
        originCountry?.countryCode,
        located.map { Triple(it.first.id, it.first.location?.lat, it.first.location?.lon) },
    ) {
        if (!allPlaces || originCountry == null) return@LaunchedEffect
        val pending = located.map { it.first }.filter { it.id !in placeCountries }
        if (pending.isEmpty()) return@LaunchedEffect
        val resolved = mutableMapOf<String, String?>()
        for (tag in pending) {
            val location = tag.location ?: continue
            resolved[tag.id] = reverseGeocodeCountry(context, location)?.countryCode
        }
        placeCountries = placeCountries + resolved
    }
    LaunchedEffect(origin, places.map { it.tag.id }, allPlaces) {
        if (places.none { it.tag.id == selectedTagId }) selectedTagId = null
    }
    val hasPermission = DeviceLocation.hasForeground(context)
    val sourceLabel = when {
        searchedName != null -> "Using searched place · $searchedName"
        resolvingWithPhone -> "Using your phone's location"
        resolvingWithHome -> "Using home · $homeName"
        origin != null -> db.settings.currentLocationName?.let { "Using library location · $it" }
            ?: if (locationDenied) "Using library location · location denied" else "Using library location"
        else -> ""
    }

    fun selectPlace(tag: TagDto) {
        selectedTagId = tag.id
        focusNonce += 1
        if (!fullMap) {
            val index = places.indexOfFirst { it.tag.id == tag.id }
            if (index >= 0) {
                scope.launch { listState.animateScrollToItem(index + 1) }
            }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        NearbyPlaceSearchBar(
            activeName = searchedName,
            onClick = { showPlaceSearch = true },
            onClear = {
                searchedPlace = null
                selectedTagId = null
            },
        )

        if (origin == null) {
            Box(
                modifier = Modifier.fillMaxWidth().weight(1f),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    SpotEmptyState(
                        title = if (hasPermission) "Finding your location…" else "Location needed",
                        body = when {
                            hasPermission -> "Your tagged places will appear once the phone finds you."
                            homeTag != null -> "Add a location to ${homeTag.name} in Tags to use it as home, allow location access, or search for a place above."
                            else -> "Allow location access, search for a place above, or geotag a tag and set it as home in Tags."
                        },
                        art = { NearbyIllustration() },
                    )
                    TextButton(
                        onClick = { choosePhoneLocation() },
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 2.dp),
                    ) {
                        Text(
                            text = if (hasPermission) {
                                "Try again"
                            } else if (locationDenied) {
                                "Allow location"
                            } else {
                                "Use my location"
                            },
                            color = colors.accent,
                        )
                    }
                }
            }
        } else if (fullMap) {
            if (mapKind == NearbyMapKind.Street) {
                NearbyStreetMap(
                    origin = origin,
                    places = places,
                    allPlaces = allPlaces,
                    onAllPlacesChange = { allPlaces = it },
                    selectedTagId = selectedTagId,
                    onSelect = { selectPlace(it) },
                    onOpen = onOpenTag,
                    fullMap = true,
                    onFullMapChange = { fullMap = it },
                    onMapKindChange = changeMapKind,
                    homeTagId = homeTagId,
                    focusNonce = focusNonce,
                    onMapTouchChange = onMapTouchChange,
                    modifier = Modifier.fillMaxWidth().weight(1f),
                    rounded = false,
                )
            } else {
                NearbySchematicMap(
                    origin = origin,
                    places = places,
                    radiusKm = radius,
                    allPlaces = allPlaces,
                    onAllPlacesChange = { allPlaces = it },
                    selectedTagId = selectedTagId,
                    onSelect = { selectPlace(it) },
                    onOpen = onOpenTag,
                    fullMap = true,
                    onFullMapChange = { fullMap = it },
                    onMapKindChange = changeMapKind,
                    homeTagId = homeTagId,
                    focusNonce = focusNonce,
                    onMapTouchChange = onMapTouchChange,
                    modifier = Modifier.fillMaxWidth().weight(1f),
                    rounded = false,
                )
            }
        } else {
            if (mapKind == NearbyMapKind.Street) {
                NearbyStreetMap(
                    origin = origin,
                    places = places,
                    allPlaces = allPlaces,
                    onAllPlacesChange = { allPlaces = it },
                    selectedTagId = selectedTagId,
                    onSelect = { selectPlace(it) },
                    onOpen = onOpenTag,
                    fullMap = false,
                    onFullMapChange = { fullMap = it },
                    onMapKindChange = changeMapKind,
                    homeTagId = homeTagId,
                    focusNonce = focusNonce,
                    onMapTouchChange = onMapTouchChange,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(232.dp)
                        .padding(horizontal = 12.dp, vertical = 4.dp),
                    rounded = true,
                )
            } else {
                NearbySchematicMap(
                    origin = origin,
                    places = places,
                    radiusKm = radius,
                    allPlaces = allPlaces,
                    onAllPlacesChange = { allPlaces = it },
                    selectedTagId = selectedTagId,
                    onSelect = { selectPlace(it) },
                    onOpen = onOpenTag,
                    fullMap = false,
                    onFullMapChange = { fullMap = it },
                    onMapKindChange = changeMapKind,
                    homeTagId = homeTagId,
                    focusNonce = focusNonce,
                    onMapTouchChange = onMapTouchChange,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(232.dp)
                        .padding(horizontal = 12.dp, vertical = 4.dp),
                    rounded = true,
                )
            }
            val regionName = originCountry?.countryName?.takeIf { it.isNotBlank() }
            if (places.isEmpty()) {
                val body = when {
                    located.isEmpty() ->
                        "Geotag a tag to place it on Nearby."
                    allPlaces && regionName != null ->
                        "No tagged places in $regionName."
                    allPlaces ->
                        "No tagged places within ${ALL_PLACES_FALLBACK_KM.toInt()} km of this area."
                    searchedName != null ->
                        "No tagged places within ${radius.toInt()} km of $searchedName."
                    resolvingWithHome ->
                        "No tagged places within ${radius.toInt()} km of home ($homeName)."
                    resolvingWithPhone ->
                        "No tagged places within ${radius.toInt()} km of your phone."
                    else ->
                        "No tagged places within ${radius.toInt()} km of the library location."
                }
                val emptyTitle = when {
                    located.isEmpty() -> "No tagged places yet"
                    allPlaces && regionName != null -> "Nothing in $regionName"
                    allPlaces -> "Nothing in this area"
                    else -> "Nothing nearby"
                }
                Box(
                    modifier = Modifier.fillMaxWidth().weight(1f),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        SpotEmptyState(
                            title = emptyTitle,
                            body = body,
                            art = { NearbyIllustration() },
                        )
                        if (!allPlaces && located.isNotEmpty()) {
                            TextButton(
                                onClick = { allPlaces = true },
                                modifier = Modifier.padding(horizontal = 20.dp, vertical = 2.dp),
                            ) {
                                Text(
                                    text = if (regionName != null) {
                                        "Show all places in $regionName"
                                    } else {
                                        "Show all places"
                                    },
                                    color = colors.accent,
                                )
                            }
                        }
                        if (!resolvingWithPhone) {
                            TextButton(
                                onClick = {
                                    searchedPlace = null
                                    selectedTagId = null
                                    allPlaces = false
                                    choosePhoneLocation()
                                },
                                modifier = Modifier.padding(horizontal = 20.dp, vertical = 2.dp),
                            ) {
                                Text("Use my location", color = colors.accent)
                            }
                        }
                    }
                }
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier.weight(1f),
                    contentPadding = PaddingValues(bottom = 20.dp),
                ) {
                    item(key = "nearby-header") {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(start = 20.dp, end = 8.dp, top = 8.dp, bottom = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = when {
                                        allPlaces && regionName != null ->
                                            "ALL PLACES · ${regionName.uppercase(Locale.getDefault())}"
                                        allPlaces -> "ALL PLACES · NEARBY REGION"
                                        else -> "WITHIN ${radius.toInt()} KM"
                                    },
                                    style = MaterialTheme.typography.labelSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    color = colors.faint,
                                )
                                Text(
                                    text = sourceLabel,
                                    style = MaterialTheme.typography.labelMedium,
                                    color = colors.faint,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.padding(top = 2.dp),
                                )
                            }
                            if (homeLocation != null && !resolvingWithHome) {
                                TextButton(
                                    onClick = {
                                        searchedPlace = null
                                        selectedTagId = null
                                        preferPhone = false
                                    },
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.Home,
                                        contentDescription = null,
                                        tint = colors.accent,
                                        modifier = Modifier.size(14.dp),
                                    )
                                    Spacer(modifier = Modifier.width(3.dp))
                                    Text(
                                        text = "Home",
                                        color = colors.accent,
                                        style = MaterialTheme.typography.labelMedium,
                                    )
                                }
                            }
                            TextButton(
                                onClick = {
                                    searchedPlace = null
                                    selectedTagId = null
                                    choosePhoneLocation()
                                },
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                            ) {
                                Text(
                                    text = if (resolvingWithPhone) "Update" else "Use my location",
                                    color = colors.accent,
                                    style = MaterialTheme.typography.labelMedium,
                                )
                            }
                        }
                    }
                    items(places, key = { it.tag.id }) { place ->
                        val tag = place.tag
                        val selected = tag.id == selectedTagId
                        val shape = FlowSmallCardShape
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 2.dp)
                                .clip(shape)
                                .background(if (selected) colors.accent.copy(alpha = 0.10f) else colors.card)
                                .then(
                                    if (selected) {
                                        Modifier.border(1.dp, colors.accent.copy(alpha = 0.55f), shape)
                                    } else {
                                        Modifier
                                    },
                                )
                                .clickable {
                                    selectedTagId = tag.id
                                    focusNonce += 1
                                    onOpenTag(tag)
                                }
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            val rowIsHome = tag.id == homeTagId
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .clip(RoundedCornerShape(13.dp))
                                    .background(colors.accent.copy(alpha = 0.12f)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (rowIsHome) Icons.Rounded.Home else Icons.Rounded.Place,
                                    contentDescription = if (rowIsHome) "Home tag" else null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(19.dp),
                                )
                            }
                            Spacer(modifier = Modifier.width(12.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = tag.name,
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                                    color = colors.ink,
                                )
                                Text(
                                    text = nearbyDistanceLine(place, homeTagId),
                                    style = MaterialTheme.typography.labelMedium,
                                    color = colors.faint,
                                )
                            }
                            Icon(
                                imageVector = Icons.Outlined.ChevronRight,
                                contentDescription = null,
                                tint = colors.faint,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                }
            }
        }
    }

    if (showPlaceSearch) {
        NearbyPlaceSearchSheet(
            savedPlaces = savedPlaces,
            onSelect = { geo, name, countryCode, countryName ->
                searchedPlace = SearchedPlace(geo, name, countryCode, countryName)
                originCountry = countryCode?.takeIf { it.isNotBlank() }?.let {
                    PlaceInfo(it, countryName)
                }
                selectedTagId = null
                allPlaces = false
                showPlaceSearch = false
            },
            onDismiss = { showPlaceSearch = false },
        )
    }
}

private fun distanceKm(origin: GeoDto, place: GeoDto): Double {
    val earth = 6371.0
    val dLat = Math.toRadians(place.lat - origin.lat)
    val dLon = Math.toRadians(place.lon - origin.lon)
    val a = kotlin.math.sin(dLat / 2) * kotlin.math.sin(dLat / 2) +
        kotlin.math.cos(Math.toRadians(origin.lat)) *
        kotlin.math.cos(Math.toRadians(place.lat)) *
        kotlin.math.sin(dLon / 2) * kotlin.math.sin(dLon / 2)
    return earth * 2 * kotlin.math.atan2(kotlin.math.sqrt(a), kotlin.math.sqrt(1 - a))
}

@Composable
private fun ReviewPanel(
    db: Db,
    weekStartsMonday: Boolean,
    onReview: (ProjectDto) -> Unit,
    onReschedule: (ProjectDto, LocalDate) -> Unit,
    onProject: (ProjectDto) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    val today = remember { LocalDate.now() }
    var month by remember { mutableStateOf(YearMonth.from(today)) }
    var selected by remember { mutableStateOf<LocalDate?>(null) }

    val open = remember(db) {
        db.projects.values.filter {
            !it.isArchived && it.isOpen
        }
    }
    val byDay = remember(db) {
        open.mapNotNull { project ->
            project.nextReview?.let { text ->
                runCatching { LocalDate.parse(text) }.getOrNull()?.let { it to project }
            }
        }
            .groupBy({ it.first }, { it.second })
            .mapValues { (_, items) -> items.sortedBy { it.name.lowercase() } }
    }
    val due = remember(db) { db.reviewProjects() }
    val selectedDay = selected
    val listed = remember(due, selectedDay, byDay) {
        if (selectedDay == null) due else byDay[selectedDay].orEmpty()
    }

    fun pickDate(project: ProjectDto) {
        val initial = project.nextReview
            ?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
            ?: LocalDate.now()
        DatePickerDialog(
            context,
            { _, year, monthIndex, day ->
                val date = LocalDate.of(year, monthIndex + 1, day)
                onReschedule(project, date)
                selected = date
                month = YearMonth.from(date)
            },
            initial.year,
            initial.monthValue - 1,
            initial.dayOfMonth,
        ).show()
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = 110.dp),
    ) {
        item(key = "review-calendar") {
            ReviewMonthCard(
                month = month,
                weekStartsMonday = weekStartsMonday,
                today = today,
                selected = selectedDay,
                counts = byDay.mapValues { it.value.size },
                onMonth = {
                    month = it
                    selected = null
                },
                onToday = {
                    month = YearMonth.from(today)
                    selected = today
                },
                onSelect = { date ->
                    selected = if (selected == date) null else date
                },
            )
        }
        if (selectedDay != null) {
            item(key = "review-selected") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 20.dp, end = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Reviews on ${selectedDay.format(DateTimeFormatter.ofPattern("MMM d"))}",
                        style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = colors.ink,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = { selected = null }) {
                        Text("All due", color = colors.accent)
                    }
                }
            }
        }
        if (listed.isEmpty()) {
            if (selectedDay == null) {
                item(key = "review-empty") {
                    Box(
                        modifier = Modifier.fillParentMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        SpotEmptyState(
                            title = "Nothing to review",
                            body = "Projects due for review will appear here.",
                            art = { ReviewIllustration() },
                        )
                    }
                }
            } else {
                item(key = "review-day-empty") {
                    Text(
                        text = "No reviews on ${selectedDay.format(DateTimeFormatter.ofPattern("MMM d"))}.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.faint,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 18.dp),
                    )
                }
            }
        }
        items(listed, key = { it.id }) { project ->
            val next = project.nextReview?.let {
                runCatching { LocalDate.parse(it) }.getOrNull()
            }
            val isDue = next != null && !next.isAfter(LocalDate.now())
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onProject(project) }
                    .padding(start = 20.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        project.name,
                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                        color = colors.ink,
                    )
                    Text(
                        text = when {
                            next == null -> "Review due"
                            isDue -> "Review due ${next.format(DateTimeFormatter.ofPattern("MMM d"))}"
                            else -> "Review ${next.format(DateTimeFormatter.ofPattern("MMM d"))}"
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = if (isDue) colors.warning else colors.faint,
                    )
                }
                IconButton(onClick = { pickDate(project) }) {
                    Icon(
                        imageVector = Icons.Outlined.CalendarMonth,
                        contentDescription = "Reschedule review",
                        tint = colors.faint,
                        modifier = Modifier.size(19.dp),
                    )
                }
                TextButton(onClick = { onReview(project) }) {
                    Text("Reviewed", color = colors.accent)
                }
            }
        }
    }
}

@Composable
private fun ReviewMonthCard(
    month: YearMonth,
    weekStartsMonday: Boolean,
    today: LocalDate,
    selected: LocalDate?,
    counts: Map<LocalDate, Int>,
    onMonth: (YearMonth) -> Unit,
    onToday: () -> Unit,
    onSelect: (LocalDate) -> Unit,
) {
    val colors = flow
    val locale = Locale.getDefault()
    val monthCount = remember(month, counts) {
        counts.keys.count { YearMonth.from(it) == month }
    }
    val startIndex = if (weekStartsMonday) 1 else 7
    val firstOffset = (month.atDay(1).dayOfWeek.value - startIndex + 7) % 7
    val total = firstOffset + month.lengthOfMonth()
    val weeks = (total + 6) / 7
    val weekdays = (0..6).map { column ->
        val dayOfWeek = java.time.DayOfWeek.of(((startIndex - 1 + column) % 7) + 1)
        dayOfWeek.getDisplayName(TextStyle.NARROW, locale)
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .clip(FlowCardShape)
            .background(colors.card)
            .padding(horizontal = 12.dp, vertical = 12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "Reviews",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                color = colors.faint,
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = "$monthCount this month",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
        }
        Spacer(modifier = Modifier.height(2.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = month.format(DateTimeFormatter.ofPattern("MMMM yyyy", locale)),
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = colors.ink,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = { onMonth(month.minusMonths(1)) }, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = Icons.Rounded.ChevronLeft,
                    contentDescription = "Previous month",
                    tint = colors.faint,
                    modifier = Modifier.size(20.dp),
                )
            }
            TextButton(
                onClick = onToday,
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
            ) {
                Text("Today", style = MaterialTheme.typography.labelMedium, color = colors.accent)
            }
            IconButton(onClick = { onMonth(month.plusMonths(1)) }, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = Icons.Rounded.ChevronRight,
                    contentDescription = "Next month",
                    tint = colors.faint,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
        Spacer(modifier = Modifier.height(4.dp))
        Row(modifier = Modifier.fillMaxWidth()) {
            weekdays.forEach { letter ->
                Text(
                    text = letter,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        Spacer(modifier = Modifier.height(2.dp))
        repeat(weeks) { week ->
            Row(modifier = Modifier.fillMaxWidth()) {
                repeat(7) { column ->
                    val index = week * 7 + column
                    val day = index - firstOffset + 1
                    if (day in 1..month.lengthOfMonth()) {
                        val date = month.atDay(day)
                        val isToday = date == today
                        val isSelected = date == selected
                        val count = counts[date] ?: 0
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .height(42.dp)
                                .padding(2.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(
                                    when {
                                        isSelected -> colors.accent
                                        isToday -> colors.accent.copy(alpha = 0.12f)
                                        else -> Color.Transparent
                                    },
                                )
                                .clickable { onSelect(date) },
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Text(
                                text = "$day",
                                style = MaterialTheme.typography.labelLarge.copy(
                                    fontWeight = if (isToday || isSelected) {
                                        FontWeight.SemiBold
                                    } else {
                                        FontWeight.Normal
                                    },
                                ),
                                color = when {
                                    isSelected -> colors.onAccent
                                    isToday -> colors.accent
                                    else -> colors.ink
                                },
                            )
                            Box(
                                modifier = Modifier
                                    .padding(top = 2.dp)
                                    .size(4.dp)
                                    .clip(CircleShape)
                                    .background(
                                        when {
                                            count <= 0 -> Color.Transparent
                                            isSelected -> colors.onAccent
                                            else -> colors.accent
                                        },
                                    ),
                            )
                        }
                    } else {
                        Spacer(modifier = Modifier.weight(1f).height(42.dp).padding(2.dp))
                    }
                }
            }
        }
        if (monthCount > 0) {
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Tap a day to see its reviews.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
        }
    }
}
