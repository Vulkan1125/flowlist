package dev.flowlist.android.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.PhoneCalendarStore
import dev.flowlist.android.data.PhoneEvent
import dev.flowlist.android.data.Snapshot
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.forecastProjectDays
import dev.flowlist.android.data.forecastTaskDays
import dev.flowlist.android.data.forecastUndated
import dev.flowlist.android.data.isActive
import dev.flowlist.android.data.taskViews
import kotlin.math.abs
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
fun ForecastScreen(
    view: String,
    sort: String,
    priority: String = "all",
    availableOnly: Boolean = false,
    dueOnly: Boolean = false,
    planned: Boolean = true,
    onDueOnlyChange: (Boolean) -> Unit = {},
    onPlannedChange: (Boolean) -> Unit = {},
    onCalendarEventsChange: (Boolean) -> Unit = {},
    onResetFilters: (Boolean) -> Unit = {},
    onViewChange: (String) -> Unit,
    snapshot: Snapshot?,
    weekStartsMonday: Boolean,
    swipeActions: Boolean,
    children: Map<String, List<TaskView>>,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onProject: (dev.flowlist.android.data.ProjectDto) -> Unit,
    calendarEvents: Boolean = false,
    calendarHidden: Set<String> = emptySet(),
) {
    val colors = flow
    val monthMode = view != "agenda"
    val today = LocalDate.now()
    var selectedKey by rememberSaveable { mutableStateOf(today.toString()) }
    var expanded by rememberSaveable { mutableStateOf(false) }
    var showFilters by rememberSaveable { mutableStateOf(false) }
    val selected = LocalDate.parse(selectedKey)
    val month = YearMonth.from(selected)
    val dayFormatter = remember { DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()) }
    val context = LocalContext.current
    var calendarRefresh by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { calendarRefresh += 1 }
    val calendarAvailable = PhoneCalendarStore.hasPermission(context)

    val visibleIds = remember(snapshot, priority, availableOnly) {
        val db = snapshot?.db ?: return@remember emptySet<String>()
        filterViewTasks(db, db.taskViews(), priority, availableOnly).map { it.id }.toSet()
    }
    val taskDaysAll = remember(snapshot, dueOnly, planned) {
        snapshot?.db?.forecastTaskDays(dueOnly, planned).orEmpty()
    }
    val taskDays = remember(taskDaysAll, visibleIds) {
        taskDaysAll.mapValues { (_, tasks) -> tasks.filter { it.id in visibleIds } }
            .filterValues { it.isNotEmpty() }
    }
    val projectDays = remember(snapshot, dueOnly, planned) {
        snapshot?.db?.forecastProjectDays(dueOnly, planned).orEmpty()
    }
    val undated = remember(snapshot, visibleIds) {
        val (tagged, flagged) = snapshot?.db?.forecastUndated()
            ?: (emptyList<TaskView>() to emptyList<TaskView>())
        tagged.filter { it.id in visibleIds } to flagged.filter { it.id in visibleIds }
    }
    val tagged = undated.first
    val flagged = undated.second
    val agendaHorizon = today.plusDays(30)
    val eventsFrom = remember(monthMode, today, month, weekStartsMonday) {
        if (monthMode) startOfWeek(month.atDay(1), weekStartsMonday).minusWeeks(1) else today
    }
    val eventsTo = remember(monthMode, today, month, weekStartsMonday) {
        if (monthMode) {
            startOfWeek(month.atDay(1), weekStartsMonday).plusWeeks(6).plusDays(6)
        } else {
            agendaHorizon
        }
    }
    val phoneEvents by produceState(
        initialValue = emptyList<PhoneEvent>(),
        calendarEvents,
        calendarHidden,
        eventsFrom,
        eventsTo,
        calendarRefresh,
    ) {
        value = if (!calendarEvents || !PhoneCalendarStore.hasPermission(context)) {
            emptyList()
        } else {
            withContext(Dispatchers.IO) {
                PhoneCalendarStore.events(context, eventsFrom, eventsTo, calendarHidden)
            }
        }
    }
    val eventDays = remember(phoneEvents) { phoneEvents.groupBy { it.localDate() } }
    val counts = remember(taskDays, projectDays, eventDays) {
        val merged = taskDays.keys + projectDays.keys + eventDays.keys
        merged.associateWith { date ->
            (taskDays[date]?.size ?: 0) +
                (projectDays[date]?.size ?: 0) +
                (eventDays[date]?.size ?: 0)
        }
    }
    val dayTasks = remember(taskDays, selected, sort) {
        sortTasks(taskDays[selected].orEmpty(), sort)
    }
    val dayProjects = projectDays[selected].orEmpty()
    val dayEvents = eventDays[selected].orEmpty()
    val agendaDays = remember(taskDays, agendaHorizon) {
        taskDays.filterKeys { !it.isAfter(agendaHorizon) }
    }
    val agendaProjects = remember(projectDays, agendaHorizon) {
        projectDays.filterKeys { !it.isAfter(agendaHorizon) }
    }

    fun shiftMonth(step: Long) {
        val next = YearMonth.from(selected).plusMonths(step)
        selectedKey = if (YearMonth.from(today) == next) today.toString() else next.atDay(1).toString()
    }

    Column(modifier = Modifier.fillMaxSize()) {
        val filtersActive = dueOnly || !planned || (calendarAvailable && calendarEvents)
        val filterSummary = when {
            dueOnly -> "Due only"
            !planned -> "Planned off"
            calendarAvailable && calendarEvents -> "Calendar on"
            else -> "Filters"
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(colors.card)
                    .border(1.dp, colors.hairline.copy(alpha = 0.85f), CircleShape)
                    .padding(3.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    SegmentPill("Month", monthMode) { onViewChange("month") }
                    SegmentPill("Agenda", !monthMode) { onViewChange("agenda") }
                }
            }
            Spacer(modifier = Modifier.weight(1f))
            Surface(
                onClick = { showFilters = true },
                shape = CircleShape,
                color = if (filtersActive) colors.accent.copy(alpha = 0.13f) else colors.card,
                contentColor = if (filtersActive) colors.accent else colors.ink,
                border = BorderStroke(
                    1.dp,
                    if (filtersActive) {
                        colors.accent.copy(alpha = 0.35f)
                    } else {
                        colors.hairline.copy(alpha = 0.85f)
                    },
                ),
                tonalElevation = 0.dp,
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Tune,
                        contentDescription = null,
                        tint = if (filtersActive) colors.accent else colors.ink,
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = filterSummary,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = if (filtersActive) colors.accent else colors.ink,
                        maxLines = 1,
                    )
                }
            }
        }

        if (!monthMode) {
            ForecastList(
                modifier = Modifier.weight(1f),
                swipeActions = swipeActions,
                children = children,
                groups = agendaDays,
                projectGroups = agendaProjects,
                tagged = tagged,
                flagged = flagged,
                sort = sort,
                pending = pending,
                onToggle = onToggle,
                onClick = onClick,
                onTrash = onTrash,
                onProject = onProject,
                calendarEvents = eventDays,
            )
            return@Column
        }

        LazyColumn(
            modifier = Modifier.weight(1f),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(
                top = 8.dp,
                bottom = 120.dp,
            ),
        ) {
            item(key = "month-card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp)
                        .clip(FlowCardShape)
                        .background(colors.card),
                ) {
                    ForecastCalendar(
                        expanded = expanded,
                        today = today,
                        selected = selected,
                        month = month,
                        weekStartsMonday = weekStartsMonday,
                        counts = counts,
                        onToday = { selectedKey = today.toString() },
                        onPrevious = {
                            if (expanded) {
                                shiftMonth(-1)
                            } else {
                                selectedKey = selected.minusWeeks(1).toString()
                            }
                        },
                        onNext = {
                            if (expanded) {
                                shiftMonth(1)
                            } else {
                                selectedKey = selected.plusWeeks(1).toString()
                            }
                        },
                        onSelect = { selectedKey = it.toString() },
                        onWeekChange = { selectedKey = it.toString() },
                        onExpandedChange = {
                            expanded = it
                            if (!it && selected < today) {
                                selectedKey = today.toString()
                            }
                        },
                    )
                }
            }
            item(key = "month-day-heading") {
                Text(
                    text = selected.format(dayFormatter),
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.ink,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 20.dp, end = 20.dp, top = 22.dp, bottom = 8.dp),
                )
            }
            if (dayTasks.isEmpty() && dayProjects.isEmpty() && dayEvents.isEmpty()) {
                item(key = "month-day-empty") {
                    Text(
                        text = "Nothing on this day.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.faint,
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 14.dp),
                    )
                }
            } else {
                val showGroupLabels = listOf(
                    dayEvents.isNotEmpty(),
                    dayProjects.isNotEmpty(),
                    dayTasks.isNotEmpty(),
                ).count { it } > 1
                if (dayEvents.isNotEmpty()) {
                    if (showGroupLabels) {
                        item(key = "month-day-calendar") { SectionLabel("Calendar") }
                    }
                    items(dayEvents, key = { "event-${it.id}" }) { event ->
                        CalendarEventRow(event)
                    }
                }
                if (dayProjects.isNotEmpty()) {
                    if (showGroupLabels) {
                        item(key = "month-day-projects") { SectionLabel("Projects") }
                    }
                    items(dayProjects, key = { "project-${it.id}" }) { project ->
                        ForecastProjectRow(project = project, onOpen = { onProject(project) })
                    }
                }
                if (dayTasks.isNotEmpty() && showGroupLabels) {
                    item(key = "month-day-tasks") { SectionLabel("Tasks") }
                }
                items(dayTasks, key = { it.id }) { task ->
                    TaskTreeItem(
                        task = task,
                        children = children,
                        pending = task.id in pending,
                        swipeActions = swipeActions,
                        depth = 0,
                        onToggle = onToggle,
                        onTrash = onTrash,
                        onClick = onClick,
                    )
                }
            }
        }
    }
    if (showFilters) {
        ForecastFiltersSheet(
            planned = planned,
            dueOnly = dueOnly,
            calendarAvailable = calendarAvailable,
            calendarEvents = calendarEvents,
            onPlannedChange = onPlannedChange,
            onDueOnlyChange = onDueOnlyChange,
            onCalendarEventsChange = onCalendarEventsChange,
            onResetFilters = { onResetFilters(calendarAvailable && calendarEvents) },
            onDismiss = { showFilters = false },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ForecastFiltersSheet(
    planned: Boolean,
    dueOnly: Boolean,
    calendarAvailable: Boolean,
    calendarEvents: Boolean,
    onPlannedChange: (Boolean) -> Unit,
    onDueOnlyChange: (Boolean) -> Unit,
    onCalendarEventsChange: (Boolean) -> Unit,
    onResetFilters: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        modifier = Modifier.flowSheetInsets(),
        sheetState = sheet,
        containerColor = colors.sheet,
        shape = FlowSheetShape,
        dragHandle = { SheetHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 22.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "FILTERS",
                        style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 1.1.sp),
                        color = colors.accent,
                    )
                    Text(
                        text = "Forecast dates",
                        style = MaterialTheme.typography.headlineSmall,
                        color = colors.ink,
                    )
                }
                Surface(
                    onClick = onDismiss,
                    modifier = Modifier.size(40.dp),
                    shape = CircleShape,
                    color = colors.field,
                    contentColor = colors.ink,
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Close filters",
                            tint = colors.ink,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(14.dp))
            FilterToggleRow(
                title = "Planned dates",
                body = if (dueOnly) {
                    "Not used while due dates only is on"
                } else {
                    "Include tasks planned for a date"
                },
                checked = planned,
                enabled = !dueOnly,
                onCheckedChange = onPlannedChange,
            )
            Spacer(modifier = Modifier.height(8.dp))
            FilterToggleRow(
                title = "Due dates only",
                body = "Only show tasks with a due date",
                checked = dueOnly,
                enabled = true,
                onCheckedChange = onDueOnlyChange,
            )
            if (calendarAvailable) {
                Spacer(modifier = Modifier.height(8.dp))
                FilterToggleRow(
                    title = "Calendar events",
                    body = "Show phone calendar dates on Forecast",
                    checked = calendarEvents,
                    enabled = true,
                    onCheckedChange = onCalendarEventsChange,
                )
            }
            if (dueOnly || !planned || (calendarAvailable && calendarEvents)) {
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = "Reset filters",
                    style = MaterialTheme.typography.labelLarge,
                    color = colors.accent,
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(onClick = onResetFilters)
                        .padding(horizontal = 10.dp, vertical = 10.dp),
                )
            }
        }
    }
}

@Composable
private fun FilterToggleRow(
    title: String,
    body: String,
    checked: Boolean,
    enabled: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(if (enabled) colors.field else colors.field.copy(alpha = 0.55f))
            .clickable(enabled = enabled) { onCheckedChange(!checked) }
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                color = if (enabled) colors.ink else colors.faint,
            )
            Text(
                text = body,
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
        }
        Spacer(modifier = Modifier.width(10.dp))
        Switch(
            checked = checked,
            onCheckedChange = null,
            enabled = enabled,
            colors = SwitchDefaults.colors(
                checkedThumbColor = colors.onAccent,
                checkedTrackColor = colors.accent,
                uncheckedThumbColor = colors.faint,
                uncheckedTrackColor = colors.sheet,
                uncheckedBorderColor = colors.hairline,
            ),
        )
    }
}

@Composable
fun ForecastProjectRow(project: dev.flowlist.android.data.ProjectDto, onOpen: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 3.dp)
            .clip(FlowSmallCardShape)
            .background(colors.card)
            .clickable(onClick = onOpen)
            .padding(start = 8.dp, end = 12.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(13.dp))
                .background(colors.accent.copy(alpha = 0.12f)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = projectIcon(project.icon),
                contentDescription = null,
                tint = colors.accent,
                modifier = Modifier.size(19.dp),
            )
        }
        Spacer(modifier = Modifier.width(12.dp))
        Text(
            text = project.name,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
            color = colors.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Spacer(modifier = Modifier.width(8.dp))
        Text(
            text = project.status.replace('_', ' ').replaceFirstChar { it.uppercase() },
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
        )
    }
}

@Composable
fun CalendarEventRow(event: PhoneEvent) {
    val colors = flow
    val dot = event.color?.let { Color(it) } ?: colors.accent
    val sub = listOfNotNull(
        event.location?.takeIf { it.isNotBlank() },
        event.calendar.takeIf { it.isNotBlank() },
    ).joinToString(" · ")
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 3.dp)
            .clip(FlowSmallCardShape)
            .background(colors.card)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(8.dp)
                .clip(CircleShape)
                .background(dot),
        )
        Spacer(modifier = Modifier.width(10.dp))
        Text(
            text = event.timeLabel(),
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
            maxLines = 1,
            modifier = Modifier.width(84.dp),
        )
        Spacer(modifier = Modifier.width(6.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = event.title,
                style = MaterialTheme.typography.bodyMedium,
                color = colors.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (sub.isNotEmpty()) {
                Text(
                    text = sub,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun CalendarNavButton(
    icon: ImageVector,
    description: String,
    onClick: () -> Unit,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        modifier = Modifier.size(34.dp),
        shape = CircleShape,
        color = colors.field,
        contentColor = colors.ink,
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(
                imageVector = icon,
                contentDescription = description,
                tint = colors.ink,
                modifier = Modifier.size(19.dp),
            )
        }
    }
}

@Composable
private fun ForecastCalendar(
    expanded: Boolean,
    today: LocalDate,
    selected: LocalDate,
    month: YearMonth,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onToday: () -> Unit,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onSelect: (LocalDate) -> Unit,
    onWeekChange: (LocalDate) -> Unit,
    onExpandedChange: (Boolean) -> Unit,
) {
    val colors = flow
    val density = LocalDensity.current
    val monthFormatter = remember { DateTimeFormatter.ofPattern("MMMM yyyy", Locale.getDefault()) }
    var dragTotal by remember { mutableFloatStateOf(0f) }
    var dragTriggered by remember { mutableStateOf(false) }
    val threshold = with(density) { 34.dp.toPx() }
    val progress by animateFloatAsState(
        targetValue = if (expanded) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.9f, stiffness = 360f),
        label = "calendar-expansion",
    )
    val weeks = weeksInMonth(month, weekStartsMonday)
    val stripHeight = with(density) { 57.dp.toPx() }
    val monthHeight = with(density) { (28.dp + 50.dp * weeks).toPx() }
    val contentHeight = stripHeight + (monthHeight - stripHeight) * progress
    val stripAlpha = (1f - progress * 1.6f).coerceIn(0f, 1f)
    val fullAlpha = ((progress - 0.15f) / 0.85f).coerceIn(0f, 1f)

    fun dragStarted() {
        dragTotal = 0f
        dragTriggered = false
    }

    fun dragBy(amount: Float) {
        dragTotal += amount
        if (!dragTriggered && abs(dragTotal) > threshold) {
            dragTriggered = true
            onExpandedChange(dragTotal > 0f)
        }
    }

    fun dragEnded() {
        dragTotal = 0f
        dragTriggered = false
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 8.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp)
                .height(36.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CalendarNavButton(
                icon = Icons.Rounded.ChevronLeft,
                description = if (expanded) "Previous month" else "Previous week",
                onClick = onPrevious,
            )
            Text(
                text = month.format(monthFormatter),
                style = MaterialTheme.typography.titleLarge,
                color = colors.ink,
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 4.dp),
            )
            CalendarNavButton(
                icon = Icons.Rounded.ChevronRight,
                description = if (expanded) "Next month" else "Next week",
                onClick = onNext,
            )
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(with(density) { contentHeight.toDp() })
                .clipToBounds(),
        ) {
            if (progress > 0.005f) {
                Column(modifier = Modifier.alpha(fullAlpha)) {
                    Spacer(modifier = Modifier.height(4.dp))
                    WeekdayHeader(weekStartsMonday)
                    Spacer(modifier = Modifier.height(2.dp))
                    MonthGrid(
                        month = month,
                        weekStartsMonday = weekStartsMonday,
                        selected = selected,
                        counts = counts,
                        onSelect = onSelect,
                    )
                }
            }
            if (progress < 0.995f) {
                Column(modifier = Modifier.alpha(stripAlpha)) {
                    Spacer(modifier = Modifier.height(1.dp))
                    VerticalDragSurface(
                        modifier = Modifier.height(56.dp),
                        onDragStart = ::dragStarted,
                        onDrag = ::dragBy,
                        onDragEnd = ::dragEnded,
                    ) {
                        WeekStrip(
                            today = today,
                            selected = selected,
                            weekStartsMonday = weekStartsMonday,
                            counts = counts,
                            onSelect = onSelect,
                            onWeekChange = onWeekChange,
                        )
                    }
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(44.dp)
                .padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (selected != today) {
                    Text(
                        text = "Today",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = colors.accent,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable(onClick = onToday)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                    )
                }
            }
            Box(
                modifier = Modifier.width(56.dp),
                contentAlignment = Alignment.Center,
            ) {
                VerticalDragSurface(
                    modifier = Modifier.height(44.dp),
                    onDragStart = ::dragStarted,
                    onDrag = ::dragBy,
                    onDragEnd = ::dragEnded,
                ) {
                    Box(
                        modifier = Modifier.fillMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .width(40.dp)
                                .height(5.dp)
                                .clip(CircleShape)
                                .background(colors.faint.copy(alpha = 0.35f)),
                        )
                    }
                }
            }
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                Text(
                    text = if (expanded) "Show week" else "Show month",
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = colors.ink,
                    maxLines = 1,
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable { onExpandedChange(!expanded) }
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                )
            }
        }
    }
}


@Composable
private fun VerticalDragSurface(
    onDragStart: () -> Unit,
    onDrag: (Float) -> Unit,
    onDragEnd: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val dragStart = rememberUpdatedState(onDragStart)
    val drag = rememberUpdatedState(onDrag)
    val dragEnd = rememberUpdatedState(onDragEnd)
    val state = rememberDraggableState { delta ->
        drag.value(delta)
    }
    Box(
        modifier = modifier
            .fillMaxWidth()
            .draggable(
                state = state,
                orientation = Orientation.Vertical,
                onDragStarted = { dragStart.value() },
                onDragStopped = { dragEnd.value() },
            ),
    ) {
        content()
    }
}


private fun weeksInMonth(month: YearMonth, weekStartsMonday: Boolean): Int {
    val startIndex = if (weekStartsMonday) 1 else 7
    val firstOffset = (month.atDay(1).dayOfWeek.value - startIndex + 7) % 7
    return (firstOffset + month.lengthOfMonth() + 6) / 7
}

@Composable
private fun WeekStrip(
    today: LocalDate,
    selected: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onSelect: (LocalDate) -> Unit,
    onWeekChange: (LocalDate) -> Unit,
) {
    val origin = startOfWeek(today, weekStartsMonday)
        .minusWeeks(STRIP_CENTER_PAGE.toLong())
    val pagerState = rememberPagerState(
        initialPage = weekPage(selected, origin, weekStartsMonday),
        pageCount = { STRIP_PAGE_COUNT },
    )
    LaunchedEffect(pagerState.settledPage) {
        val start = origin.plusWeeks(pagerState.settledPage.toLong())
        if (selected < start || selected > start.plusDays(6)) {
            val offset =
                ((selected.dayOfWeek.value - start.dayOfWeek.value + 7) % 7).toLong()
            onWeekChange(start.plusDays(offset))
        }
    }
    LaunchedEffect(selected) {
        val page = weekPage(selected, origin, weekStartsMonday)
        if (page != pagerState.currentPage) {
            pagerState.animateScrollToPage(page)
        }
    }
    HorizontalPager(
        state = pagerState,
        modifier = Modifier
            .fillMaxWidth()
            .height(56.dp),
        beyondViewportPageCount = 1,
    ) { page ->
        val start = origin.plusWeeks(page.toLong())
        Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 10.dp)) {
            repeat(7) { index ->
                val date = start.plusDays(index.toLong())
                WeekDayCell(
                    date = date,
                    selected = date == selected,
                    today = date == today,
                    count = counts[date] ?: 0,
                    onClick = { onSelect(date) },
                )
            }
        }
    }
}

@Composable
private fun RowScope.WeekDayCell(
    date: LocalDate,
    selected: Boolean,
    today: Boolean,
    count: Int,
    onClick: () -> Unit,
) {
    val colors = flow
    val drag = LocalTaskDrag.current
    val dayTarget = drag?.target?.kind == TaskDropKind.Day &&
        drag.target?.id == date.toString()
    val labelFormatter = remember { DateTimeFormatter.ofPattern("EEEEE", Locale.getDefault()) }
    Column(
        modifier = Modifier
            .weight(1f)
            .height(56.dp)
            .padding(horizontal = 2.dp)
            .clip(RoundedCornerShape(15.dp))
            .background(
                when {
                    dayTarget -> colors.accent.copy(alpha = 0.24f)
                    selected -> colors.accent
                    else -> Color.Transparent
                },
            )
            .onGloballyPositioned {
                drag?.bounds["day:$date"] = it.boundsInWindow()
            }
            .clickable(onClick = onClick)
            .padding(vertical = 5.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = date.format(labelFormatter)
                .uppercase(Locale.getDefault()),
            style = MaterialTheme.typography.labelSmall,
            color = if (selected) colors.onAccent.copy(alpha = 0.82f) else colors.faint,
        )
        Spacer(modifier = Modifier.height(2.dp))
        Text(
            text = "${date.dayOfMonth}",
            style = MaterialTheme.typography.titleSmall,
            fontWeight = if (selected || today) FontWeight.Bold else FontWeight.Medium,
            color = when {
                selected -> colors.onAccent
                today -> colors.accent
                else -> colors.ink
            },
        )
        Spacer(modifier = Modifier.height(3.dp))
        Box(
            modifier = Modifier
                .size(5.dp)
                .clip(CircleShape)
                .background(
                    when {
                        selected || count <= 0 -> Color.Transparent
                        today -> colors.accent
                        else -> colors.accent.copy(alpha = 0.55f)
                    },
                ),
        )
    }
}

private const val STRIP_PAGE_COUNT = 5_000
private const val STRIP_CENTER_PAGE = 2_500

private fun startOfWeek(date: LocalDate, weekStartsMonday: Boolean): LocalDate {
    val first = if (weekStartsMonday) DayOfWeek.MONDAY else DayOfWeek.SUNDAY
    return date.minusDays(((date.dayOfWeek.value - first.value + 7) % 7).toLong())
}

private fun weekPage(
    date: LocalDate,
    base: LocalDate,
    weekStartsMonday: Boolean,
): Int {
    val target = startOfWeek(date, weekStartsMonday)
    val weeks = (target.toEpochDay() - base.toEpochDay()) / 7
    return weeks.coerceIn(0, (STRIP_PAGE_COUNT - 1).toLong()).toInt()
}

@Composable
private fun SegmentPill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) colors.accent else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 7.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.W600,
            color = if (selected) colors.onAccent else colors.faint,
        )
    }
}

@Composable
private fun FilterPill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) colors.accent else colors.card)
            .border(
                1.dp,
                if (selected) Color.Transparent else colors.hairline.copy(alpha = 0.85f),
                CircleShape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.W600,
            color = if (selected) colors.onAccent else colors.ink,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun WeekdayHeader(weekStartsMonday: Boolean) {
    val colors = flow
    val days = if (weekStartsMonday) {
        listOf("M", "T", "W", "T", "F", "S", "S")
    } else {
        listOf("S", "M", "T", "W", "T", "F", "S")
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(22.dp)
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        days.forEach { day ->
            Text(
                text = day,
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                textAlign = TextAlign.Center,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun MonthGrid(
    month: YearMonth,
    weekStartsMonday: Boolean,
    selected: LocalDate,
    counts: Map<LocalDate, Int>,
    onSelect: (LocalDate) -> Unit,
) {
    val colors = flow
    val drag = LocalTaskDrag.current
    val today = LocalDate.now()
    val startIndex = if (weekStartsMonday) 1 else 7
    val firstOffset = (month.atDay(1).dayOfWeek.value - startIndex + 7) % 7
    val total = firstOffset + month.lengthOfMonth()
    val weeks = (total + 6) / 7

    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 10.dp)) {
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
                        val dayTarget = drag?.target?.kind == TaskDropKind.Day &&
                            drag.target?.id == date.toString()
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(50.dp)
                                .padding(2.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(
                                    when {
                                        dayTarget -> colors.accent.copy(alpha = 0.24f)
                                        isSelected -> colors.accent
                                        else -> Color.Transparent
                                    },
                                )
                                .onGloballyPositioned {
                                    drag?.bounds["day:$date"] = it.boundsInWindow()
                                }
                                .clickable { onSelect(date) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(
                                    text = "$day",
                                    style = MaterialTheme.typography.bodyMedium.copy(
                                        fontWeight = if (isToday || isSelected) FontWeight.Bold else FontWeight.Medium,
                                    ),
                                    color = when {
                                        isSelected -> colors.onAccent
                                        isToday -> colors.accent
                                        else -> colors.ink
                                    },
                                )
                                Spacer(modifier = Modifier.height(2.dp))
                                Box(
                                    modifier = Modifier
                                        .size(4.dp)
                                        .clip(CircleShape)
                                        .background(
                                            when {
                                                isSelected || count <= 0 -> Color.Transparent
                                                isToday -> colors.accent
                                                else -> colors.accent.copy(alpha = 0.55f)
                                            },
                                        ),
                                )
                            }
                        }
                    } else {
                        Spacer(modifier = Modifier.weight(1f).height(50.dp).padding(2.dp))
                    }
                }
            }
        }
    }
}
