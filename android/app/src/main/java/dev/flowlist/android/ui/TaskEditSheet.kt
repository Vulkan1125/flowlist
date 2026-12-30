package dev.flowlist.android.ui

import androidx.compose.material3.Surface
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import android.app.DatePickerDialog

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AttachFile
import androidx.compose.material.icons.outlined.DriveFileMove
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.DragHandle
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Place
import androidx.compose.material.icons.rounded.ViewKanban
import androidx.compose.material.icons.rounded.DownloadDone
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.FaviconLoader
import androidx.compose.ui.zIndex
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import dev.flowlist.android.data.ChecklistDto
import dev.flowlist.android.data.BoardDto
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.attachmentDisplayName
import dev.flowlist.android.data.attachmentUrl
import dev.flowlist.android.data.canPreviewAttachment
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.TaskAlertDto
import dev.flowlist.android.data.TaskDto
import dev.flowlist.android.data.TaskEdit
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import dev.flowlist.android.data.repeatClockMessage
import dev.flowlist.android.data.repeatRuleJson
import dev.flowlist.android.data.repeatWeekdayName
import dev.flowlist.android.data.isOverdue
import dev.flowlist.android.data.isToday
import dev.flowlist.android.data.label

private enum class StepMode { Parallel, Sequential, OneOff }

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun TaskEditSheet(
    task: TaskDto,
    projects: List<ProjectDto>,
    folders: List<FolderDto> = emptyList(),
    tags: List<TagDto>,
    settings: SettingsDto,
    effectiveDue: StampDto? = task.due,
    effectiveDefer: StampDto? = task.defer,
    effectivePlanned: StampDto? = task.planned,
    subtasks: List<TaskDto>,
    moveTargets: List<TaskDto>,
    pending: Boolean,
    weekStartsMonday: Boolean = true,
    defaultTimeMinutes: Int = 9 * 60,
    noteTextSize: Int = 15,
    noteColors: Boolean = true,
    onNoteTextSizeChange: ((Int) -> Unit)? = null,
    onDismiss: () -> Unit,
    onSave: (TaskEdit) -> Unit,
    onCreateProject: (String) -> Unit,
    onCreateTag: (String) -> Unit,
    boards: List<BoardDto> = emptyList(),
    taskBoardNames: List<String> = emptyList(),
    onAddToBoard: (String, String) -> Unit = { _, _ -> },
    savedAttachments: Set<String>,
    onAddAttachment: () -> Unit,
    onSaveAttachment: (String) -> Unit,
    onRemoveSavedAttachment: (String) -> Unit,
    onOpenAttachment: (String) -> Unit,
    onPreviewAttachment: (String) -> Unit,
    onRemoveAttachment: (String) -> Unit,
    onAddSubtask: (String) -> Unit,
    onToggleSubtask: (TaskDto, Boolean) -> Unit,
    onMoveSubtask: (TaskDto, TaskDto) -> Unit,
    onDeleteSubtask: (TaskDto) -> Unit,
    onReorderSubtasks: (List<TaskDto>) -> Unit,
    onAddLink: (String, String) -> Unit,
    onRenameLink: (String, String, String) -> Unit,
    onChecklist: (ChecklistDto, Boolean) -> Unit,
    onAddChecklist: (String) -> Unit,
    onDeleteChecklist: (ChecklistDto) -> Unit,
    onMoveChecklist: (ChecklistDto, Int) -> Unit,
    onDeleteSeries: () -> Unit,
    onComplete: () -> Unit,
    onConvertToProject: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var title by remember(task.id) { mutableStateOf(task.title) }
    var notes by remember(task.id) { mutableStateOf(task.notes) }
    var contact by remember(task.id) { mutableStateOf(task.contact) }
    var noteEditing by remember(task.id) { mutableStateOf(false) }
    var inspectorTab by remember(task.id) { mutableStateOf("info") }
    var showBoardPicker by remember { mutableStateOf(false) }
    var boardPickColumns by remember { mutableStateOf<BoardDto?>(null) }
    var project by remember(task.id) { mutableStateOf(task.project) }
    var heading by remember(task.id) { mutableStateOf(task.heading) }
    val headingOptions = remember(project, projects) {
        projects.firstOrNull { it.id == project }?.headings.orEmpty()
    }
    LaunchedEffect(project, headingOptions) {
        if (heading != null && headingOptions.none { it.id == heading }) {
            heading = null
        }
    }
    val singleActionProject = remember(project, projects) {
        projects.firstOrNull { it.id == project }?.kind == "single_actions"
    }
    var due by remember(task.id) { mutableStateOf(task.due) }
    var defer by remember(task.id) { mutableStateOf(task.defer) }
    var planned by remember(task.id) { mutableStateOf(task.planned) }
    var priority by remember(task.id) { mutableStateOf(task.priority) }
    var flagged by remember(task.id) { mutableStateOf(task.flagged) }
    var fullscreenReminder by remember(task.id) { mutableStateOf(task.fullscreenReminder) }
    var alerts by remember(task.id) { mutableStateOf(task.alerts) }
    var removedNotifications by remember(task.id) { mutableStateOf(task.removedNotifications) }
    var customNotifications by remember(task.id) { mutableStateOf(task.customNotifications) }
    var reminderAt by remember(task.id) { mutableStateOf(task.reminderAt) }
    var reminderMatchDue by remember(task.id) { mutableStateOf(task.reminderMatchDue) }
    val inheritedFullscreen = remember(task.id, task.project, projects) {
        task.project?.let { id -> projects.firstOrNull { it.id == id }?.fullscreenReminder } == true
    }
    var stepMode by remember(task.id) {
        mutableStateOf(
            when {
                task.stepsOneOff -> StepMode.OneOff
                task.sequential -> StepMode.Sequential
                else -> StepMode.Parallel
            },
        )
    }
    var confirmOneOff by remember(task.id) { mutableStateOf(false) }
    var estimate by remember(task.id) {
        mutableStateOf(task.estimateMin?.toString().orEmpty())
    }
    var selectedTags by remember(task.id) { mutableStateOf(task.tags.toSet()) }
    var movingSubtask by remember { mutableStateOf<TaskDto?>(null) }
    var targetFilter by remember { mutableStateOf("") }
    var addingSubtask by remember { mutableStateOf(false) }
    var subtaskTitle by remember { mutableStateOf("") }
    var orderedSubtasks by remember(task.id) { mutableStateOf(subtasks) }
    LaunchedEffect(task.id, subtasks.map { it.id }) { orderedSubtasks = subtasks }
    var subtaskDragId by remember(task.id) { mutableStateOf<String?>(null) }
    var subtaskDragFrom by remember(task.id) { mutableIntStateOf(-1) }
    var subtaskDragTo by remember(task.id) { mutableIntStateOf(-1) }
    var subtaskDragOffset by remember(task.id) { mutableFloatStateOf(0f) }
    var subtaskSettleFrom by remember(task.id) { mutableFloatStateOf(0f) }
    var subtaskSettleTo by remember(task.id) { mutableFloatStateOf(0f) }
    var subtaskSettling by remember(task.id) { mutableStateOf(false) }
    var subtaskRowHeight by remember(task.id) { mutableFloatStateOf(0f) }
    val subtaskRowPx = if (subtaskRowHeight > 0f) {
        subtaskRowHeight
    } else {
        with(LocalDensity.current) { 48.dp.toPx() }
    }
    val subtaskSettle = remember { Animatable(0f) }
    val subtaskScope = rememberCoroutineScope()
    var linkOpen by remember { mutableStateOf(false) }
    var linkText by remember { mutableStateOf("") }
    var linkName by remember { mutableStateOf("") }
    var renamingLink by remember { mutableStateOf<String?>(null) }
    var oneOffDragId by remember(task.id) { mutableStateOf<String?>(null) }
    var oneOffDragOffset by remember(task.id) { mutableFloatStateOf(0f) }
    var oneOffRowHeight by remember(task.id) { mutableFloatStateOf(0f) }
    var repeat by remember(task.id) { mutableStateOf(task.repeat) }
    var confirmSeries by remember { mutableStateOf(false) }
    val subtaskFocus = remember { FocusRequester() }
    var pendingProjectName by remember { mutableStateOf<String?>(null) }
    var pendingTagName by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(addingSubtask) {
        if (addingSubtask) {
            delay(120)
            subtaskFocus.requestFocus()
        }
    }
    LaunchedEffect(projects, pendingProjectName) {
        val wanted = pendingProjectName ?: return@LaunchedEffect
        projects.firstOrNull { it.name.equals(wanted, ignoreCase = true) }?.let { created ->
            project = created.id
            heading = null
            pendingProjectName = null
        }
    }
    LaunchedEffect(tags, pendingTagName) {
        val wanted = pendingTagName ?: return@LaunchedEffect
        tags.firstOrNull { it.name.equals(wanted, ignoreCase = true) }?.let { created ->
            selectedTags = selectedTags + created.id
            pendingTagName = null
        }
    }
    var showProjectPicker by remember { mutableStateOf(false) }
    var newProjectOpen by remember { mutableStateOf(false) }
    var newTagOpen by remember { mutableStateOf(false) }
    var showTagPicker by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }
    var moreActions by remember { mutableStateOf(false) }
    var datePickerTarget by remember { mutableStateOf("due") }
    var showDueSheet by remember { mutableStateOf(false) }
    var showReminderSheet by remember { mutableStateOf(false) }
    var dateError by remember { mutableStateOf<String?>(null) }
    var pendingSave by remember(task.id) { mutableStateOf<TaskEdit?>(null) }

    val repeatObject = repeat as? JsonObject
    val repeatUnit = (repeatObject?.get("unit") as? JsonPrimitive)?.content
    val repeatEvery = (repeatObject?.get("every") as? JsonPrimitive)?.content?.toIntOrNull() ?: 1
    val repeatSchedule = (repeatObject?.get("schedule") as? JsonPrimitive)?.content ?: "fixed"
    val repeatMode = (repeatObject?.get("mode") as? JsonPrimitive)?.content ?: "due_again"
    val repeatEndObject = repeatObject?.get("end") as? JsonObject
    val repeatEndKind = (repeatEndObject?.get("kind") as? JsonPrimitive)?.content ?: "never"
    val repeatEndValue = (repeatEndObject?.get("date") as? JsonPrimitive)?.content
    val repeatEndCount = repeatEndValue?.toIntOrNull() ?: 3
    val repeatCompleted = (repeatObject?.get("completed_count") as? JsonPrimitive)
        ?.content?.toIntOrNull() ?: 0
    val repeatWeekdaysJson = repeatObject?.get("weekdays")
    val repeatWeekdays = (repeatWeekdaysJson as? JsonArray)
        ?.mapNotNull { (it as? JsonPrimitive)?.content?.toIntOrNull() }
        ?.toSet()
        .orEmpty()
    val repeatPatternJson = repeatObject?.get("pattern")
    val repeatPattern = repeatPatternJson as? JsonObject
    val repeatPatternKind = (repeatPattern?.get("kind") as? JsonPrimitive)?.content
    val repeatPatternNth = (repeatPattern?.get("nth") as? JsonPrimitive)
        ?.content?.toIntOrNull()
    val repeatPatternWeekday = (repeatPattern?.get("weekday") as? JsonPrimitive)
        ?.content?.toIntOrNull()
    var showRepeatEndPicker by remember { mutableStateOf(false) }
    var showRepeatPatternMenu by remember { mutableStateOf(false) }
    var repeatError by remember { mutableStateOf<String?>(null) }
    val repeatSummary = if (repeat == null) {
        "None"
    } else {
        when (repeatUnit) {
            "minutes" -> "Minutes"
            "hours" -> "Hourly"
            "days" -> "Daily"
            "weeks" -> "Weekly"
            "months" -> "Monthly"
            "years" -> "Yearly"
            else -> "Daily"
        }
    }
    val repeatInfo = if (repeat == null) {
        null
    } else {
        buildString {
            append(repeatSummary)
            if (repeatEvery > 1) append(" · every $repeatEvery")
            if (repeatSchedule == "after_completion") append(" · after completion")
        }
    }
    val folderMap = remember(folders) { folders.associateBy { it.id } }

    fun nthPatternJson(nth: Int, weekday: Int): JsonObject = buildJsonObject {
        put("kind", "nth_weekday")
        put("nth", nth)
        put("weekday", weekday % 7)
    }

    fun setRule(
        unit: String? = repeatUnit,
        every: Int = repeatEvery,
        schedule: String = repeatSchedule,
        mode: String = repeatMode,
        endKind: String = repeatEndKind,
        endDate: String? = repeatEndValue,
        endCount: Int = repeatEndCount,
        weekdays: JsonElement? = repeatWeekdaysJson,
        pattern: JsonElement? = repeatPatternJson,
    ) {
        if (unit == null) {
            repeat = null
            repeatError = null
            return
        }
        repeatClockMessage(unit, mode, due, defer)?.let { message ->
            repeatError = message
            return
        }
        repeatError = null
        repeat = repeatRuleJson(
            mode = mode,
            schedule = schedule,
            every = every,
            unit = unit,
            endKind = endKind,
            endDate = endDate,
            endCount = endCount,
            completedCount = repeatCompleted,
            weekdays = weekdays,
            pattern = pattern,
        )
    }

    fun setRepeat(unit: String?) {
        if (unit == null) {
            repeat = null
            repeatError = null
            return
        }
        val pattern = if (unit == "months") repeatPatternJson else JsonNull
        setRule(unit = unit, pattern = pattern)
    }

    fun submitSubtask() {
        val name = subtaskTitle.trim()
        if (name.isEmpty()) return
        if (stepMode == StepMode.OneOff) onAddChecklist(name) else onAddSubtask(name)
        subtaskTitle = ""
        addingSubtask = false
    }

    fun applyStamp(value: StampDto?) {
        when (datePickerTarget) {
            "defer" -> defer = value
            "planned" -> planned = value
            else -> due = value
        }
        dateError = null
        repeatError = null
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        modifier = Modifier.windowInsetsPadding(
            WindowInsets.statusBars.only(WindowInsetsSides.Top),
        ),
        sheetState = sheet,
        containerColor = colors.sheet,
        shape = FlowSheetShape,
        dragHandle = { SheetHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 30.dp),
        ) {
            Spacer(modifier = Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                CheckCircle(
                    checked = task.completed,
                    onClick = onComplete,
                    priority = task.priority,
                )
                Spacer(modifier = Modifier.width(14.dp))
                if (inspectorTab == "info") {
                    Text(
                        text = title.ifBlank { "Untitled task" },
                        style = MaterialTheme.typography.headlineSmall.copy(
                            lineHeight = 28.sp,
                            fontWeight = FontWeight.SemiBold,
                        ),
                        color = if (title.isBlank()) colors.faint else colors.ink,
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    OutlinedTextField(
                        value = title,
                        onValueChange = { title = it },
                        placeholder = { Text("Task name", color = colors.faint) },
                        textStyle = TextStyle(
                            fontSize = 22.sp,
                            lineHeight = 28.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = colors.ink,
                        ),
                        colors = borderlessColors(),
                        modifier = Modifier.weight(1f),
                    )
                }
                Box {
                    Surface(
                        onClick = { moreActions = true },
                        modifier = Modifier.size(40.dp),
                        shape = CircleShape,
                        color = colors.card,
                        contentColor = colors.ink,
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = Icons.Rounded.MoreVert,
                                contentDescription = "More actions",
                                tint = colors.ink,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                    DropdownMenu(
                        expanded = moreActions,
                        onDismissRequest = { moreActions = false },
                        containerColor = colors.raised,
                        shape = RoundedCornerShape(20.dp),
                    ) {
                        DropdownMenuItem(
                            text = { Text("Convert to project", color = colors.ink) },
                            onClick = {
                                moreActions = false
                                onConvertToProject()
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Move to Trash", color = colors.danger) },
                            onClick = {
                                moreActions = false
                                confirmDelete = true
                            },
                        )
                        if (task.repeat != null) {
                            DropdownMenuItem(
                                text = { Text("Delete whole series", color = colors.danger) },
                                onClick = {
                                    moreActions = false
                                    confirmSeries = true
                                },
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.width(6.dp))
                Surface(
                    onClick = onDismiss,
                    modifier = Modifier.size(40.dp),
                    shape = CircleShape,
                    color = colors.card,
                    contentColor = colors.ink,
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            Icons.Rounded.Close,
                            contentDescription = "Close",
                            tint = colors.ink,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }
            if (pending) {
                Text(
                    text = "Waiting to sync",
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.warning,
                    modifier = Modifier.padding(start = 50.dp, bottom = 2.dp),
                )
            }
            Spacer(modifier = Modifier.height(10.dp))
            InspectorTabs(selected = inspectorTab, onSelect = { inspectorTab = it })
            Spacer(modifier = Modifier.height(10.dp))
            if (inspectorTab == "info") {
                TaskInfoTab(
                    projectLabel = project?.let { id ->
                        projects.firstOrNull { it.id == id }?.let { projectPathLabel(it, folderMap) }
                    },
                    headingTitle = headingOptions.firstOrNull { it.id == heading }?.title,
                    priority = priority,
                    flagged = flagged,
                    due = due,
                    defer = defer,
                    planned = planned,
                    repeatLabel = repeatInfo,
                    estimateMin = estimate.toIntOrNull()?.takeIf { it > 0 },
                    fullscreenReminder = fullscreenReminder,
                    reminderAt = reminderAt,
                    reminderMatchDue = reminderMatchDue,
                    tagNames = tags.filter { it.id in selectedTags }.map { it.name },
                    boardNames = taskBoardNames,
                    attachments = task.attachments,
                    contact = contact,
                    savedAttachments = savedAttachments,
                    notes = notes,
                    noteColors = noteColors,
                    subtasks = if (stepMode == StepMode.OneOff) {
                        task.checklist.map { it.title to it.completed }
                    } else {
                        orderedSubtasks.map { it.title to it.completed }
                    },
                    stepModeLabel = when (stepMode) {
                        StepMode.Sequential -> "Sequential"
                        StepMode.OneOff -> "One-off"
                        else -> "Parallel"
                    },
                    alertCount = alerts.size + customNotifications.size,
                    removedCount = removedNotifications.size,
                    onOpenAttachment = onOpenAttachment,
                    onPreviewAttachment = onPreviewAttachment,
                )
            } else {
            ContactEditorSection(
                contact = contact,
                onChange = { contact = it },
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 14.dp),
            )
            Spacer(modifier = Modifier.height(12.dp))
            NoteEditor(
                value = notes,
                onValueChange = { notes = it },
                editing = noteEditing,
                onEditingChange = { noteEditing = it },
                textSize = noteTextSize,
                onTextSizeChange = onNoteTextSizeChange,
                colored = noteColors,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 10.dp),
            )

            Spacer(modifier = Modifier.height(16.dp))
            AttachmentSection(
                attachments = task.attachments,
                savedAttachments = savedAttachments,
                showSaveState = true,
                onOpen = { path ->
                    if (canPreviewAttachment(path)) {
                        onPreviewAttachment(path)
                    } else {
                        onOpenAttachment(path)
                    }
                },
                onToggleSaved = { path, _ ->
                    if (path in savedAttachments) {
                        onRemoveSavedAttachment(path)
                    } else {
                        onSaveAttachment(path)
                    }
                },
                onRenameLink = { path ->
                    renamingLink = path
                    linkText = attachmentUrl(path)
                    linkName = path.substringAfter('\t', "").trim()
                    linkOpen = true
                },
                onRemove = onRemoveAttachment,
                onChooseFile = onAddAttachment,
                onAddLink = {
                    renamingLink = null
                    linkText = ""
                    linkName = ""
                    linkOpen = true
                },
                modifier = Modifier.fillMaxWidth(),
            )

            Spacer(modifier = Modifier.height(12.dp))
            FlowDropdownField(
                label = "Repeat",
                value = repeatSummary,
                options = listOf(
                    FlowDropdownOption(label = "None", selected = repeat == null) {
                        setRepeat(null)
                    },
                    FlowDropdownOption(label = "Hourly", selected = repeatUnit == "hours") {
                        setRule(
                            unit = "hours",
                            every = if (repeatUnit == "hours") repeatEvery else 1,
                            pattern = JsonNull,
                        )
                    },
                    FlowDropdownOption(label = "Minutes", selected = repeatUnit == "minutes") {
                        setRule(
                            unit = "minutes",
                            every = if (repeatUnit == "minutes") repeatEvery else 30,
                            pattern = JsonNull,
                        )
                    },
                    FlowDropdownOption(label = "Daily", selected = repeatUnit == "days") {
                        setRepeat("days")
                    },
                    FlowDropdownOption(label = "Weekly", selected = repeatUnit == "weeks") {
                        setRepeat("weeks")
                    },
                    FlowDropdownOption(label = "Monthly", selected = repeatUnit == "months") {
                        setRepeat("months")
                    },
                    FlowDropdownOption(label = "Yearly", selected = repeatUnit == "years") {
                        setRepeat("years")
                    },
                ),
            )
            if (repeat != null) {
                val unitLabel = when (repeatUnit) {
                    "minutes" -> if (repeatEvery == 1) "minute" else "minutes"
                    "hours" -> if (repeatEvery == 1) "hour" else "hours"
                    "weeks" -> "weeks"
                    "months" -> "months"
                    "years" -> "years"
                    else -> "days"
                }
                Spacer(modifier = Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Every",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = "−",
                        style = MaterialTheme.typography.titleMedium,
                        color = colors.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(percent = 50))
                            .clickable { setRule(every = (repeatEvery - 1).coerceAtLeast(1)) }
                            .padding(horizontal = 12.dp, vertical = 4.dp),
                    )
                    Text(
                        text = repeatEvery.toString(),
                        style = MaterialTheme.typography.titleMedium,
                        color = colors.ink,
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                    Text(
                        text = "+",
                        style = MaterialTheme.typography.titleMedium,
                        color = colors.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(percent = 50))
                            .clickable { setRule(every = (repeatEvery + 1).coerceAtMost(99)) }
                            .padding(horizontal = 12.dp, vertical = 4.dp),
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = unitLabel,
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.ink,
                    )
                }
                if (repeatUnit == "months") {
                    val patternWeekday = repeatPatternWeekday
                        ?: (due ?: defer)?.local()?.dayOfWeek?.value?.rem(7)
                        ?: 1
                    val weekdayName = repeatWeekdayName(patternWeekday) ?: "Monday"
                    val patternChoices: List<Pair<String, JsonElement>> = buildList {
                        add("Same date" to JsonNull)
                        listOf("1st", "2nd", "3rd", "4th", "5th")
                            .forEachIndexed { index, label ->
                                add(
                                    "$label $weekdayName" to
                                        nthPatternJson(index + 1, patternWeekday),
                                )
                            }
                        add(
                            "Last weekend day" to buildJsonObject {
                                put("kind", "last_weekend_day")
                            },
                        )
                    }
                    val patternLabel = when (repeatPatternKind) {
                        "nth_weekday" -> patternChoices[
                            (repeatPatternNth ?: 1).coerceIn(1, 5)
                        ].first
                        "last_weekend_day" -> patternChoices.last().first
                        else -> patternChoices.first().first
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    Label("Repeat on")
                    Box {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(FlowFieldShape)
                                .background(colors.field)
                                .clickable { showRepeatPatternMenu = true }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = patternLabel,
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.ink,
                                modifier = Modifier.weight(1f),
                            )
                            Icon(
                                imageVector = Icons.Rounded.ExpandMore,
                                contentDescription = null,
                                tint = colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        DropdownMenu(
                            expanded = showRepeatPatternMenu,
                            onDismissRequest = { showRepeatPatternMenu = false },
                        ) {
                            patternChoices.forEach { (label, pattern) ->
                                DropdownMenuItem(
                                    text = {
                                        Text(
                                            text = label,
                                            style = MaterialTheme.typography.bodyMedium,
                                            color = colors.ink,
                                        )
                                    },
                                    onClick = {
                                        setRule(unit = "months", pattern = pattern)
                                        showRepeatPatternMenu = false
                                    },
                                )
                            }
                        }
                    }
                    val patternExplanation = when (repeatPatternKind) {
                        "nth_weekday" -> {
                            val ordinal = when (repeatPatternNth) {
                                1 -> "first"
                                2 -> "second"
                                3 -> "third"
                                4 -> "fourth"
                                else -> "fifth"
                            }
                            "Runs on the $ordinal $weekdayName of the month."
                        }
                        "last_weekend_day" ->
                            "Runs on the last Saturday or Sunday of the month."
                        else -> null
                    }
                    patternExplanation?.let { explanation ->
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = explanation,
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.faint,
                        )
                    }
                    if (repeatPatternKind == "nth_weekday") {
                        val weekdayOptions = listOf(
                            0 to "Sun",
                            1 to "Mon",
                            2 to "Tue",
                            3 to "Wed",
                            4 to "Thu",
                            5 to "Fri",
                            6 to "Sat",
                        )
                        val currentWeekday = repeatPatternWeekday ?: patternWeekday
                        FlowDropdownField(
                            label = "Weekday",
                            value = weekdayOptions.firstOrNull { it.first == currentWeekday }?.second
                                ?: "Mon",
                            options = weekdayOptions.map { (day, label) ->
                                FlowDropdownOption(
                                    label = label,
                                    selected = currentWeekday == day,
                                ) {
                                    setRule(
                                        unit = "months",
                                        pattern = nthPatternJson(
                                            repeatPatternNth ?: 1,
                                            day,
                                        ),
                                    )
                                }
                            },
                        )
                    }
                }
                if (repeatUnit == "days") {
                    Spacer(modifier = Modifier.height(6.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(
                            0 to "Sun",
                            1 to "Mon",
                            2 to "Tue",
                            3 to "Wed",
                            4 to "Thu",
                            5 to "Fri",
                            6 to "Sat",
                        ).forEach { (day, label) ->
                            PriorityPill(label, day in repeatWeekdays, colors.accent) {
                                val next = if (day in repeatWeekdays) {
                                    repeatWeekdays - day
                                } else {
                                    repeatWeekdays + day
                                }
                                val json = if (next.isEmpty()) {
                                    JsonNull
                                } else {
                                    kotlinx.serialization.json.buildJsonArray {
                                        next.sorted().forEach { add(JsonPrimitive(it)) }
                                    }
                                }
                                setRule(weekdays = json)
                            }
                        }
                    }
                }
                Spacer(modifier = Modifier.height(8.dp))
                FlowDropdownField(
                    label = "Schedule",
                    value = if (repeatSchedule == "after_completion") "After completion" else "Fixed",
                    options = listOf(
                        FlowDropdownOption(label = "Fixed", selected = repeatSchedule == "fixed") {
                            setRule(schedule = "fixed")
                        },
                        FlowDropdownOption(
                            label = "After completion",
                            selected = repeatSchedule == "after_completion",
                        ) {
                            setRule(schedule = "after_completion")
                        },
                    ),
                )
                FlowDropdownField(
                    label = "From",
                    value = if (repeatMode == "defer_another") "Defer another" else "Due again",
                    options = listOf(
                        FlowDropdownOption(label = "Due again", selected = repeatMode == "due_again") {
                            setRule(mode = "due_again")
                        },
                        FlowDropdownOption(
                            label = "Defer another",
                            selected = repeatMode == "defer_another",
                        ) {
                            setRule(mode = "defer_another")
                        },
                    ),
                )
                FlowDropdownField(
                    label = "Ends",
                    value = when (repeatEndKind) {
                        "on_date" -> "On date"
                        "after_count" -> "After N"
                        else -> "Never"
                    },
                    options = listOf(
                        FlowDropdownOption(label = "Never", selected = repeatEndKind == "never") {
                            setRule(endKind = "never")
                        },
                        FlowDropdownOption(label = "On date", selected = repeatEndKind == "on_date") {
                            setRule(
                                endKind = "on_date",
                                endDate = repeatEndValue ?: LocalDate.now().toString(),
                            )
                        },
                        FlowDropdownOption(label = "After N", selected = repeatEndKind == "after_count") {
                            setRule(endKind = "after_count")
                        },
                    ),
                )
                when (repeatEndKind) {
                    "on_date" -> {
                        Spacer(modifier = Modifier.height(4.dp))
                        EditRow(
                            label = "Repeat ends",
                            value = repeatEndValue ?: "Choose a date",
                            valueColor = if (repeatEndValue != null) colors.ink else colors.faint,
                            clearable = false,
                            onClear = {},
                            onClick = { showRepeatEndPicker = true },
                        )
                    }
                    "after_count" -> {
                        Spacer(modifier = Modifier.height(4.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = "After",
                                style = MaterialTheme.typography.labelMedium,
                                color = colors.faint,
                            )
                            Spacer(modifier = Modifier.width(10.dp))
                            Text(
                                text = "−",
                                style = MaterialTheme.typography.titleMedium,
                                color = colors.accent,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(percent = 50))
                                    .clickable {
                                        setRule(endCount = (repeatEndCount - 1).coerceAtLeast(1))
                                    }
                                    .padding(horizontal = 12.dp, vertical = 4.dp),
                            )
                            Text(
                                text = repeatEndCount.toString(),
                                style = MaterialTheme.typography.titleMedium,
                                color = colors.ink,
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                            Text(
                                text = "+",
                                style = MaterialTheme.typography.titleMedium,
                                color = colors.accent,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(percent = 50))
                                    .clickable {
                                        setRule(endCount = (repeatEndCount + 1).coerceAtMost(99))
                                    }
                                    .padding(horizontal = 12.dp, vertical = 4.dp),
                            )
                            Spacer(modifier = Modifier.width(10.dp))
                            Text(
                                text = "times",
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.ink,
                            )
                        }
                    }
                }
                val repeatEndSummary = when (repeatEndKind) {
                    "on_date" -> repeatEndValue?.let { value ->
                        runCatching {
                            "Ends on ${LocalDate.parse(value).format(DateTimeFormatter.ofPattern("d MMM yyyy"))}"
                        }.getOrNull()
                    }
                    "after_count" -> {
                        val done = repeatCompleted.coerceAtMost(repeatEndCount)
                        val remaining = (repeatEndCount - done).coerceAtLeast(1)
                        val anchor = when (repeatMode) {
                            "defer_another" -> defer ?: due
                            else -> due ?: defer
                        }?.local()?.toLocalDate()
                        var last = anchor
                        if (repeatSchedule == "fixed" && anchor != null) {
                            var date = anchor!!
                            repeat(remaining - 1) {
                                date = if (repeatWeekdays.isNotEmpty()) {
                                    var next = date.plusDays(1)
                                    while ((next.dayOfWeek.value % 7) !in repeatWeekdays) {
                                        next = next.plusDays(1)
                                    }
                                    next
                                } else {
                                    when (repeatUnit) {
                                        "weeks" -> date.plusWeeks(repeatEvery.toLong())
                                        "months" -> date.plusMonths(repeatEvery.toLong())
                                        "years" -> date.plusYears(repeatEvery.toLong())
                                        else -> date.plusDays(repeatEvery.toLong())
                                    }
                                }
                            }
                            last = date
                        }
                        buildString {
                            append("Ends after $repeatEndCount occurrence")
                            if (repeatEndCount != 1) append("s")
                            if (done > 0) append(" · $done done")
                            if (last != null) {
                                append(
                                    " · last on ${last.format(DateTimeFormatter.ofPattern("d MMM yyyy"))}",
                                )
                            } else if (repeatSchedule == "after_completion") {
                                append(" · dates follow each completion")
                            }
                        }
                    }
                    else -> null
                }
                if (repeatEndSummary != null) {
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = repeatEndSummary,
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
                if (showRepeatEndPicker) {
                    val context = LocalContext.current
                    LaunchedEffect(Unit) {
                        val initial = repeatEndValue
                            ?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
                            ?: LocalDate.now()
                        val dialog = DatePickerDialog(
                            context,
                            { _, year, month, day ->
                                setRule(
                                    endKind = "on_date",
                                    endDate = LocalDate.of(year, month + 1, day).toString(),
                                )
                                showRepeatEndPicker = false
                            },
                            initial.year,
                            initial.monthValue - 1,
                            initial.dayOfMonth,
                        )
                        dialog.setOnCancelListener { showRepeatEndPicker = false }
                        dialog.show()
                    }
                }
            }
            repeatError?.let { message ->
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = message,
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.danger,
                )
            }

            Spacer(modifier = Modifier.height(10.dp))
            EditRow(
                label = "Due",
                value = due?.label() ?: "No date",
                valueColor = when {
                    due?.isOverdue() == true -> colors.danger
                    due?.isToday() == true -> colors.success
                    due != null -> colors.ink
                    else -> colors.faint
                },
                clearable = due != null,
                onClear = {
                    due = null
                    dateError = null
                    repeatError = null
                },
                onClick = {
                    datePickerTarget = "due"
                    showDueSheet = true
                },
            )
            EditRow(
                label = "Defer",
                value = defer?.label() ?: "No date",
                valueColor = if (defer != null) colors.ink else colors.faint,
                clearable = defer != null,
                onClear = {
                    defer = null
                    dateError = null
                    repeatError = null
                },
                onClick = {
                    datePickerTarget = "defer"
                    showDueSheet = true
                },
            )
            EditRow(
                label = "Planned",
                value = planned?.label() ?: "No date",
                valueColor = if (planned != null) colors.ink else colors.faint,
                clearable = planned != null,
                onClear = {
                    planned = null
                    dateError = null
                    repeatError = null
                },
                onClick = {
                    datePickerTarget = "planned"
                    showDueSheet = true
                },
            )

            EditRow(
                label = "Project",
                value = projects.firstOrNull { it.id == project }?.name ?: "Inbox",
                valueColor = colors.ink,
                clearable = false,
                onClick = { showProjectPicker = true },
                trailing = {
                    Icon(
                        Icons.Rounded.ExpandMore,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(18.dp),
                    )
                },
            )

            if (headingOptions.isNotEmpty()) {
                Spacer(modifier = Modifier.height(6.dp))
                FlowDropdownField(
                    label = "Heading",
                    value = headingOptions.firstOrNull { it.id == heading }?.title ?: "No heading",
                    options = buildList {
                        add(
                            FlowDropdownOption(label = "No heading", selected = heading == null) {
                                heading = null
                            },
                        )
                        headingOptions.forEach { item ->
                            add(
                                FlowDropdownOption(label = item.title, selected = heading == item.id) {
                                    heading = item.id
                                },
                            )
                        }
                    },
                )
            }

            Spacer(modifier = Modifier.height(16.dp))
            if (!singleActionProject) {
            val activeDone = if (stepMode == StepMode.OneOff) {
                task.checklist.count { it.completed }
            } else {
                orderedSubtasks.count { it.completed }
            }
            val activeTotal = if (stepMode == StepMode.OneOff) {
                task.checklist.size
            } else {
                orderedSubtasks.size
            }
            Label(
                if (activeTotal == 0) {
                    "Subtasks"
                } else {
                    "Subtasks · $activeDone/$activeTotal"
                },
            )
            FlowDropdownField(
                label = "Mode",
                value = when (stepMode) {
                    StepMode.Parallel -> "Parallel"
                    StepMode.Sequential -> "Sequential"
                    StepMode.OneOff -> "One-off"
                },
                options = listOf(
                    FlowDropdownOption(
                        label = "Parallel",
                        selected = stepMode == StepMode.Parallel,
                    ) {
                        stepMode = StepMode.Parallel
                    },
                    FlowDropdownOption(
                        label = "Sequential",
                        selected = stepMode == StepMode.Sequential,
                    ) {
                        stepMode = StepMode.Sequential
                    },
                    FlowDropdownOption(
                        label = "One-off",
                        selected = stepMode == StepMode.OneOff,
                    ) {
                        if (stepMode != StepMode.OneOff && orderedSubtasks.isNotEmpty()) {
                            confirmOneOff = true
                        } else {
                            stepMode = StepMode.OneOff
                        }
                    },
                ),
            )
            Spacer(modifier = Modifier.height(6.dp))
            if (stepMode != StepMode.OneOff) {
                var firstIncomplete: String? = null
                if (orderedSubtasks.isNotEmpty()) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(colors.field)
                        .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(18.dp))
                        .padding(horizontal = 10.dp, vertical = 2.dp),
                ) {
                orderedSubtasks.forEachIndexed { index, child ->
                key(child.id) {
                    val blockedBy = if (stepMode == StepMode.Sequential && !child.completed) {
                        firstIncomplete
                    } else {
                        null
                    }
                    val dragging = subtaskDragId == child.id
                    val settlingThis = dragging && subtaskSettling
                    val shift = when {
                        dragging -> 0f
                        subtaskDragFrom >= 0 &&
                            subtaskDragTo > subtaskDragFrom &&
                            index in (subtaskDragFrom + 1)..subtaskDragTo -> -subtaskRowPx
                        subtaskDragFrom >= 0 &&
                            subtaskDragTo < subtaskDragFrom &&
                            index in subtaskDragTo until subtaskDragFrom -> subtaskRowPx
                        else -> 0f
                    }
                    val animatedShift by animateFloatAsState(
                        targetValue = shift,
                        animationSpec = if (subtaskDragFrom >= 0) {
                            spring(dampingRatio = 0.82f, stiffness = 700f)
                        } else {
                            snap()
                        },
                        label = "subtask-shift-$index",
                    )
                    val translation = when {
                        settlingThis ->
                            subtaskSettleFrom +
                                (subtaskSettleTo - subtaskSettleFrom) * subtaskSettle.value
                        dragging -> subtaskDragOffset
                        else -> animatedShift
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .onSizeChanged { size ->
                                if (subtaskRowHeight <= 0f && size.height > 0) {
                                    subtaskRowHeight = size.height.toFloat()
                                }
                            }
                            .zIndex(if (dragging) 1f else 0f)
                            .graphicsLayer { translationY = translation }
                            .padding(vertical = 3.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CheckCircle(
                            checked = child.completed,
                            onClick = { onToggleSubtask(child, !child.completed) },
                            modifier = if (blockedBy != null) Modifier.alpha(0.45f) else Modifier,
                            priority = child.priority,
                        )
                        Spacer(modifier = Modifier.width(10.dp))
                        Text(
                            text = child.title,
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (child.completed || blockedBy != null) colors.faint else colors.ink,
                            textDecoration = if (child.completed) {
                                androidx.compose.ui.text.style.TextDecoration.LineThrough
                            } else {
                                null
                            },
                            maxLines = 1,
                            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(
                            onClick = {
                                movingSubtask = child
                                targetFilter = ""
                            },
                            modifier = Modifier.size(32.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.DriveFileMove,
                                contentDescription = "Move subtask",
                                tint = colors.faint,
                                modifier = Modifier.size(17.dp),
                            )
                        }
                        IconButton(
                            onClick = { onDeleteSubtask(child) },
                            modifier = Modifier.size(32.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "Delete subtask",
                                tint = colors.faint,
                                modifier = Modifier.size(17.dp),
                            )
                        }
                        Box(
                            modifier = Modifier
                                .size(24.dp)
                                .pointerInput(orderedSubtasks, child.id, subtaskRowPx) {
                                    detectDragGesturesAfterLongPress(
                                        onDragStart = {
                                            subtaskDragId = child.id
                                            subtaskDragFrom = index
                                            subtaskDragTo = index
                                            subtaskDragOffset = 0f
                                            subtaskSettling = false
                                        },
                                        onDrag = { change, dragAmount ->
                                            change.consume()
                                            subtaskDragOffset += dragAmount.y
                                            if (subtaskDragFrom >= 0) {
                                                val next = (
                                                    subtaskDragFrom +
                                                        (subtaskDragOffset / subtaskRowPx).roundToInt()
                                                    ).coerceIn(0, orderedSubtasks.lastIndex)
                                                if (next != subtaskDragTo) {
                                                    subtaskDragTo = next
                                                }
                                            }
                                        },
                                        onDragEnd = {
                                            val from = subtaskDragFrom
                                            val to = subtaskDragTo
                                            if (from < 0) {
                                                subtaskDragId = null
                                                return@detectDragGesturesAfterLongPress
                                            }
                                            subtaskSettleFrom = subtaskDragOffset
                                            subtaskSettleTo = if (to != from) {
                                                (to - from) * subtaskRowPx
                                            } else {
                                                0f
                                            }
                                            subtaskSettling = true
                                            subtaskScope.launch {
                                                subtaskSettle.snapTo(0f)
                                                subtaskSettle.animateTo(
                                                    1f,
                                                    tween(
                                                        durationMillis = 180,
                                                        easing = FastOutSlowInEasing,
                                                    ),
                                                )
                                                if (from >= 0 && to != from) {
                                                    val reordered =
                                                        orderedSubtasks.toMutableList()
                                                    val item = reordered.removeAt(from)
                                                    reordered.add(to, item)
                                                    orderedSubtasks = reordered
                                                    onReorderSubtasks(reordered)
                                                }
                                                subtaskDragId = null
                                                subtaskDragFrom = -1
                                                subtaskDragTo = -1
                                                subtaskDragOffset = 0f
                                                subtaskSettleFrom = 0f
                                                subtaskSettleTo = 0f
                                                subtaskSettling = false
                                                subtaskSettle.snapTo(0f)
                                            }
                                        },
                                        onDragCancel = {
                                            if (subtaskDragFrom < 0) {
                                                subtaskDragId = null
                                                return@detectDragGesturesAfterLongPress
                                            }
                                            subtaskSettleFrom = subtaskDragOffset
                                            subtaskSettleTo = 0f
                                            subtaskSettling = true
                                            subtaskScope.launch {
                                                subtaskSettle.snapTo(0f)
                                                subtaskSettle.animateTo(
                                                    1f,
                                                    tween(
                                                        durationMillis = 160,
                                                        easing = FastOutSlowInEasing,
                                                    ),
                                                )
                                                subtaskDragId = null
                                                subtaskDragFrom = -1
                                                subtaskDragTo = -1
                                                subtaskDragOffset = 0f
                                                subtaskSettleFrom = 0f
                                                subtaskSettleTo = 0f
                                                subtaskSettling = false
                                                subtaskSettle.snapTo(0f)
                                            }
                                        },
                                    )
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.DragHandle,
                                contentDescription = "Drag to reorder",
                                tint = colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                    if (
                        stepMode == StepMode.Sequential &&
                        !child.completed &&
                        firstIncomplete == null
                    ) {
                        firstIncomplete = child.title
                    }
                }
                }
                }
            }
            }
            if (stepMode == StepMode.OneOff) {
            if (task.checklist.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(18.dp))
                    .padding(horizontal = 10.dp, vertical = 2.dp),
            ) {
            task.checklist.forEachIndexed { index, item ->
                    val oneOffDragging = oneOffDragId == item.id
                    val rowHeightPx = if (oneOffRowHeight > 0f) {
                        oneOffRowHeight
                    } else {
                        with(LocalDensity.current) { 40.dp.toPx() }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .onSizeChanged { size ->
                                if (oneOffRowHeight <= 0f && size.height > 0) {
                                    oneOffRowHeight = size.height.toFloat()
                                }
                            }
                            .zIndex(if (oneOffDragging) 1f else 0f)
                            .graphicsLayer {
                                if (oneOffDragging) translationY = oneOffDragOffset
                            }
                            .padding(vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CheckCircle(
                            checked = item.completed,
                            onClick = { onChecklist(item, !item.completed) },
                        )
                        Spacer(modifier = Modifier.width(10.dp))
                        Text(
                            text = item.title,
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (item.completed) colors.faint else colors.ink,
                            textDecoration = if (item.completed) {
                                androidx.compose.ui.text.style.TextDecoration.LineThrough
                            } else {
                                null
                            },
                            maxLines = 1,
                            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(
                            onClick = { onDeleteChecklist(item) },
                            modifier = Modifier.size(30.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "Delete one-off",
                                tint = colors.faint,
                                modifier = Modifier.size(15.dp),
                            )
                        }
                        Box(
                            modifier = Modifier
                                .size(24.dp)
                                .pointerInput(task.id, item.id, rowHeightPx) {
                                    detectDragGesturesAfterLongPress(
                                        onDragStart = {
                                            oneOffDragId = item.id
                                            oneOffDragOffset = 0f
                                        },
                                        onDrag = { change, dragAmount ->
                                            change.consume()
                                            oneOffDragOffset += dragAmount.y
                                        },
                                        onDragEnd = {
                                            val from = task.checklist.indexOfFirst { it.id == item.id }
                                            if (from >= 0) {
                                                val to = (
                                                    from + (oneOffDragOffset / rowHeightPx).roundToInt()
                                                    ).coerceIn(0, task.checklist.lastIndex)
                                                if (to != from) onMoveChecklist(item, to)
                                            }
                                            oneOffDragId = null
                                            oneOffDragOffset = 0f
                                        },
                                        onDragCancel = {
                                            oneOffDragId = null
                                            oneOffDragOffset = 0f
                                        },
                                    )
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.DragHandle,
                                contentDescription = "Drag to reorder",
                                tint = colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
            }
            }
            }

            Spacer(modifier = Modifier.height(8.dp))
            if (addingSubtask) {
                OutlinedTextField(
                    value = subtaskTitle,
                    onValueChange = { subtaskTitle = it },
                    placeholder = {
                        Text(
                            if (stepMode == StepMode.OneOff) {
                                "One-off step"
                            } else {
                                "Subtask name"
                            },
                            color = colors.faint,
                        )
                    },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { submitSubtask() }),
                    shape = RoundedCornerShape(14.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = colors.accent,
                        unfocusedBorderColor = Color.Transparent,
                        focusedContainerColor = colors.field,
                        unfocusedContainerColor = colors.field,
                        focusedTextColor = colors.ink,
                        unfocusedTextColor = colors.ink,
                        cursorColor = colors.accent,
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(subtaskFocus),
                )
                Spacer(modifier = Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = { addingSubtask = false; subtaskTitle = "" }) {
                        Text("Cancel", color = colors.faint)
                    }
                    Spacer(modifier = Modifier.width(4.dp))
                    TextButton(onClick = { submitSubtask() }) {
                        Text("Add", color = colors.accent)
                    }
                }
            } else {
                Surface(
                    onClick = { addingSubtask = true },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(42.dp),
                    shape = RoundedCornerShape(14.dp),
                    color = colors.card,
                    contentColor = colors.ink,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                    tonalElevation = 0.dp,
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Add,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = if (stepMode == StepMode.OneOff) {
                                "Add one-off"
                            } else {
                                "Add subtask"
                            },
                            style = MaterialTheme.typography.labelLarge,
                            color = colors.ink,
                        )
                    }
                }
            }
            }

            Spacer(modifier = Modifier.height(14.dp))
            FlowDropdownField(
                label = "Priority",
                value = when (priority) {
                    "high" -> "High"
                    "medium" -> "Medium"
                    "low" -> "Low"
                    else -> "None"
                },
                options = listOf(
                    FlowDropdownOption(label = "None", selected = priority == null) {
                        priority = null
                    },
                    FlowDropdownOption(label = "High", selected = priority == "high", tone = colors.danger) {
                        priority = "high"
                    },
                    FlowDropdownOption(label = "Medium", selected = priority == "medium", tone = colors.warning) {
                        priority = "medium"
                    },
                    FlowDropdownOption(label = "Low", selected = priority == "low", tone = LowPriorityBlue) {
                        priority = "low"
                    },
                ),
            )

            Spacer(modifier = Modifier.height(16.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Label("Flag", modifier = Modifier.weight(1f))
                Switch(
                    checked = flagged,
                    onCheckedChange = { flagged = it },
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = colors.onAccent,
                        checkedTrackColor = colors.accent,
                        uncheckedThumbColor = colors.faint,
                        uncheckedTrackColor = colors.field,
                        uncheckedBorderColor = colors.hairline,
                    ),
                )
            }

            Spacer(modifier = Modifier.height(12.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Label("Full-screen reminder")
                    Text(
                        text = "Take over the screen when this task is due.",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
                Switch(
                    checked = fullscreenReminder,
                    onCheckedChange = { fullscreenReminder = it },
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = colors.onAccent,
                        checkedTrackColor = colors.accent,
                        uncheckedThumbColor = colors.faint,
                        uncheckedTrackColor = colors.field,
                        uncheckedBorderColor = colors.hairline,
                    ),
                )
            }

            if (fullscreenReminder || inheritedFullscreen) {
                Spacer(modifier = Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Label("Match due date & time")
                        Text(
                            text = if (reminderMatchDue) {
                                if (due != null) "Uses the due date and time" else "Set a due date, or choose a reminder time"
                            } else {
                                "Use a separate date and time for this reminder"
                            },
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.faint,
                        )
                    }
                    Switch(
                        checked = reminderMatchDue,
                        onCheckedChange = { reminderMatchDue = it },
                        colors = SwitchDefaults.colors(
                            checkedThumbColor = colors.onAccent,
                            checkedTrackColor = colors.accent,
                            uncheckedThumbColor = colors.faint,
                            uncheckedTrackColor = colors.field,
                            uncheckedBorderColor = colors.hairline,
                        ),
                    )
                }
                if (!reminderMatchDue) {
                    Spacer(modifier = Modifier.height(8.dp))
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(colors.field)
                            .clickable { showReminderSheet = true }
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                    ) {
                        Text(
                            text = reminderAt?.label()?.ifBlank { "Set reminder date & time" }
                                ?: "Set reminder date & time",
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (reminderAt == null) colors.faint else colors.ink,
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.height(12.dp))
            Label("Estimate")
            OutlinedTextField(
                value = estimate,
                onValueChange = { value -> estimate = value.filter(Char::isDigit).take(4) },
                placeholder = { Text("Minutes", color = colors.faint) },
                suffix = {
                    val minutes = estimate.toIntOrNull()
                    if (minutes != null && minutes > 0) {
                        Text("= ${formatEstimate(minutes)}", color = colors.accent)
                    }
                },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
                shape = FlowFieldShape,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = colors.accent,
                    unfocusedBorderColor = Color.Transparent,
                    focusedContainerColor = colors.field,
                    unfocusedContainerColor = colors.field,
                    focusedTextColor = colors.ink,
                    unfocusedTextColor = colors.ink,
                    cursorColor = colors.accent,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 6.dp),
            )

            Spacer(modifier = Modifier.height(16.dp))
            NotificationRulesEditor(
                due = due,
                defer = defer,
                planned = planned,
                estimateMin = estimate.toIntOrNull(),
                effectiveDue = effectiveDue,
                effectiveDefer = effectiveDefer,
                effectivePlanned = effectivePlanned,
                settings = settings,
                alerts = alerts,
                removedNotifications = removedNotifications,
                customNotifications = customNotifications,
                onAlertsChange = { alerts = it },
                onRemovedChange = { removedNotifications = it },
                onCustomChange = { customNotifications = it },
                weekStartsMonday = weekStartsMonday,
                defaultTimeMinutes = defaultTimeMinutes,
                modifier = Modifier.fillMaxWidth(),
            )

            if (tags.isNotEmpty()) {
                Spacer(modifier = Modifier.height(16.dp))
                Label("Tags")
                if (selectedTags.isNotEmpty()) {
                    SelectedTagChips(
                        tags = tags,
                        selected = selectedTags,
                        onRemove = { selectedTags = selectedTags - it },
                        modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                    )
                } else {
                    Text(
                        text = "No tags selected",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                }
                TagPickerButton(
                    label = if (selectedTags.isEmpty()) "Add tags" else "Change tags",
                    onClick = { showTagPicker = true },
                )
            }
            Spacer(modifier = Modifier.height(16.dp))
            Label("Boards")
            if (taskBoardNames.isNotEmpty()) {
                Text(
                    text = "On ${taskBoardNames.joinToString(", ")}",
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.faint,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }
            Surface(
                onClick = { showBoardPicker = true },
                enabled = boards.any { !it.archived },
                shape = RoundedCornerShape(14.dp),
                color = colors.card,
                contentColor = colors.ink,
                border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                tonalElevation = 0.dp,
                modifier = Modifier.fillMaxWidth().height(42.dp),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.ViewKanban,
                        contentDescription = null,
                        tint = if (boards.any { !it.archived }) colors.accent else colors.faint,
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = "Add to board",
                        style = MaterialTheme.typography.labelLarge,
                        color = if (boards.any { !it.archived }) colors.ink else colors.faint,
                    )
                }
            }
            }

            if (inspectorTab == "edit") {
                Spacer(modifier = Modifier.height(24.dp))
                dateError?.let { message ->
                    Text(
                        text = message,
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.danger,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                }
                Button(
                    onClick = {
                        val edit = TaskEdit(
                            title = title.trim(),
                            notes = notes,
                            project = project,
                            heading = heading?.takeIf { id -> headingOptions.any { it.id == id } },
                            due = due,
                            defer = defer,
                            planned = planned,
                            priority = priority,
                            flagged = flagged,
                            fullscreenReminder = fullscreenReminder,
                            reminderAt = reminderAt,
                            reminderMatchDue = reminderMatchDue,
                            estimateMin = estimate.toIntOrNull(),
                            tags = selectedTags,
                            repeat = repeat,
                            sequential = stepMode == StepMode.Sequential,
                            stepsOneOff = stepMode == StepMode.OneOff,
                            alerts = alerts,
                            removedNotifications = removedNotifications,
                            customNotifications = customNotifications,
                            contact = contact?.takeIf { it.phone.isNotBlank() },
                        )
                        val dueDate = due?.local()?.toLocalDate()
                        val deferDate = defer?.local()?.toLocalDate()
                        val currentRepeat = repeat as? JsonObject
                        val currentUnit = (currentRepeat?.get("unit") as? JsonPrimitive)?.content
                        val currentMode = (currentRepeat?.get("mode") as? JsonPrimitive)?.content
                            ?: "due_again"
                        repeatError = repeatClockMessage(currentUnit, currentMode, due, defer)
                        dateError = if (dueDate != null && deferDate != null && deferDate.isAfter(dueDate)) {
                            "Defer can't be after the due date"
                        } else {
                            null
                        }
                        if (dateError == null && repeatError == null) {
                            val repeats = task.repeat != null && edit.repeat != null
                            if (repeats && edit.priority != task.priority) {
                                pendingSave = edit
                            } else {
                                onSave(edit)
                            }
                        }
                    },
                    enabled = title.isNotBlank(),
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.onAccent,
                        disabledContainerColor = colors.field,
                        disabledContentColor = colors.faint,
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(50.dp),
                ) {
                    Text("Save")
                }
            }
        }
    }

    if (showBoardPicker) {
        BoardPickerSheet(
            boards = boards,
            onDismiss = { showBoardPicker = false },
            onPick = { picked ->
                showBoardPicker = false
                if (picked.columns.size <= 1) {
                    picked.columns.firstOrNull()?.let { onAddToBoard(picked.id, it.id) }
                } else {
                    boardPickColumns = picked
                }
            },
        )
    }
    boardPickColumns?.let { picked ->
        BoardColumnPickerSheet(
            title = "Add to “${picked.name}”",
            columns = picked.columns,
            onDismiss = { boardPickColumns = null },
            onPick = { column ->
                boardPickColumns = null
                onAddToBoard(picked.id, column.id)
            },
        )
    }

    if (confirmSeries) {
        AlertDialog(
            onDismissRequest = { confirmSeries = false },
            title = { Text("Delete the whole series?") },
            text = { Text("Every occurrence of “${task.title}” goes to Trash.") },
            confirmButton = {
                TextButton(onClick = { confirmSeries = false; onDeleteSeries() }) {
                    Text("Delete series", color = colors.danger)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmSeries = false }) { Text("Cancel") }
            },
            containerColor = colors.sheet,
        )
    }

    if (confirmOneOff) {
        AlertDialog(
            onDismissRequest = { confirmOneOff = false },
            title = { Text("Convert to one-off steps?") },
            text = {
                Text(
                    if (orderedSubtasks.size == 1) {
                        "1 subtask becomes a checklist step. Notes, dates, tags and priority are removed; the title and completion state stay."
                    } else {
                        "${orderedSubtasks.size} subtasks become checklist steps. Notes, dates, tags and priority are removed; titles and completion states stay."
                    },
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmOneOff = false
                        stepMode = StepMode.OneOff
                    },
                ) {
                    Text("Convert", color = colors.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmOneOff = false }) { Text("Cancel") }
            },
            containerColor = colors.sheet,
        )
    }

    if (showDueSheet) {
        DueDateSheet(
            title = when (datePickerTarget) {
                "defer" -> "Defer date"
                "planned" -> "Planned date"
                else -> "Due date"
            },
            initial = when (datePickerTarget) {
                "defer" -> defer
                "planned" -> planned
                else -> due
            },
            weekStartsMonday = weekStartsMonday,
            defaultTime = java.time.LocalTime.of(
                defaultTimeMinutes / 60,
                defaultTimeMinutes % 60,
            ),
            onDismiss = { showDueSheet = false },
            onSet = { value ->
                applyStamp(value)
                showDueSheet = false
            },
        )
    }

    if (showReminderSheet) {
        DueDateSheet(
            title = "Reminder time",
            initial = reminderAt,
            weekStartsMonday = weekStartsMonday,
            defaultTime = java.time.LocalTime.of(
                defaultTimeMinutes / 60,
                defaultTimeMinutes % 60,
            ),
            onDismiss = { showReminderSheet = false },
            onSet = { value ->
                reminderAt = value
                reminderMatchDue = false
                showReminderSheet = false
            },
        )
    }

    if (linkOpen) {
        AlertDialog(
            onDismissRequest = { linkOpen = false },
            title = { Text(if (renamingLink == null) "Add a link" else "Rename link") },
            text = {
                Column {
                    OutlinedTextField(
                        value = linkText,
                        onValueChange = { linkText = it },
                        placeholder = { Text("https://…", color = colors.faint) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                        shape = RoundedCornerShape(14.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = colors.accent,
                            unfocusedBorderColor = Color.Transparent,
                            focusedContainerColor = colors.field,
                            unfocusedContainerColor = colors.field,
                            focusedTextColor = colors.ink,
                            unfocusedTextColor = colors.ink,
                            cursorColor = colors.accent,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedTextField(
                        value = linkName,
                        onValueChange = { linkName = it },
                        placeholder = { Text("Name (optional)", color = colors.faint) },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = colors.accent,
                            unfocusedBorderColor = Color.Transparent,
                            focusedContainerColor = colors.field,
                            unfocusedContainerColor = colors.field,
                            focusedTextColor = colors.ink,
                            unfocusedTextColor = colors.ink,
                            cursorColor = colors.accent,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val url = linkText.trim()
                        if (url.startsWith("http://") || url.startsWith("https://")) {
                            val original = renamingLink
                            if (original == null) {
                                onAddLink(url, linkName)
                            } else {
                                onRenameLink(original, url, linkName)
                            }
                            linkOpen = false
                            linkText = ""
                            linkName = ""
                            renamingLink = null
                        }
                    },
                ) {
                    Text(if (renamingLink == null) "Add" else "Save", color = colors.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { linkOpen = false }) { Text("Cancel", color = colors.faint) }
            },
            containerColor = colors.sheet,
        )
    }

    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            title = { Text("Move to Trash?") },
            text = { Text("“${task.title}” goes to Trash and can be restored there.") },
            confirmButton = {
                TextButton(onClick = { confirmDelete = false; onDelete() }) {
                    Text("Move to Trash", color = colors.danger)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = false }) { Text("Cancel") }
            },
            containerColor = colors.sheet,
        )
    }

    val pending = pendingSave
    if (pending != null) {
        AlertDialog(
            onDismissRequest = { pendingSave = null },
            title = { Text("Apply to repeating tasks?") },
            text = {
                Text(
                    "“${task.title}” repeats. Apply this priority to just this occurrence, " +
                        "or to every occurrence in the series?",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingSave = null
                        onSave(pending.copy(priorityAll = true))
                    },
                ) {
                    Text("All repeats", color = colors.accent)
                }
            },
            dismissButton = {
                Row {
                    TextButton(onClick = { pendingSave = null }) { Text("Cancel") }
                    TextButton(
                        onClick = {
                            pendingSave = null
                            onSave(pending)
                        },
                    ) {
                        Text("This task", color = colors.accent)
                    }
                }
            },
            containerColor = colors.sheet,
        )
    }

    if (showProjectPicker) {
        ProjectPickerSheet(
            title = "Project",
            projects = projects,
            folders = folders,
            selectedId = project,
            onDismiss = { showProjectPicker = false },
            onPick = { id ->
                project = id
                heading = null
                showProjectPicker = false
            },
            clearLabel = "Inbox",
            onCreateProject = {
                showProjectPicker = false
                newProjectOpen = true
            },
        )
    }

    if (newProjectOpen) {
        NamePromptDialog(
            title = "New project",
            placeholder = "Project name",
            confirmLabel = "Create",
            onDismiss = { newProjectOpen = false },
        ) { name ->
            newProjectOpen = false
            pendingProjectName = name
            onCreateProject(name)
        }
    }

    if (showTagPicker) {
        TagPickerSheet(
            title = "Task tags",
            tags = tags,
            selected = selectedTags,
            onToggle = { id ->
                selectedTags = if (id in selectedTags) selectedTags - id else selectedTags + id
            },
            onDismiss = { showTagPicker = false },
            onNewTag = {
                showTagPicker = false
                newTagOpen = true
            },
        )
    }

    if (newTagOpen) {
        NamePromptDialog(
            title = "New tag",
            placeholder = "Tag name",
            confirmLabel = "Create",
            onDismiss = { newTagOpen = false },
        ) { name ->
            newTagOpen = false
            val cleaned = name.removePrefix("#").trim()
            pendingTagName = cleaned
            onCreateTag(cleaned)
        }
    }

    movingSubtask?.let { child ->
        val candidates = moveTargets
            .filter { it.id != child.id && it.id != task.id }
            .filter { it.title.contains(targetFilter.trim(), ignoreCase = true) }
            .sortedBy { it.title.lowercase() }
        AlertDialog(
            onDismissRequest = {
                movingSubtask = null
                targetFilter = ""
            },
            title = { Text("Move “${child.title}”") },
            text = {
                Column {
                    OutlinedTextField(
                        value = targetFilter,
                        onValueChange = { targetFilter = it },
                        placeholder = { Text("Find a task", color = colors.faint) },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = colors.accent,
                            unfocusedBorderColor = Color.Transparent,
                            focusedContainerColor = colors.field,
                            unfocusedContainerColor = colors.field,
                            focusedTextColor = colors.ink,
                            unfocusedTextColor = colors.ink,
                            cursorColor = colors.accent,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    if (candidates.isEmpty()) {
                        Text(
                            text = "No matching tasks.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.faint,
                            modifier = Modifier.padding(vertical = 10.dp),
                        )
                    } else {
                        LazyColumn(modifier = Modifier.heightIn(max = 340.dp)) {
                            items(candidates, key = { it.id }) { target ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(14.dp))
                                        .clickable {
                                            onMoveSubtask(child, target)
                                            movingSubtask = null
                                            targetFilter = ""
                                        }
                                        .padding(vertical = 11.dp, horizontal = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = target.title,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = colors.ink,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Icon(
                                        imageVector = Icons.Outlined.DriveFileMove,
                                        contentDescription = null,
                                        tint = colors.faint,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {},
            dismissButton = {
                TextButton(
                    onClick = {
                        movingSubtask = null
                        targetFilter = ""
                    },
                ) {
                    Text("Cancel", color = colors.faint)
                }
            },
            containerColor = colors.sheet,
        )
    }
}

@Composable
private fun NamePromptDialog(
    title: String,
    placeholder: String,
    confirmLabel: String,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    val colors = flow
    var value by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(
                value = value,
                onValueChange = { value = it },
                placeholder = { Text(placeholder, color = colors.faint) },
                singleLine = true,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = colors.accent,
                    unfocusedBorderColor = Color.Transparent,
                    focusedContainerColor = colors.field,
                    unfocusedContainerColor = colors.field,
                    focusedTextColor = colors.ink,
                    unfocusedTextColor = colors.ink,
                    cursorColor = colors.accent,
                ),
                modifier = Modifier.fillMaxWidth(),
            )
        },
        confirmButton = {
            TextButton(
                onClick = { onConfirm(value.trim()) },
                enabled = value.isNotBlank(),
            ) {
                Text(confirmLabel, color = colors.accent)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

@Composable
private fun Label(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.6.sp,
        color = flow.faint,
        modifier = modifier.padding(bottom = 8.dp),
    )
}

@Composable
private fun InspectorTabs(selected: String, onSelect: (String) -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.field)
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        listOf("info" to "Info", "edit" to "Edit").forEach { (key, label) ->
            val active = selected == key
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(13.dp))
                    .background(if (active) colors.accent else Color.Transparent)
                    .clickable { onSelect(key) }
                    .padding(vertical = 9.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = if (active) colors.onAccent else colors.faint,
                )
            }
        }
    }
}

@Composable
private fun TaskInfoTab(
    projectLabel: String?,
    headingTitle: String?,
    priority: String?,
    flagged: Boolean,
    due: StampDto?,
    defer: StampDto?,
    planned: StampDto?,
    repeatLabel: String?,
    estimateMin: Int?,
    fullscreenReminder: Boolean,
    reminderAt: StampDto?,
    reminderMatchDue: Boolean,
    tagNames: List<String>,
    boardNames: List<String> = emptyList(),
    attachments: List<String>,
    contact: dev.flowlist.android.data.TaskContactDto? = null,
    savedAttachments: Set<String>,
    notes: String,
    noteColors: Boolean,
    subtasks: List<Pair<String, Boolean>>,
    stepModeLabel: String,
    alertCount: Int,
    removedCount: Int,
    onOpenAttachment: (String) -> Unit,
    onPreviewAttachment: (String) -> Unit,
) {
    val colors = flow
    val rows = buildList {
        projectLabel?.let { add(Triple("Project", it, colors.ink)) }
        headingTitle?.let { add(Triple("Heading", it, colors.ink)) }
        priority?.let { value ->
            val (label, tone) = when (value) {
                "high" -> "High" to colors.danger
                "medium" -> "Medium" to colors.warning
                "low" -> "Low" to LowPriorityBlue
                else -> value.replaceFirstChar { it.uppercase() } to colors.ink
            }
            add(Triple("Priority", label, tone))
        }
        if (flagged) add(Triple("Flag", "Flagged", colors.warning))
        due?.let { stamp ->
            val tone = when {
                stamp.isOverdue() -> colors.danger
                stamp.isToday() -> colors.success
                else -> colors.ink
            }
            add(Triple("Due", stamp.label(), tone))
        }
        defer?.let { add(Triple("Defer", it.label(), colors.ink)) }
        planned?.let { add(Triple("Planned", it.label(), colors.ink)) }
        repeatLabel?.let { add(Triple("Repeat", it, colors.ink)) }
        estimateMin?.let { add(Triple("Estimate", formatEstimate(it), colors.ink)) }
        if (fullscreenReminder) {
            add(Triple("Full-screen reminder", "On", colors.ink))
        }
        if (!reminderMatchDue && reminderAt != null) {
            add(Triple("Reminder", reminderAt.label(), colors.ink))
        }
        if (tagNames.isNotEmpty()) {
            add(Triple("Tags", tagNames.joinToString(" ") { "#$it" }, colors.ink))
        }
        if (boardNames.isNotEmpty()) {
            add(Triple("Boards", boardNames.joinToString(", "), colors.ink))
        }
        if (alertCount > 0 || removedCount > 0) {
            val parts = buildList {
                if (alertCount > 0) add("$alertCount set")
                if (removedCount > 0) add("$removedCount hidden")
            }
            add(Triple("Notifications", parts.joinToString(" · "), colors.ink))
        }
    }
    val subtaskDone = subtasks.count { it.second }
    val hasContact = contact?.phone?.isNotBlank() == true
    val hasAnything = rows.isNotEmpty() || notes.isNotBlank() ||
        attachments.isNotEmpty() || subtasks.isNotEmpty() || hasContact
    if (!hasAnything) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = "No details set yet",
                style = MaterialTheme.typography.titleMedium,
                color = colors.ink,
            )
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Open Edit to set a project, dates, priority, tags and more.",
                style = MaterialTheme.typography.bodyMedium,
                color = colors.faint,
                textAlign = TextAlign.Center,
            )
        }
        return
    }
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (hasContact) {
            ContactCallCard(contact = contact)
        }
        if (rows.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .border(1.dp, colors.hairline.copy(alpha = 0.6f), RoundedCornerShape(18.dp)),
            ) {
                rows.forEachIndexed { index, (label, value, tone) ->
                    if (index > 0) {
                        HorizontalDivider(color = colors.hairline.copy(alpha = 0.5f))
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 11.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.faint,
                            modifier = Modifier.width(112.dp),
                        )
                        Text(
                            text = value,
                            style = MaterialTheme.typography.bodyMedium.copy(
                                fontWeight = FontWeight.Medium,
                            ),
                            color = tone,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
        if (subtasks.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .border(1.dp, colors.hairline.copy(alpha = 0.6f), RoundedCornerShape(18.dp))
                    .padding(horizontal = 14.dp, vertical = 11.dp),
                verticalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = "Subtasks",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = "$subtaskDone/${subtasks.size} done · $stepModeLabel",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.ink,
                    )
                }
                subtasks.forEach { (title, done) ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(15.dp)
                                .clip(CircleShape)
                                .border(
                                    1.5.dp,
                                    if (done) colors.success else colors.faint.copy(alpha = 0.6f),
                                    CircleShape,
                                )
                                .background(if (done) colors.success else Color.Transparent),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (done) {
                                Icon(
                                    imageVector = Icons.Rounded.Check,
                                    contentDescription = "Completed",
                                    tint = colors.onAccent,
                                    modifier = Modifier.size(10.dp),
                                )
                            }
                        }
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = title,
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (done) colors.faint else colors.ink,
                            textDecoration = if (done) {
                                androidx.compose.ui.text.style.TextDecoration.LineThrough
                            } else {
                                null
                            },
                            maxLines = 2,
                            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
        if (notes.isNotBlank()) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Notes",
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    color = colors.faint,
                )
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(colors.field)
                        .border(1.dp, colors.hairline.copy(alpha = 0.6f), RoundedCornerShape(18.dp))
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                ) {
                    RichNotes(
                        notes = notes,
                        color = colors.ink,
                        baseSize = 15.sp,
                        baseLineHeight = 22.sp,
                        colored = noteColors,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        if (attachments.isNotEmpty()) {
            AttachmentSection(
                attachments = attachments,
                savedAttachments = savedAttachments,
                showSaveState = true,
                onOpen = { path ->
                    if (canPreviewAttachment(path)) {
                        onPreviewAttachment(path)
                    } else {
                        onOpenAttachment(path)
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun EditRow(
    label: String,
    value: String,
    valueColor: androidx.compose.ui.graphics.Color,
    clearable: Boolean,
    onClick: () -> Unit,
    onClear: (() -> Unit)? = null,
    trailing: @Composable (() -> Unit)? = null,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 3.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(colors.field)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
            modifier = Modifier.width(76.dp),
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
            color = valueColor,
            modifier = Modifier.weight(1f),
            maxLines = 1,
        )
        if (onClear != null && clearable) {
            IconButton(onClick = onClear, modifier = Modifier.size(28.dp)) {
                Icon(
                    Icons.Rounded.Close,
                    contentDescription = "Clear",
                    tint = colors.faint,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
        trailing?.invoke()
    }
}

@Composable
private fun PriorityPill(
    text: String,
    selected: Boolean,
    tone: androidx.compose.ui.graphics.Color,
    onClick: () -> Unit,
) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) tone.copy(alpha = 0.16f) else colors.card)
            .border(
                1.dp,
                if (selected) tone.copy(alpha = 0.45f) else colors.hairline.copy(alpha = 0.8f),
                CircleShape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            color = if (selected) tone else colors.ink,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun borderlessColors() = OutlinedTextFieldDefaults.colors(
    focusedBorderColor = androidx.compose.ui.graphics.Color.Transparent,
    unfocusedBorderColor = androidx.compose.ui.graphics.Color.Transparent,
    focusedContainerColor = flow.sheet,
    unfocusedContainerColor = flow.sheet,
    cursorColor = flow.accent,
    focusedTextColor = flow.ink,
    unfocusedTextColor = flow.ink,
)


@Composable
private fun SiteFavicon(path: String, tint: Color) {
    var bitmap by remember(path) { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
    LaunchedEffect(path) {
        bitmap = FaviconLoader.load(path)?.asImageBitmap()
    }
    val image = bitmap
    if (image != null) {
        Image(
            bitmap = image,
            contentDescription = null,
            modifier = Modifier
                .size(17.dp)
                .clip(RoundedCornerShape(4.dp)),
        )
    } else {
        Icon(
            imageVector = Icons.Rounded.Link,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(17.dp),
        )
    }
}
