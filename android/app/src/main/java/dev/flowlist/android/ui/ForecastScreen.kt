package dev.flowlist.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.FastOutSlowInEasing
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
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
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
import kotlinx.coroutines.withContext
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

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
) {
    val colors = flow
    val monthMode = view != "agenda"
    val today = LocalDate.now()
    var selectedKey by rememberSaveable { mutableStateOf(today.toString()) }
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
    val eventsFrom = gridStart
    val eventsTo = remember(monthMode, gridEnd, agendaHorizon) {
        if (monthMode) gridEnd else maxOf(gridEnd, agendaHorizon)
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
                    SegmentPill("Month", monthMode) { onViewChange("month") }
                    SegmentPill("Agenda", !monthMode) { onViewChange("agenda") }
                }
            }
        }

        if (!monthMode) {
            LazyColumn(
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(top = 8.dp, bottom = 100.dp),
            ) {
                item(key = "agenda-month") {
                    CompactMonthCard(
                        month = month,
                        selected = selected,
                        today = today,
                        weekStartsMonday = weekStartsMonday,
                        counts = counts,
                        onPrevious = { shiftMonth(-1) },
                        onNext = { shiftMonth(1) },
                        onSelect = { selectedKey = it.toString() },
                    )
                }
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
                            modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 18.dp, bottom = 2.dp),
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
            return@Column
        }

        LazyColumn(
            modifier = Modifier.weight(1f),
            contentPadding = PaddingValues(top = 8.dp, bottom = 120.dp),
        ) {
            item(key = "month-card") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                ) {
                    MonthHeader(
                        month = month,
                        selected = selected,
                        today = today,
                        onToday = { selectedKey = today.toString() },
                        onPrevious = { shiftMonth(-1) },
                        onNext = { shiftMonth(1) },
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    WeekdayLabels(
                        weekStartsMonday = weekStartsMonday,
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                    Spacer(modifier = Modifier.height(2.dp))
                    MonthGrid(
                        month = month,
                        weekStartsMonday = weekStartsMonday,
                        selected = selected,
                        counts = counts,
                        onPrevious = { shiftMonth(-1) },
                        onNext = { shiftMonth(1) },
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
                    .width(2.dp)
                    .weight(1f)
                    .background(colors.hairline.copy(alpha = 0.85f)),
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
private fun MonthHeader(
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    onToday: () -> Unit,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
) {
    val colors = flow
    val formatter = remember { DateTimeFormatter.ofPattern("MMMM yyyy", Locale.getDefault()) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(40.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = month.format(formatter),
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
            Spacer(modifier = Modifier.width(6.dp))
        }
        MonthNavButton(
            icon = Icons.Rounded.ChevronLeft,
            description = "Previous month",
            onClick = onPrevious,
            size = 28.dp,
        )
        Spacer(modifier = Modifier.width(4.dp))
        MonthNavButton(
            icon = Icons.Rounded.ChevronRight,
            description = "Next month",
            onClick = onNext,
            size = 28.dp,
        )
    }
}

@Composable
private fun MonthNavButton(
    icon: ImageVector,
    description: String,
    onClick: () -> Unit,
    size: Dp = 28.dp,
) {
    val colors = flow
    Box(
        modifier = Modifier
            .size(size)
            .clip(CircleShape)
            .background(colors.card)
            .border(1.dp, colors.hairline.copy(alpha = 0.8f), CircleShape)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = description,
            tint = colors.ink,
            modifier = Modifier.size(if (size < 28.dp) 14.dp else 16.dp),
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
private fun CompactMonthCard(
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onSelect: (LocalDate) -> Unit,
) {
    val colors = flow
    val formatter = remember { DateTimeFormatter.ofPattern("MMMM yyyy", Locale.getDefault()) }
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
                Text(
                    text = month.format(formatter),
                    style = MaterialTheme.typography.titleSmall.copy(
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = colors.ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                MonthNavButton(
                    icon = Icons.Rounded.ChevronLeft,
                    description = "Previous month",
                    onClick = onPrevious,
                    size = 26.dp,
                )
                Spacer(modifier = Modifier.width(4.dp))
                MonthNavButton(
                    icon = Icons.Rounded.ChevronRight,
                    description = "Next month",
                    onClick = onNext,
                    size = 26.dp,
                )
            }
            Spacer(modifier = Modifier.height(7.dp))
            WeekdayLabels(weekStartsMonday = weekStartsMonday)
            Spacer(modifier = Modifier.height(1.dp))
            CompactMonthGrid(
                month = month,
                selected = selected,
                today = today,
                weekStartsMonday = weekStartsMonday,
                counts = counts,
                onPrevious = onPrevious,
                onNext = onNext,
                onSelect = onSelect,
            )
        }
    }
}

@Composable
private fun CompactMonthGrid(
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    weekStartsMonday: Boolean,
    counts: Map<LocalDate, Int>,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onSelect: (LocalDate) -> Unit,
) {
    val colors = flow
    AnimatedContent(
        targetState = month,
        modifier = Modifier
            .fillMaxWidth()
            .semantics {
                customActions = listOf(
                    CustomAccessibilityAction("Previous month") {
                        onPrevious()
                        true
                    },
                    CustomAccessibilityAction("Next month") {
                        onNext()
                        true
                    },
                )
            },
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
        label = "compact-month-grid",
    ) { shownMonth ->
        val startIndex = if (weekStartsMonday) 1 else 7
        val firstOffset = (shownMonth.atDay(1).dayOfWeek.value - startIndex + 7) % 7
        val weeks = (firstOffset + shownMonth.lengthOfMonth() + 6) / 7
        val gridStart = shownMonth.atDay(1).minusDays(firstOffset.toLong())
        Column(modifier = Modifier.fillMaxWidth()) {
            repeat(weeks) { week ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(31.dp),
                ) {
                    repeat(7) { column ->
                        val date = gridStart.plusDays((week * 7 + column).toLong())
                        val inMonth = YearMonth.from(date) == shownMonth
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
}

@Composable
private fun MonthGrid(
    month: YearMonth,
    weekStartsMonday: Boolean,
    selected: LocalDate,
    counts: Map<LocalDate, Int>,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onSelect: (LocalDate) -> Unit,
) {
    val colors = flow
    val today = LocalDate.now()
    AnimatedContent(
        targetState = month,
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp)
            .semantics {
                customActions = listOf(
                    CustomAccessibilityAction("Previous month") {
                        onPrevious()
                        true
                    },
                    CustomAccessibilityAction("Next month") {
                        onNext()
                        true
                    },
                )
            },
        transitionSpec = {
            val forward = targetState > initialState
            val direction = if (forward) 1 else -1
            (
                slideInHorizontally(
                    animationSpec = tween(240, easing = FastOutSlowInEasing),
                ) { width -> direction * (width / 3) } +
                    fadeIn(tween(170))
                ) togetherWith (
                slideOutHorizontally(
                    animationSpec = tween(240, easing = FastOutSlowInEasing),
                ) { width -> -direction * (width / 3) } +
                    fadeOut(tween(170))
                )
        },
        label = "forecast-month-grid",
    ) { shownMonth ->
        val startIndex = if (weekStartsMonday) 1 else 7
        val firstOffset = (shownMonth.atDay(1).dayOfWeek.value - startIndex + 7) % 7
        val weeks = (firstOffset + shownMonth.lengthOfMonth() + 6) / 7
        val gridStart = shownMonth.atDay(1).minusDays(firstOffset.toLong())
        val shape = RoundedCornerShape(18.dp)
        val separator = colors.hairline.copy(alpha = 0.75f)
        val selectedTint = colors.accent.copy(alpha = if (colors.dark) 0.28f else 0.16f)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(colors.card)
                .border(1.dp, colors.hairline.copy(alpha = 0.85f), shape),
        ) {
            repeat(weeks) { week ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp),
                ) {
                    repeat(7) { column ->
                        val date = gridStart.plusDays((week * 7 + column).toLong())
                        val inMonth = YearMonth.from(date) == shownMonth
                        val isToday = date == today
                        val isSelected = date == selected
                        val count = counts[date] ?: 0
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight()
                                .alpha(if (inMonth) 1f else 0.42f)
                                .background(
                                    if (isSelected) selectedTint else Color.Transparent,
                                )
                                .drawBehind {
                                    val stroke = 1.dp.toPx()
                                    if (column < 6) {
                                        drawLine(
                                            color = separator,
                                            start = Offset(size.width - stroke / 2f, 0f),
                                            end = Offset(size.width - stroke / 2f, size.height),
                                            strokeWidth = stroke,
                                        )
                                    }
                                    if (week < weeks - 1) {
                                        drawLine(
                                            color = separator,
                                            start = Offset(0f, size.height - stroke / 2f),
                                            end = Offset(size.width, size.height - stroke / 2f),
                                            strokeWidth = stroke,
                                        )
                                    }
                                }
                                .clickable { onSelect(date) }
                                .padding(horizontal = 3.dp, vertical = 4.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(20.dp)
                                        .clip(CircleShape)
                                        .background(if (isToday) colors.accent else Color.Transparent),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = "${date.dayOfMonth}",
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontSize = 11.sp,
                                            lineHeight = 13.sp,
                                            fontWeight = if (isToday || isSelected) {
                                                FontWeight.SemiBold
                                            } else {
                                                FontWeight.Normal
                                            },
                                        ),
                                        color = when {
                                            isToday -> colors.onAccent
                                            inMonth -> colors.ink
                                            else -> colors.faint
                                        },
                                    )
                                }
                                Spacer(modifier = Modifier.weight(1f))
                                if (count > 0) {
                                    Text(
                                        text = count.toString(),
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontSize = 9.sp,
                                            lineHeight = 11.sp,
                                        ),
                                        color = if (isSelected) colors.accent else colors.faint,
                                        maxLines = 1,
                                    )
                                }
                            }
                            Spacer(modifier = Modifier.weight(1f))
                            Column(
                                modifier = Modifier.fillMaxWidth(),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                repeat(count.coerceAtMost(2)) {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .height(4.dp)
                                            .clip(CircleShape)
                                            .background(
                                                if (isSelected || isToday) {
                                                    colors.accent.copy(alpha = 0.85f)
                                                } else {
                                                    colors.accent.copy(
                                                        alpha = if (inMonth) 0.42f else 0.22f,
                                                    )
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
    }
}
