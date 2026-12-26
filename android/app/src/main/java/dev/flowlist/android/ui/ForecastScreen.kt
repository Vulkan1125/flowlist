package dev.flowlist.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import dev.flowlist.android.data.PhoneCalendarStore
import dev.flowlist.android.data.PhoneEvent
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.Snapshot
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.forecastProjectDays
import dev.flowlist.android.data.forecastTaskDays
import dev.flowlist.android.data.forecastUndated
import dev.flowlist.android.data.taskViews
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale
import dev.flowlist.android.data.rootOrOrphans

@Composable
fun ForecastScreen(
    view: String,
    sort: String,
    priority: String = "all",
    availableOnly: Boolean = false,
    dueOnly: Boolean = false,
    planned: Boolean = true,
    latestStart: Boolean = false,
    onViewChange: (String) -> Unit,
    snapshot: Snapshot?,
    weekStartsMonday: Boolean,
    swipeActions: Boolean,
    children: Map<String, List<TaskView>>,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onProject: (ProjectDto) -> Unit,
    calendarEvents: Boolean = false,
    calendarHidden: Set<String> = emptySet(),
    agendaPinned: Boolean = false,
    onAgendaPinnedChange: (Boolean) -> Unit = {},
) {
    val colors = flow
    val weekMode = view != "agenda"
    val today = LocalDate.now()
    var selectedKey by rememberSaveable { mutableStateOf(today.toString()) }
    val agendaListState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    var agendaCalendarExpanded by rememberSaveable { mutableStateOf(true) }
    val agendaCalendarPinned = agendaPinned
    var agendaJumping by remember { mutableStateOf(false) }
    val agendaScrollAccum = remember { mutableFloatStateOf(0f) }
    val agendaScrollConnection = remember(agendaCalendarPinned) {
        object : NestedScrollConnection {
            override fun onPostScroll(
                consumed: Offset,
                available: Offset,
                source: NestedScrollSource,
            ): Offset {
                if (source != NestedScrollSource.UserInput || agendaJumping) return Offset.Zero
                val dy = consumed.y
                if (dy < -0.5f) {
                    if (agendaScrollAccum.floatValue > 0f) agendaScrollAccum.floatValue = 0f
                    if (agendaCalendarExpanded && !agendaCalendarPinned) {
                        agendaScrollAccum.floatValue =
                            (agendaScrollAccum.floatValue + dy).coerceAtLeast(-140f)
                        if (agendaScrollAccum.floatValue < -44f) {
                            agendaCalendarExpanded = false
                            agendaScrollAccum.floatValue = 0f
                        }
                    }
                } else if (dy > 0.5f) {
                    if (agendaScrollAccum.floatValue < 0f) agendaScrollAccum.floatValue = 0f
                }
                return Offset.Zero
            }
        }
    }
    val selected = LocalDate.parse(selectedKey)
    val month = YearMonth.from(selected)
    val dayFormatter = remember { DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()) }
    val context = LocalContext.current
    var calendarRefresh by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { calendarRefresh += 1 }

    val visibleIds = remember(snapshot, priority, availableOnly) {
        val db = snapshot?.db ?: return@remember emptySet<String>()
        filterViewTasks(db, db.taskViews(), priority, availableOnly).map { it.id }.toSet()
    }
    val taskDaysAll = remember(snapshot, dueOnly, planned, latestStart) {
        snapshot?.db?.forecastTaskDays(dueOnly, planned, latestStart).orEmpty()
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
    val gridStart = remember(month, weekStartsMonday) {
        val first = month.atDay(1)
        val firstWeekday = if (weekStartsMonday) DayOfWeek.MONDAY else DayOfWeek.SUNDAY
        val offset = (first.dayOfWeek.value - firstWeekday.value + 7) % 7
        first.minusDays(offset.toLong())
    }
    val gridEnd = remember(gridStart) { gridStart.plusDays(41) }
    val weekStart = remember(selected, weekStartsMonday) { startOfWeek(selected, weekStartsMonday) }
    val weekEnd = remember(weekStart) { weekStart.plusDays(6) }
    val eventsFrom = if (weekMode) weekStart.minusDays(7) else gridStart
    val eventsTo = if (weekMode) weekEnd.plusDays(7) else maxOf(gridEnd, agendaHorizon)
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
        sortTasks(taskDays[selected].orEmpty().rootOrOrphans(), sort)
    }
    val dayProjects = projectDays[selected].orEmpty()
    val dayEvents = eventDays[selected].orEmpty()
    val agendaDates = remember(taskDays, projectDays, eventDays, agendaHorizon) {
        (taskDays.keys + projectDays.keys + eventDays.keys)
            .filter { !it.isAfter(agendaHorizon) }
            .distinct()
            .sorted()
    }

    fun shiftMonth(step: Long) {
        val next = YearMonth.from(selected).plusMonths(step)
        selectedKey = if (YearMonth.from(today) == next) today.toString() else next.atDay(1).toString()
    }

    LaunchedEffect(weekMode) {
        if (!weekMode) {
            agendaCalendarExpanded = true
            agendaScrollAccum.floatValue = 0f
        }
    }

    LaunchedEffect(weekMode, agendaCalendarExpanded) {
        if (!weekMode && !agendaCalendarExpanded) {
            snapshotFlow {
                agendaListState.firstVisibleItemIndex == 0 &&
                    agendaListState.firstVisibleItemScrollOffset == 0
            }
                .distinctUntilChanged()
                .first { it }
            agendaCalendarExpanded = true
            agendaScrollAccum.floatValue = 0f
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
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
                    SegmentPill("Week", weekMode) { onViewChange("week") }
                    SegmentPill("Agenda", !weekMode) { onViewChange("agenda") }
                }
            }
        }

        if (!weekMode) {
            Column(modifier = Modifier.weight(1f)) {
                Spacer(modifier = Modifier.height(8.dp))
                AgendaCalendarHeader(
                    expanded = agendaCalendarExpanded,
                    pinned = agendaCalendarPinned,
                    month = month,
                    selected = selected,
                    today = today,
                    weekStartsMonday = weekStartsMonday,
                    counts = counts,
                    onMonthChange = { next ->
                        selectedKey = if (YearMonth.from(today) == next) {
                            today.toString()
                        } else {
                            next.atDay(1).toString()
                        }
                    },
                    onSelect = { date ->
                        if (date in agendaDates) {
                            selectedKey = date.toString()
                            val targetIndex = 1 + agendaDates.indexOf(date)
                            scope.launch {
                                agendaJumping = true
                                try {
                                    agendaListState.animateScrollToItem(targetIndex)
                                } finally {
                                    agendaJumping = false
                                }
                            }
                        }
                    },
                    onExpand = {
                        agendaCalendarExpanded = true
                        agendaScrollAccum.floatValue = 0f
                    },
                    onTogglePin = { onAgendaPinnedChange(!agendaCalendarPinned) },
                )
                LazyColumn(
                    state = agendaListState,
                    modifier = Modifier
                        .weight(1f)
                        .nestedScroll(agendaScrollConnection),
                    contentPadding = PaddingValues(bottom = 100.dp),
                ) {
                    if (agendaDates.isEmpty() && tagged.isEmpty() && flagged.isEmpty()) {
                        item(key = "agenda-empty") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = 42.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                EmptyState(
                                    title = "An open fortnight",
                                    body = "Give a task or project a date and it appears here.",
                                    framed = false,
                                    doodle = { ForecastIllustration() },
                                )
                            }
                        }
                    } else {
                        item(key = "agenda-label") {
                            Text(
                                text = "AGENDA",
                                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 1.sp),
                                fontWeight = FontWeight.Bold,
                                color = colors.faint,
                                modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 2.dp),
                            )
                        }
                    }
                    items(agendaDates, key = { "agenda-day-$it" }) { date ->
                        AgendaDayGroup(
                            date = date,
                            today = today,
                            tasks = taskDays[date].orEmpty(),
                            projects = projectDays[date].orEmpty(),
                            events = eventDays[date].orEmpty(),
                            children = children,
                            pending = pending,
                            swipeActions = swipeActions,
                            sort = sort,
                            onToggle = onToggle,
                            onClick = onClick,
                            onTrash = onTrash,
                            onProject = onProject,
                        )
                    }
                    if (tagged.isNotEmpty()) {
                        item(key = "agenda-tagged-header") { SectionLabel("Tagged") }
                        items(tagged, key = { "agenda-tagged-${it.id}" }) { task ->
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
                    if (flagged.isNotEmpty()) {
                        item(key = "agenda-flagged-header") { SectionLabel("Flagged") }
                        items(flagged, key = { "agenda-flagged-${it.id}" }) { task ->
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
            return@Column
        }

        LazyColumn(
            modifier = Modifier.weight(1f),
            contentPadding = PaddingValues(top = 8.dp, bottom = 120.dp),
        ) {
            item(key = "week-card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                ) {
                    WeekHeader(
                        weekStart = weekStart,
                        selected = selected,
                        today = today,
                        onToday = { selectedKey = today.toString() },
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    WeekStrip(
                        selected = selected,
                        today = today,
                        weekStartsMonday = weekStartsMonday,
                        counts = counts,
                        onSelect = { selectedKey = it.toString() },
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
}

@Composable
private fun AgendaDayGroup(
    date: LocalDate,
    today: LocalDate,
    tasks: List<TaskView>,
    projects: List<ProjectDto>,
    events: List<PhoneEvent>,
    children: Map<String, List<TaskView>>,
    pending: Set<String>,
    swipeActions: Boolean,
    sort: String,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onProject: (ProjectDto) -> Unit,
) {
    val colors = flow
    val isToday = date == today
    val active = isToday
    val weekday = date.dayOfWeek
        .getDisplayName(TextStyle.SHORT, Locale.getDefault())
        .uppercase(Locale.getDefault())
    val fullDate = remember(date) {
        date.format(DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()))
    }
    val eyebrow = when {
        date == today -> "Today"
        date == today.plusDays(1) -> "Tomorrow"
        date.isBefore(today) -> "Overdue"
        !date.isAfter(today.plusDays(7)) -> "Next week"
        else -> "Upcoming"
    }
    val sortedTasks = remember(tasks, sort) { sortTasks(tasks, sort) }
    val showGroupLabels = listOf(
        events.isNotEmpty(),
        projects.isNotEmpty(),
        sortedTasks.isNotEmpty(),
    ).count { it } > 1

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .padding(horizontal = 16.dp)
            .padding(top = 10.dp),
    ) {
        Column(
            modifier = Modifier
                .width(44.dp)
                .fillMaxHeight(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier
                    .size(width = 44.dp, height = 48.dp)
                    .clip(RoundedCornerShape(15.dp))
                    .background(if (active) colors.accent.copy(alpha = 0.13f) else colors.field),
                contentAlignment = Alignment.Center,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = "${date.dayOfMonth}",
                        style = MaterialTheme.typography.titleMedium.copy(
                            fontWeight = FontWeight.Bold,
                            lineHeight = 20.sp,
                        ),
                        color = if (active) colors.accent else colors.ink,
                    )
                    Text(
                        text = weekday,
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontSize = 8.5.sp,
                            lineHeight = 11.sp,
                            letterSpacing = 0.5.sp,
                            fontWeight = FontWeight.Bold,
                        ),
                        color = if (active) colors.accent else colors.faint,
                    )
                }
            }
            Spacer(modifier = Modifier.height(4.dp))
            Box(
                modifier = Modifier
                    .width(1.5.dp)
                    .weight(1f)
                    .background(colors.faint.copy(alpha = 0.38f)),
            )
        }
        Spacer(modifier = Modifier.width(10.dp))
        Column(
            modifier = Modifier
                .weight(1f)
                .padding(bottom = 2.dp),
        ) {
            Text(
                text = eyebrow,
                style = MaterialTheme.typography.labelSmall.copy(
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                ),
                color = if (active) colors.accent else colors.faint,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = fullDate,
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = colors.ink,
            )
            Spacer(modifier = Modifier.height(7.dp))
            if (events.isNotEmpty()) {
                if (showGroupLabels) {
                    Text(
                        text = "Calendar",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                        modifier = Modifier.padding(bottom = 2.dp),
                    )
                }
                events.forEach { event ->
                    CalendarEventRow(event, horizontalPadding = 0.dp)
                }
            }
            if (projects.isNotEmpty()) {
                if (showGroupLabels) {
                    Text(
                        text = "Projects",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                        modifier = Modifier.padding(top = 2.dp, bottom = 2.dp),
                    )
                }
                projects.forEach { project ->
                    ForecastProjectRow(
                        project = project,
                        onOpen = { onProject(project) },
                        horizontalPadding = 0.dp,
                    )
                }
            }
            sortedTasks.forEach { task ->
                TaskTreeItem(
                    task = task,
                    children = children,
                    pending = task.id in pending,
                    swipeActions = swipeActions,
                    depth = 0,
                    onToggle = onToggle,
                    onTrash = onTrash,
                    onClick = onClick,
                    horizontalPadding = 0.dp,
                )
            }
        }
    }
}

@Composable
fun ForecastProjectRow(
    project: ProjectDto,
    onOpen: () -> Unit,
    horizontalPadding: Dp = 16.dp,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = horizontalPadding, vertical = 3.dp)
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
fun CalendarEventRow(event: PhoneEvent, horizontalPadding: Dp = 16.dp) {
    val colors = flow
    val dot = event.color?.let { Color(it) } ?: colors.accent
    val sub = listOfNotNull(
        event.location?.takeIf { it.isNotBlank() },
        event.calendar.takeIf { it.isNotBlank() },
    ).joinToString(" · ")
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = horizontalPadding, vertical = 3.dp)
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
private fun WeekHeader(
    weekStart: LocalDate,
    selected: LocalDate,
    today: LocalDate,
    onToday: () -> Unit,
) {
    val colors = flow
    val label = remember(weekStart) { weekRangeLabel(weekStart) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(40.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
            color = colors.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (selected != today) {
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(colors.accent.copy(alpha = 0.13f))
                    .clickable(onClick = onToday)
                    .padding(horizontal = 11.dp, vertical = 6.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "Today",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = colors.accent,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun WeekStrip(
    selected: LocalDate,
    today: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onSelect: (LocalDate) -> Unit,
) {
    val weekdayFormatter = remember { DateTimeFormatter.ofPattern("EEEEE", Locale.getDefault()) }
    val base = remember(today, weekStartsMonday) {
        startOfWeek(today, weekStartsMonday).minusWeeks(WEEK_CENTER_PAGE.toLong())
    }
    val pagerState = rememberPagerState(
        initialPage = weekPage(selected, base, weekStartsMonday),
        pageCount = { WEEK_PAGE_COUNT },
    )
    LaunchedEffect(pagerState.settledPage) {
        val start = base.plusWeeks(pagerState.settledPage.toLong())
        if (selected < start || selected > start.plusDays(6)) {
            val offset = ((selected.dayOfWeek.value - start.dayOfWeek.value + 7) % 7).toLong()
            onSelect(start.plusDays(offset))
        }
    }
    LaunchedEffect(selected) {
        val page = weekPage(selected, base, weekStartsMonday)
        if (page != pagerState.currentPage) {
            pagerState.animateScrollToPage(page)
        }
    }
    HorizontalPager(
        state = pagerState,
        modifier = Modifier
            .fillMaxWidth()
            .height(76.dp)
            .semantics {
                customActions = listOf(
                    CustomAccessibilityAction("Previous week") {
                        onSelect(selected.minusWeeks(1))
                        true
                    },
                    CustomAccessibilityAction("Next week") {
                        onSelect(selected.plusWeeks(1))
                        true
                    },
                )
            },
        beyondViewportPageCount = 1,
    ) { page ->
        val start = base.plusWeeks(page.toLong())
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(76.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            repeat(7) { index ->
                val date = start.plusDays(index.toLong())
                WeekDayCard(
                    date = date,
                    selected = date == selected,
                    today = date == today,
                    count = counts[date] ?: 0,
                    weekday = date.format(weekdayFormatter).uppercase(Locale.getDefault()),
                    onClick = { onSelect(date) },
                )
            }
        }
    }
}

@Composable
private fun RowScope.WeekDayCard(
    date: LocalDate,
    selected: Boolean,
    today: Boolean,
    count: Int,
    weekday: String,
    onClick: () -> Unit,
) {
    val colors = flow
    val shape = RoundedCornerShape(18.dp)
    Column(
        modifier = Modifier
            .weight(1f)
            .height(76.dp)
            .clip(shape)
            .background(if (selected) colors.accent else colors.card)
            .border(
                width = 1.dp,
                color = when {
                    selected -> Color.Transparent
                    today -> colors.accent.copy(alpha = 0.55f)
                    else -> colors.hairline.copy(alpha = 0.75f)
                },
                shape = shape,
            )
            .clickable(onClick = onClick)
            .padding(vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = weekday,
            style = MaterialTheme.typography.labelSmall.copy(
                fontSize = 10.sp,
                lineHeight = 12.sp,
            ),
            color = if (selected) colors.onAccent.copy(alpha = 0.82f) else colors.faint,
        )
        Spacer(modifier = Modifier.height(1.dp))
        Text(
            text = "${date.dayOfMonth}",
            style = MaterialTheme.typography.titleMedium.copy(
                fontWeight = if (selected || today) FontWeight.Bold else FontWeight.Medium,
                lineHeight = 20.sp,
            ),
            color = when {
                selected -> colors.onAccent
                today -> colors.accent
                else -> colors.ink
            },
        )
        Spacer(modifier = Modifier.height(2.dp))
        Box(
            modifier = Modifier.height(16.dp),
            contentAlignment = Alignment.Center,
        ) {
            when {
                today -> Text(
                    text = "Today",
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontSize = 9.sp,
                        lineHeight = 11.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                    color = if (selected) colors.onAccent else colors.accent,
                    maxLines = 1,
                )
                count > 0 -> Box(
                    modifier = Modifier
                        .size(5.dp)
                        .clip(CircleShape)
                        .background(
                            if (selected) {
                                colors.onAccent.copy(alpha = 0.8f)
                            } else {
                                colors.accent.copy(alpha = 0.55f)
                            },
                        ),
                )
            }
        }
    }
}

private const val WEEK_PAGE_COUNT = 5_000
private const val WEEK_CENTER_PAGE = 2_500

private fun weekPage(date: LocalDate, base: LocalDate, weekStartsMonday: Boolean): Int {
    val weeks = (startOfWeek(date, weekStartsMonday).toEpochDay() - base.toEpochDay()) / 7
    return weeks.coerceIn(0, (WEEK_PAGE_COUNT - 1).toLong()).toInt()
}

private fun startOfWeek(date: LocalDate, weekStartsMonday: Boolean): LocalDate {
    val first = if (weekStartsMonday) DayOfWeek.MONDAY else DayOfWeek.SUNDAY
    return date.minusDays(((date.dayOfWeek.value - first.value + 7) % 7).toLong())
}

private fun weekRangeLabel(weekStart: LocalDate): String {
    val end = weekStart.plusDays(6)
    val locale = Locale.getDefault()
    return if (YearMonth.from(weekStart) == YearMonth.from(end)) {
        weekStart.format(DateTimeFormatter.ofPattern("d", locale)) + "–" +
            end.format(DateTimeFormatter.ofPattern("d MMMM", locale))
    } else {
        val fmt = DateTimeFormatter.ofPattern("d MMM", locale)
        weekStart.format(fmt) + " – " + end.format(fmt)
    }
}

@Composable
private fun CalendarPinButton(
    pinned: Boolean,
    onToggle: () -> Unit,
) {
    val colors = flow
    Box(
        modifier = Modifier
            .size(26.dp)
            .clip(CircleShape)
            .background(if (pinned) colors.accent.copy(alpha = 0.14f) else colors.card)
            .border(
                1.dp,
                if (pinned) colors.accent.copy(alpha = 0.5f) else colors.hairline.copy(alpha = 0.8f),
                CircleShape,
            )
            .clickable(onClick = onToggle),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Rounded.PushPin,
            contentDescription = if (pinned) "Unpin calendar" else "Pin calendar",
            tint = if (pinned) colors.accent else colors.faint,
            modifier = Modifier.size(14.dp),
        )
    }
}

@Composable
private fun WeekdayLabels(
    weekStartsMonday: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val days = if (weekStartsMonday) {
        listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
    } else {
        listOf("Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat")
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(24.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        days.forEach { day ->
            Text(
                text = day,
                style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                color = colors.faint,
                textAlign = TextAlign.Center,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun AgendaCalendarHeader(
    expanded: Boolean,
    pinned: Boolean,
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onMonthChange: (YearMonth) -> Unit,
    onSelect: (LocalDate) -> Unit,
    onExpand: () -> Unit,
    onTogglePin: () -> Unit,
) {
    val density = LocalDensity.current
    var fullHeight by remember { mutableStateOf(236.dp) }
    var barHeight by remember { mutableStateOf(42.dp) }
    val height by animateDpAsState(
        targetValue = if (expanded) fullHeight else barHeight,
        animationSpec = tween(durationMillis = 280, easing = FastOutSlowInEasing),
        label = "agenda-calendar-height",
    )
    val progress = if (fullHeight > barHeight) {
        ((height - barHeight) / (fullHeight - barHeight)).coerceIn(0f, 1f)
    } else {
        1f
    }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(height)
            .clipToBounds(),
    ) {
        if (progress > 0.01f) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .wrapContentHeight(unbounded = true, align = Alignment.Top),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .onSizeChanged { measured ->
                            fullHeight = with(density) { measured.height.toDp() }
                        }
                        .graphicsLayer {
                            alpha = ((progress - 0.12f) / 0.88f).coerceIn(0f, 1f)
                            translationY = -(1f - progress) * 10.dp.toPx()
                        },
                ) {
                    CompactMonthCard(
                        month = month,
                        selected = selected,
                        today = today,
                        weekStartsMonday = weekStartsMonday,
                        counts = counts,
                        pinned = pinned,
                        onMonthChange = onMonthChange,
                        onSelect = onSelect,
                        onTogglePin = onTogglePin,
                    )
                }
            }
        }
        if (progress < 0.99f) {
            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .fillMaxWidth()
                    .wrapContentHeight(unbounded = true, align = Alignment.CenterVertically),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .onSizeChanged { measured ->
                            barHeight = with(density) { measured.height.toDp() }
                        }
                        .graphicsLayer {
                            alpha = ((0.88f - progress) / 0.88f).coerceIn(0f, 1f)
                            translationY = progress * 6.dp.toPx()
                        },
                ) {
                    CollapsedMonthBar(
                        month = month,
                        selected = selected,
                        today = today,
                        onExpand = onExpand,
                        enabled = !expanded,
                    )
                }
            }
        }
    }
}

@Composable
private fun CollapsedMonthBar(
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    onExpand: () -> Unit,
    enabled: Boolean = true,
) {
    val colors = flow
    val monthFormatter = remember { DateTimeFormatter.ofPattern("MMMM yyyy", Locale.getDefault()) }
    val selectedFormatter = remember { DateTimeFormatter.ofPattern("d MMM", Locale.getDefault()) }
    val subtitle = if (selected == today) "Today" else selected.format(selectedFormatter)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp)
            .clip(RoundedCornerShape(18.dp))
            .background(colors.card)
            .border(1.dp, colors.hairline.copy(alpha = 0.85f), RoundedCornerShape(18.dp))
            .then(if (enabled) Modifier.clickable(onClick = onExpand) else Modifier)
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = month.format(monthFormatter),
            style = MaterialTheme.typography.titleSmall.copy(
                fontSize = 14.5.sp,
                fontWeight = FontWeight.SemiBold,
            ),
            color = colors.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Spacer(modifier = Modifier.width(8.dp))
        Text(
            text = subtitle,
            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
            color = if (selected == today) colors.accent else colors.faint,
            maxLines = 1,
        )
        Spacer(modifier = Modifier.width(8.dp))
        Icon(
            imageVector = Icons.Rounded.ExpandMore,
            contentDescription = "Expand calendar",
            tint = colors.faint,
            modifier = Modifier.size(18.dp),
        )
    }
}

@Composable
private fun CompactMonthCard(
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    pinned: Boolean,
    onMonthChange: (YearMonth) -> Unit,
    onSelect: (LocalDate) -> Unit,
    onTogglePin: () -> Unit,
) {
    val colors = flow
    val formatter = remember { DateTimeFormatter.ofPattern("MMMM yyyy", Locale.getDefault()) }
    val baseMonth = remember { month.minusMonths(MONTH_CENTER_PAGE.toLong()) }
    val pagerState = rememberPagerState(
        initialPage = monthPage(month, baseMonth),
        pageCount = { MONTH_PAGE_COUNT },
    )
    val shownMonth = baseMonth.plusMonths(pagerState.currentPage.toLong())
    LaunchedEffect(pagerState.settledPage) {
        val settledMonth = baseMonth.plusMonths(pagerState.settledPage.toLong())
        if (settledMonth != month) onMonthChange(settledMonth)
    }
    LaunchedEffect(month) {
        val target = monthPage(month, baseMonth)
        if (target != pagerState.currentPage) {
            pagerState.animateScrollToPage(target)
        }
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(22.dp))
                .background(colors.card)
                .border(1.dp, colors.hairline.copy(alpha = 0.85f), RoundedCornerShape(22.dp))
                .padding(horizontal = 12.dp, vertical = 12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AnimatedContent(
                    targetState = shownMonth,
                    modifier = Modifier.weight(1f),
                    transitionSpec = {
                        val forward = targetState > initialState
                        val direction = if (forward) 1 else -1
                        (
                            slideInHorizontally(
                                animationSpec = tween(220, easing = FastOutSlowInEasing),
                            ) { width -> direction * (width / 3) } +
                                fadeIn(tween(160))
                            ) togetherWith (
                            slideOutHorizontally(
                                animationSpec = tween(220, easing = FastOutSlowInEasing),
                            ) { width -> -direction * (width / 3) } +
                                fadeOut(tween(160))
                            )
                    },
                    label = "agenda-month-title",
                ) { titleMonth ->
                    Text(
                        text = titleMonth.format(formatter),
                        style = MaterialTheme.typography.titleSmall.copy(
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                        ),
                        color = colors.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Spacer(modifier = Modifier.width(8.dp))
                CalendarPinButton(
                    pinned = pinned,
                    onToggle = onTogglePin,
                )
            }
            Spacer(modifier = Modifier.height(7.dp))
            WeekdayLabels(weekStartsMonday = weekStartsMonday)
            Spacer(modifier = Modifier.height(1.dp))
            HorizontalPager(
                state = pagerState,
                modifier = Modifier
                    .fillMaxWidth()
                    .semantics {
                        customActions = listOf(
                            CustomAccessibilityAction("Previous month") {
                                onMonthChange(shownMonth.minusMonths(1))
                                true
                            },
                            CustomAccessibilityAction("Next month") {
                                onMonthChange(shownMonth.plusMonths(1))
                                true
                            },
                        )
                    },
                beyondViewportPageCount = 1,
            ) { page ->
                val pageMonth = baseMonth.plusMonths(page.toLong())
                CompactMonthPage(
                    month = pageMonth,
                    selected = selected,
                    today = today,
                    weekStartsMonday = weekStartsMonday,
                    counts = counts,
                    onSelect = onSelect,
                )
            }
        }
    }
}

@Composable
private fun CompactMonthPage(
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onSelect: (LocalDate) -> Unit,
) {
    val colors = flow
    val startIndex = if (weekStartsMonday) 1 else 7
    val firstOffset = (month.atDay(1).dayOfWeek.value - startIndex + 7) % 7
    val gridStart = month.atDay(1).minusDays(firstOffset.toLong())
    Column(modifier = Modifier.fillMaxWidth()) {
        repeat(6) { week ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(30.dp),
            ) {
                repeat(7) { column ->
                    val date = gridStart.plusDays((week * 7 + column).toLong())
                    val inMonth = YearMonth.from(date) == month
                    val isToday = date == today
                    val isSelected = date == selected
                    val count = counts[date] ?: 0
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .alpha(if (inMonth) 1f else 0.45f)
                            .clickable { onSelect(date) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(width = 25.dp, height = 22.dp)
                                    .clip(RoundedCornerShape(9.dp))
                                    .background(
                                        if (isSelected) colors.accent.copy(alpha = 0.13f) else Color.Transparent,
                                    ),
                                contentAlignment = Alignment.Center,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(19.dp)
                                        .clip(CircleShape)
                                        .background(if (isToday) colors.accent else Color.Transparent),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = "${date.dayOfMonth}",
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontSize = 10.5.sp,
                                            lineHeight = 12.sp,
                                            fontWeight = if (isToday || isSelected) {
                                                FontWeight.Bold
                                            } else {
                                                FontWeight.Medium
                                            },
                                        ),
                                        color = when {
                                            isToday -> colors.onAccent
                                            isSelected -> colors.accent
                                            inMonth -> colors.ink
                                            else -> colors.faint
                                        },
                                    )
                                }
                            }
                            Spacer(modifier = Modifier.height(1.dp))
                            Box(
                                modifier = Modifier
                                    .size(3.5.dp)
                                    .clip(CircleShape)
                                    .background(
                                        when {
                                            count <= 0 -> Color.Transparent
                                            isSelected || isToday -> colors.accent
                                            else -> colors.accent.copy(alpha = 0.55f)
                                        },
                                    ),
                            )
                        }
                    }
                }
            }
        }
    }
}

private const val MONTH_PAGE_COUNT = 2_400
private const val MONTH_CENTER_PAGE = 1_200

private fun monthPage(month: YearMonth, base: YearMonth): Int {
    val months = (month.year * 12 + month.monthValue) -
        (base.year * 12 + base.monthValue)
    return months.coerceIn(0, MONTH_PAGE_COUNT - 1)
}
