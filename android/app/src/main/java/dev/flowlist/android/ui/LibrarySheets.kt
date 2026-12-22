package dev.flowlist.android.ui

import androidx.compose.material3.Surface
import androidx.compose.foundation.shape.CircleShape
import android.location.Geocoder
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.material.icons.rounded.Place
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import android.content.Context
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.ui.platform.LocalFocusManager
import android.Manifest
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.label
import dev.flowlist.android.notify.DeviceLocation
import kotlinx.coroutines.launch
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import dev.flowlist.android.data.linkWithName
import dev.flowlist.android.data.attachmentDisplayName
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material.icons.outlined.AttachFile
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.TaskAlertDto

data class ProjectEditorTarget(val project: ProjectDto?, val folder: String? = null)

data class FolderEditorTarget(val folder: FolderDto? = null, val parent: String? = null)

data class TagEditorTarget(val tag: TagDto? = null, val parent: String? = null)

fun folderFamily(folderId: String, folders: List<FolderDto>): Set<String> {
    val ids = mutableSetOf(folderId)
    var changed = true
    while (changed) {
        changed = false
        folders.forEach { folder ->
            if (folder.parent in ids && ids.add(folder.id)) changed = true
        }
    }
    return ids
}

fun tagFamily(tagId: String, tags: List<TagDto>): Set<String> {
    val ids = mutableSetOf(tagId)
    var changed = true
    while (changed) {
        changed = false
        tags.forEach { tag ->
            if (tag.parent in ids && ids.add(tag.id)) changed = true
        }
    }
    return ids
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ProjectEditorSheet(
    target: ProjectEditorTarget,
    folders: List<FolderDto>,
    tags: List<TagDto>,
    settings: SettingsDto = SettingsDto(),
    weekStartsMonday: Boolean = true,
    defaultTimeMinutes: Int = 9 * 60,
    noteTextSize: Int = 15,
    noteColors: Boolean = true,
    onNoteTextSizeChange: ((Int) -> Unit)? = null,
    onUploadAttachment: suspend (Uri) -> String?,
    defaultReviewDays: Int = 7,
    onDismiss: () -> Unit,
    onSave: (
        name: String,
        folder: String?,
        status: String,
        kind: String,
        notes: String,
        reviewDays: Int,
        icon: String,
        fullscreenReminder: Boolean,
        completeWithLastAction: Boolean,
        archived: Boolean,
        due: StampDto?,
        defer: StampDto?,
        planned: StampDto?,
        tags: Set<String>,
        attachments: List<String>,
        alerts: List<TaskAlertDto>,
        removedNotifications: Set<String>,
        customNotifications: List<StampDto>,
    ) -> Unit,
    onDelete: (() -> Unit)?,
) {
    val colors = flow
    val switchColors = SwitchDefaults.colors(
        checkedThumbColor = colors.onAccent,
        checkedTrackColor = colors.accent,
        uncheckedThumbColor = colors.faint,
        uncheckedTrackColor = colors.field,
        uncheckedBorderColor = colors.hairline,
    )
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val project = target.project
    var name by remember(project?.id) { mutableStateOf(project?.name.orEmpty()) }
    var folder by remember(project?.id, target.folder) {
        mutableStateOf(project?.folder ?: target.folder)
    }
    var status by remember(project?.id) { mutableStateOf(project?.status ?: "active") }
    var kind by remember(project?.id) { mutableStateOf(project?.kind ?: "parallel") }
    var iconSlug by remember(project?.id) { mutableStateOf(project?.icon ?: "project") }
    var notes by remember(project?.id) { mutableStateOf(project?.notes.orEmpty()) }
    var noteEditing by remember(project?.id) { mutableStateOf(false) }
    var reviewDays by remember(project?.id) {
        mutableStateOf((project?.reviewIntervalDays ?: defaultReviewDays).toString())
    }
    var fullscreenReminder by remember(project?.id) {
        mutableStateOf(project?.fullscreenReminder ?: false)
    }
    var completeWithLastAction by remember(project?.id) {
        mutableStateOf(project?.completeWithLastAction ?: false)
    }
    var archived by remember(project?.id) { mutableStateOf(project?.archived ?: false) }
    var due by remember(project?.id) { mutableStateOf(project?.due) }
    var defer by remember(project?.id) { mutableStateOf(project?.defer) }
    var planned by remember(project?.id) { mutableStateOf(project?.planned) }
    var alerts by remember(project?.id) { mutableStateOf(project?.alerts.orEmpty()) }
    var removedNotifications by remember(project?.id) {
        mutableStateOf(project?.removedNotifications.orEmpty())
    }
    var customNotifications by remember(project?.id) {
        mutableStateOf(project?.customNotifications.orEmpty())
    }
    var selectedTags by remember(project?.id) {
        mutableStateOf(project?.tags?.toSet().orEmpty())
    }
    var iconPickerOpen by remember { mutableStateOf(false) }
    var showTagPicker by remember { mutableStateOf(false) }
    var dateTarget by remember { mutableStateOf("due") }
    var showDateSheet by remember { mutableStateOf(false) }
    var dateError by remember { mutableStateOf<String?>(null) }
    var attachments by remember(project?.id) {
        mutableStateOf(project?.attachments.orEmpty())
    }
    var linkOpen by remember { mutableStateOf(false) }
    var linkText by remember { mutableStateOf("") }
    var linkName by remember { mutableStateOf("") }
    var attachmentError by remember { mutableStateOf<String?>(null) }
    var moreActions by remember { mutableStateOf(false) }
    val attachmentScope = rememberCoroutineScope()
    val filePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            attachmentScope.launch {
                val path = onUploadAttachment(uri)
                if (path == null) {
                    attachmentError = "Couldn't upload that file"
                } else {
                    attachments = attachments + path
                    attachmentError = null
                }
            }
        }
    }
    val sortedFolders = remember(folders) { folders.sortedBy { it.name.lowercase() } }
    val canSave = name.isNotBlank()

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
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 30.dp),
        ) {
            SheetTitle(
                title = if (project == null) "New project" else "Edit project",
                onDismiss = onDismiss,
            )
            Spacer(modifier = Modifier.height(6.dp))
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                placeholder = { Text("Project name", color = colors.faint) },
                singleLine = true,
                colors = libraryFieldColors(),
                modifier = Modifier.fillMaxWidth(),
            )

            Spacer(modifier = Modifier.height(8.dp))
            FlowDropdownField(
                label = "Folder",
                value = folder?.let { id ->
                    sortedFolders.firstOrNull { it.id == id }?.name
                } ?: "No folder",
                options = buildList {
                    add(
                        FlowDropdownOption(label = "No folder", selected = folder == null) {
                            folder = null
                        },
                    )
                    sortedFolders.forEach { item ->
                        add(
                            FlowDropdownOption(
                                label = item.name,
                                selected = folder == item.id,
                            ) {
                                folder = item.id
                            },
                        )
                    }
                },
            )
            FlowDropdownField(
                label = "Type",
                value = when (kind) {
                    "sequential" -> "Sequential"
                    "single_actions" -> "Single action"
                    else -> "Parallel"
                },
                options = listOf(
                    FlowDropdownOption(label = "Parallel", selected = kind == "parallel") {
                        kind = "parallel"
                    },
                    FlowDropdownOption(label = "Sequential", selected = kind == "sequential") {
                        kind = "sequential"
                    },
                    FlowDropdownOption(label = "Single action", selected = kind == "single_actions") {
                        kind = "single_actions"
                    },
                ),
            )
            if (project != null) {
                FlowDropdownField(
                    label = "Status",
                    value = when (status) {
                        "on_hold" -> "On Hold"
                        "done" -> "Done"
                        "dropped" -> "Dropped"
                        else -> "Active"
                    },
                    options = listOf(
                        FlowDropdownOption(label = "Active", selected = status == "active") {
                            status = "active"
                        },
                        FlowDropdownOption(label = "On Hold", selected = status == "on_hold") {
                            status = "on_hold"
                        },
                        FlowDropdownOption(label = "Done", selected = status == "done") {
                            status = "done"
                        },
                        FlowDropdownOption(label = "Dropped", selected = status == "dropped") {
                            status = "dropped"
                        },
                    ),
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 3.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(colors.field)
                    .clickable { iconPickerOpen = !iconPickerOpen }
                    .padding(horizontal = 12.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Icon",
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.faint,
                    modifier = Modifier.width(78.dp),
                )
                Icon(
                    imageVector = projectIcon(iconSlug),
                    contentDescription = "Current icon",
                    tint = colors.accent,
                    modifier = Modifier.size(20.dp),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = projectIconChoices.firstOrNull { it.first == iconSlug }?.second
                        ?: "Project",
                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                Icon(
                    imageVector = if (iconPickerOpen) {
                        Icons.Rounded.ExpandLess
                    } else {
                        Icons.Rounded.ExpandMore
                    },
                    contentDescription = if (iconPickerOpen) "Hide icons" else "Change icon",
                    tint = colors.faint,
                    modifier = Modifier.size(18.dp),
                )
            }
            if (iconPickerOpen) {
                Spacer(modifier = Modifier.height(4.dp))
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    projectIconChoices.forEach { (slug, label) ->
                        val chosen = iconSlug == slug
                        Box(
                            modifier = Modifier
                                .size(40.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(if (chosen) colors.accent.copy(alpha = 0.14f) else colors.field)
                                .border(
                                    1.dp,
                                    if (chosen) colors.accent.copy(alpha = 0.45f) else colors.hairline.copy(alpha = 0.7f),
                                    RoundedCornerShape(14.dp),
                                )
                                .clickable {
                                    iconSlug = slug
                                    iconPickerOpen = false
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = projectIcon(slug),
                                contentDescription = label,
                                tint = if (chosen) colors.accent else colors.faint,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(4.dp))
            }

            NoteEditor(
                value = notes,
                onValueChange = { notes = it },
                editing = noteEditing,
                onEditingChange = { noteEditing = it },
                placeholder = "Anything worth keeping…",
                textSize = noteTextSize,
                onTextSizeChange = onNoteTextSizeChange,
                colored = noteColors,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 18.dp),
            )

            LibraryLabel("Review every")
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = reviewDays,
                    onValueChange = { value ->
                        reviewDays = value.filter { it.isDigit() }.take(3)
                    },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    colors = libraryFieldColors(),
                    modifier = Modifier.width(110.dp),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text("days", style = MaterialTheme.typography.bodyMedium, color = colors.faint)
            }

            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    LibraryLabel("Dates")
                    ProjectDateRow(
                        label = "Due",
                        value = due?.label() ?: "No date",
                        onClear = { due = null; dateError = null },
                        onClick = { dateTarget = "due"; showDateSheet = true },
                    )
                    ProjectDateRow(
                        label = "Defer",
                        value = defer?.label() ?: "No date",
                        onClear = { defer = null; dateError = null },
                        onClick = { dateTarget = "defer"; showDateSheet = true },
                    )
                    ProjectDateRow(
                        label = "Planned",
                        value = planned?.label() ?: "No date",
                        onClear = { planned = null; dateError = null },
                        onClick = { dateTarget = "planned"; showDateSheet = true },
                    )
                    NotificationRulesEditor(
                        due = due,
                        defer = defer,
                        planned = planned,
                        estimateMin = null,
                        settings = settings,
                        alerts = alerts,
                        removedNotifications = removedNotifications,
                        customNotifications = customNotifications,
                        onAlertsChange = { alerts = it },
                        onRemovedChange = { removedNotifications = it },
                        onCustomChange = { customNotifications = it },
                        weekStartsMonday = weekStartsMonday,
                        defaultTimeMinutes = defaultTimeMinutes,
                        modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
                    )
                    LibraryLabel("Tags")
                    if (selectedTags.isNotEmpty()) {
                        SelectedTagChips(
                            tags = tags,
                            selected = selectedTags,
                            onRemove = { selectedTags = selectedTags - it },
                            modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                        )
                    } else {
                        Text(
                            text = if (tags.isEmpty()) "No tags yet" else "No tags selected",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.faint,
                            modifier = Modifier.padding(bottom = 8.dp),
                        )
                    }
                    TagPickerButton(
                        label = if (selectedTags.isEmpty()) "Add tags" else "Change tags",
                        onClick = { showTagPicker = true },
                    )
                    LibraryLabel("Attachments")
                    attachments.forEach { path ->
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            val isLink = path.startsWith("http://") || path.startsWith("https://")
                            Icon(
                                imageVector = if (isLink) Icons.Outlined.Link else Icons.Outlined.AttachFile,
                                contentDescription = null,
                                tint = colors.faint,
                                modifier = Modifier.size(17.dp),
                            )
                            Spacer(modifier = Modifier.width(10.dp))
                            Text(
                                text = attachmentDisplayName(path),
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.ink,
                                maxLines = 1,
                                modifier = Modifier.weight(1f),
                            )
                            IconButton(
                                onClick = { attachments = attachments - path },
                                modifier = Modifier.size(30.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Close,
                                    contentDescription = "Remove attachment",
                                    tint = colors.faint,
                                    modifier = Modifier.size(15.dp),
                                )
                            }
                        }
                    }
                    if (attachmentError != null) {
                        Text(
                            text = attachmentError!!,
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.danger,
                        )
                    }
                    FlowMenuRow(
                        text = "Add attachment",
                        options = listOf(
                            FlowDropdownOption(label = "Choose file") {
                                filePicker.launch(arrayOf("*/*"))
                            },
                            FlowDropdownOption(label = "Add link") {
                                linkText = ""
                                linkName = ""
                                linkOpen = true
                            },
                        ),
                        modifier = Modifier.padding(top = 4.dp),
                    )
                    LibraryLabel("Completion")
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Complete with last action",
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.ink,
                            )
                            Text(
                                text = "Mark the project done when its last task is ticked.",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.faint,
                            )
                        }
                        Switch(
                            checked = completeWithLastAction,
                            onCheckedChange = { completeWithLastAction = it },
                            colors = switchColors,
                        )
                    }
                    if (project != null) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "Archived",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = colors.ink,
                                )
                                Text(
                                    text = "Hide from Browse and show in Archive.",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.faint,
                                )
                            }
                            Switch(
                                checked = archived,
                                onCheckedChange = { archived = it },
                                colors = switchColors,
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            LibraryLabel("Full-screen reminder")
                            Text(
                                text = "Take over the screen when a task in this project is due.",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.faint,
                            )
                        }
                        Switch(
                            checked = fullscreenReminder,
                            onCheckedChange = { fullscreenReminder = it },
                            colors = switchColors,
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.height(20.dp))
            if (dateError != null) {
                Text(
                    text = dateError!!,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.danger,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Button(
                    onClick = {
                        val dueDate = due?.local()?.toLocalDate()
                        val deferDate = defer?.local()?.toLocalDate()
                        dateError = if (
                            dueDate != null && deferDate != null && deferDate.isAfter(dueDate)
                        ) {
                            "Defer can't be after the due date"
                        } else {
                            null
                        }
                        if (dateError == null) {
                            onSave(
                                name.trim(),
                                folder,
                                status,
                                kind,
                                notes.trim(),
                                reviewDays.toIntOrNull()?.coerceIn(1, 365) ?: defaultReviewDays,
                                iconSlug,
                                fullscreenReminder,
                                completeWithLastAction,
                                archived,
                                due,
                                defer,
                                planned,
                                selectedTags,
                                attachments,
                                alerts,
                                removedNotifications,
                                customNotifications,
                            )
                        }
                    },
                    enabled = canSave,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.onAccent,
                        disabledContainerColor = colors.field,
                        disabledContentColor = colors.faint,
                    ),
                    modifier = Modifier
                        .weight(1f)
                        .height(50.dp),
                ) {
                    Text(if (project == null) "Create" else "Save")
                }
                if (onDelete != null) {
                    Spacer(modifier = Modifier.width(10.dp))
                    Box {
                        Surface(
                            onClick = { moreActions = true },
                            modifier = Modifier.size(50.dp),
                            shape = CircleShape,
                            color = colors.field,
                            contentColor = colors.ink,
                            border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.7f)),
                            tonalElevation = 0.dp,
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    imageVector = Icons.Rounded.MoreVert,
                                    contentDescription = "More actions",
                                    tint = colors.ink,
                                    modifier = Modifier.size(22.dp),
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
                                text = { Text("Delete project", color = colors.danger) },
                                onClick = {
                                    moreActions = false
                                    onDelete()
                                },
                            )
                        }
                    }
                }
            }
        }
    }
    if (showTagPicker) {
        TagPickerSheet(
            title = "Project tags",
            tags = tags,
            selected = selectedTags,
            onToggle = { id ->
                selectedTags = if (id in selectedTags) selectedTags - id else selectedTags + id
            },
            onDismiss = { showTagPicker = false },
        )
    }
    if (showDateSheet) {
        DueDateSheet(
            title = when (dateTarget) {
                "defer" -> "Defer date"
                "planned" -> "Planned date"
                else -> "Due date"
            },
            initial = when (dateTarget) {
                "defer" -> defer
                "planned" -> planned
                else -> due
            },
            onDismiss = { showDateSheet = false },
            onSet = { value ->
                when (dateTarget) {
                    "defer" -> defer = value
                    "planned" -> planned = value
                    else -> due = value
                }
                dateError = null
                showDateSheet = false
            },
        )
    }
    if (linkOpen) {
        AlertDialog(
            onDismissRequest = { linkOpen = false },
            title = { Text("Add a link") },
            text = {
                Column {
                    OutlinedTextField(
                        value = linkText,
                        onValueChange = { linkText = it },
                        label = { Text("URL") },
                        singleLine = true,
                        colors = libraryFieldColors(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedTextField(
                        value = linkName,
                        onValueChange = { linkName = it },
                        label = { Text("Name (optional)") },
                        singleLine = true,
                        colors = libraryFieldColors(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val url = linkText.trim()
                        if (url.isNotEmpty()) {
                            attachments = attachments + linkWithName(url, linkName.trim())
                            linkOpen = false
                        }
                    },
                ) {
                    Text("Add")
                }
            },
            dismissButton = {
                TextButton(onClick = { linkOpen = false }) {
                    Text("Cancel")
                }
            },
        )
    }
}

@Composable
private fun ProjectDateRow(
    label: String,
    value: String,
    onClear: () -> Unit,
    onClick: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 3.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(colors.field)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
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
            color = if (value == "No date") colors.faint else colors.ink,
            modifier = Modifier.weight(1f),
        )
        IconButton(onClick = onClear, modifier = Modifier.size(32.dp)) {
            Icon(
                imageVector = Icons.Rounded.Close,
                contentDescription = "Clear $label",
                tint = colors.faint,
                modifier = Modifier.size(16.dp),
            )
        }
    }
}

@Composable
fun FolderEditorDialog(
    target: FolderEditorTarget,
    folders: List<FolderDto>,
    onDismiss: () -> Unit,
    onSave: (name: String, parent: String?, fullscreenReminder: Boolean) -> Unit,
    onDelete: (() -> Unit)?,
) {
    val colors = flow
    val folder = target.folder
    var name by remember(folder?.id) { mutableStateOf(folder?.name.orEmpty()) }
    var parent by remember(folder?.id, target.parent) {
        mutableStateOf(folder?.parent ?: target.parent)
    }
    var fullscreenReminder by remember(folder?.id) {
        mutableStateOf(folder?.fullscreenReminder ?: false)
    }
    val blocked = folder?.let { folderFamily(it.id, folders) }.orEmpty()
    val options = remember(folders, blocked) {
        folders.filterNot { it.id in blocked }.sortedBy { it.name.lowercase() }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (folder == null) "New folder" else "Edit folder") },
        text = {
            Column(
                modifier = Modifier
                    .heightIn(max = 460.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    placeholder = { Text("Folder name", color = colors.faint) },
                    singleLine = true,
                    colors = libraryFieldColors(),
                    modifier = Modifier.fillMaxWidth(),
                )
                LibraryLabel("Inside")
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    LibraryPill("No parent", parent == null) { parent = null }
                    options.forEach { item ->
                        LibraryPill(item.name, parent == item.id) { parent = item.id }
                    }
                }
                if (folder == null) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            LibraryLabel("Full-screen reminder")
                            Text(
                                text = "Take over the screen when a task in this folder is due.",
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
                }
                if (onDelete != null) {
                    TextButton(onClick = onDelete, modifier = Modifier.padding(top = 10.dp)) {
                        Text("Delete folder", color = colors.danger)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = { onSave(name.trim(), parent, fullscreenReminder) },
                enabled = name.isNotBlank(),
            ) {
                Text(if (folder == null) "Create" else "Save", color = colors.accent)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

@Composable
fun TagEditorDialog(
    target: TagEditorTarget,
    tags: List<TagDto>,
    isHome: Boolean = false,
    onHomeChange: ((Boolean) -> Unit)? = null,
    onDismiss: () -> Unit,
    onSave: (name: String, parent: String?, location: GeoDto?, status: String) -> Unit,
    onDelete: (() -> Unit)?,
) {
    val colors = flow
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val tag = target.tag
    var name by remember(tag?.id) { mutableStateOf(tag?.name.orEmpty()) }
    var parent by remember(tag?.id, target.parent) { mutableStateOf(tag?.parent ?: target.parent) }
    val focusManager = LocalFocusManager.current
    var status by remember(tag?.id) { mutableStateOf(tag?.status ?: "available") }
    var selected by remember(tag?.id) { mutableStateOf(tag?.location) }
    var selectedLabel by remember(tag?.id) { mutableStateOf<String?>(null) }
    var placeQuery by remember(tag?.id) { mutableStateOf("") }
    var suggestions by remember(tag?.id) { mutableStateOf<List<PlaceSuggestion>>(emptyList()) }
    var searching by remember(tag?.id) { mutableStateOf(false) }
    var searched by remember(tag?.id) { mutableStateOf(false) }
    val findPlace = {
        val query = placeQuery.trim()
        if (query.isNotEmpty()) {
            searching = true
            searched = true
            suggestions = emptyList()
            scope.launch {
                suggestions = geocodePlaces(context, query)
                searching = false
            }
        }
    }
    val locationPermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        if (grants.values.any { it }) {
            scope.launch {
                DeviceLocation.current(context)?.let { fix ->
                    selected = fix
                    selectedLabel = "Current location"
                }
            }
        }
    }
    val blocked = tag?.let { tagFamily(it.id, tags) }.orEmpty()
    val options = remember(tags, blocked) {
        tags.filterNot { it.id in blocked }.sortedBy { it.name.lowercase() }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (tag == null) "New tag" else "Edit tag") },
        text = {
            Column(
                modifier = Modifier
                    .heightIn(max = 460.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    placeholder = { Text("Tag name", color = colors.faint) },
                    singleLine = true,
                    colors = libraryFieldColors(),
                    modifier = Modifier.fillMaxWidth(),
                )
                LibraryLabel("Status")
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf(
                        "available" to "Available",
                        "blocked" to "Blocked",
                        "on_hold" to "On Hold",
                    ).forEach { (key, label) ->
                        LibraryPill(label, status == key) { status = key }
                    }
                }
                if (status != "available") {
                    Text(
                        text = "Tasks with this tag or a child tag show as blocked until the status returns to Available.",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }

                TagSingleSelectField(
                    label = "Inside",
                    tags = options,
                    selectedId = parent,
                    anyLabel = "No parent",
                    onSelect = { parent = it },
                    modifier = Modifier.fillMaxWidth().padding(top = 14.dp),
                )
                LibraryLabel("Geotag")
                OutlinedTextField(
                    value = placeQuery,
                    onValueChange = { placeQuery = it },
                    placeholder = { Text("Search a town or address", color = colors.faint) },
                    singleLine = true,
                    leadingIcon = {
                        Icon(
                            imageVector = Icons.Rounded.Search,
                            contentDescription = null,
                            tint = colors.faint,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                    trailingIcon = {
                        if (placeQuery.isNotEmpty()) {
                            IconButton(onClick = { placeQuery = "" }) {
                                Icon(
                                    imageVector = Icons.Rounded.Close,
                                    contentDescription = "Clear search",
                                    tint = colors.faint,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    },
                    colors = libraryFieldColors(),
                    keyboardOptions = KeyboardOptions(
                        imeAction = androidx.compose.ui.text.input.ImeAction.Search,
                    ),
                    keyboardActions = androidx.compose.foundation.text.KeyboardActions(
                        onSearch = { findPlace() },
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                if (searching) {
                    Row(
                        modifier = Modifier.padding(top = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(14.dp),
                            strokeWidth = 2.dp,
                            color = colors.accent,
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "Searching…",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.faint,
                        )
                    }
                }
                if (searched && placeQuery.isNotBlank() && !searching && suggestions.isEmpty()) {
                    Text(
                        text = "No places found. Try a nearby town or a full address.",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
                if (suggestions.isNotEmpty()) {
                    Column(
                        modifier = Modifier
                            .padding(top = 6.dp)
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.field),
                    ) {
                        suggestions.forEachIndexed { index, place ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        selected = GeoDto(place.lat, place.lon)
                                        selectedLabel = place.name
                                        placeQuery = ""
                                        suggestions = emptyList()
                                        searched = false
                                        focusManager.clearFocus()
                                    }
                                    .padding(horizontal = 12.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Place,
                                    contentDescription = null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(modifier = Modifier.width(10.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = place.name,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = colors.ink,
                                        maxLines = 2,
                                        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "%.5f, %.5f".format(place.lat, place.lon),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.faint,
                                    )
                                }
                            }
                            if (index != suggestions.lastIndex) {
                                Hairline(Modifier.padding(start = 38.dp))
                            }
                        }
                    }
                }
                if (selected != null) {
                    Row(
                        modifier = Modifier
                            .padding(top = 8.dp)
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.field)
                            .padding(start = 12.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Place,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(18.dp),
                        )
                        Spacer(modifier = Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = selectedLabel ?: "Pinned location",
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.ink,
                                maxLines = 2,
                                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "%.5f, %.5f".format(selected!!.lat, selected!!.lon),
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.faint,
                            )
                        }
                        TextButton(onClick = {
                            val label = Uri.encode(name.ifBlank { "Tag" })
                            runCatching {
                                context.startActivity(
                                    Intent(
                                        Intent.ACTION_VIEW,
                                        Uri.parse(
                                            "geo:${selected!!.lat},${selected!!.lon}?q=${selected!!.lat},${selected!!.lon}($label)",
                                        ),
                                    ),
                                )
                            }
                        }) {
                            Text("Maps", color = colors.accent)
                        }
                        IconButton(onClick = {
                            selected = null
                            selectedLabel = null
                        }) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "Clear geotag",
                                tint = colors.faint,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
                TextButton(
                    onClick = {
                        locationPermission.launch(
                            arrayOf(
                                Manifest.permission.ACCESS_FINE_LOCATION,
                                Manifest.permission.ACCESS_COARSE_LOCATION,
                            ),
                        )
                    },
                    modifier = Modifier.padding(top = 2.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.MyLocation,
                        contentDescription = null,
                        tint = colors.accent,
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Use my location", color = colors.accent)
                }
                if (tag != null && onHomeChange != null) {
                    TextButton(
                        onClick = { onHomeChange(!isHome) },
                        modifier = Modifier.padding(top = 2.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Home,
                            contentDescription = null,
                            tint = if (isHome) colors.accent else colors.faint,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = if (isHome) "Home tag · tap to clear" else "Use as home tag",
                            color = colors.accent,
                        )
                    }
                }
                if (onDelete != null) {
                    TextButton(onClick = onDelete, modifier = Modifier.padding(top = 10.dp)) {
                        Text("Delete tag", color = colors.danger)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = { onSave(name.trim().removePrefix("#"), parent, selected, status) },
                enabled = name.isNotBlank(),
            ) {
                Text(if (tag == null) "Create" else "Save", color = colors.accent)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

@Composable
fun ConfirmDialog(
    title: String,
    body: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = flow
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(body) },
        confirmButton = {
            TextButton(onClick = onConfirm) { Text(confirmLabel, color = colors.danger) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

@Composable
private fun SheetTitle(title: String, onDismiss: () -> Unit) {
    val colors = flow
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = title,
            style = MaterialTheme.typography.headlineSmall,
            color = colors.ink,
            modifier = Modifier.weight(1f),
        )
        Surface(
            onClick = onDismiss,
            modifier = Modifier.size(40.dp),
            shape = CircleShape,
            color = colors.card,
            contentColor = colors.ink,
        ) {
            Box(contentAlignment = Alignment.Center) {
                Icon(Icons.Rounded.Close, contentDescription = "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
            }
        }
    }
}

@Composable
private fun LibraryLabel(text: String) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.6.sp,
        color = flow.faint,
        modifier = Modifier.padding(top = 18.dp, bottom = 8.dp),
    )
}

@Composable
private fun LibraryPill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = flow
    Box(
        modifier = Modifier
            .heightIn(min = 38.dp)
            .clip(CircleShape)
            .background(if (selected) colors.accent else colors.card)
            .border(
                1.dp,
                if (selected) Color.Transparent else colors.hairline.copy(alpha = 0.8f),
                CircleShape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = if (selected) colors.onAccent else colors.ink,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun libraryFieldColors() = androidx.compose.material3.OutlinedTextFieldDefaults.colors(
    focusedBorderColor = flow.accent,
    unfocusedBorderColor = Color.Transparent,
    disabledBorderColor = Color.Transparent,
    focusedContainerColor = flow.field,
    unfocusedContainerColor = flow.field,
    disabledContainerColor = flow.field,
    cursorColor = flow.accent,
    focusedTextColor = flow.ink,
    unfocusedTextColor = flow.ink,
    focusedPlaceholderColor = flow.faint,
    unfocusedPlaceholderColor = flow.faint,
)

internal data class PlaceSuggestion(
    val name: String,
    val lat: Double,
    val lon: Double,
    val countryCode: String? = null,
    val countryName: String? = null,
)

/** Country metadata for a coordinate, used to keep All places in one country. */
internal data class PlaceInfo(val countryCode: String?, val countryName: String?)

internal suspend fun geocodePlaces(context: Context, query: String): List<PlaceSuggestion> =
    withContext(Dispatchers.IO) {
        if (!Geocoder.isPresent()) return@withContext emptyList()
        runCatching {
            @Suppress("DEPRECATION")
            Geocoder(context, Locale.getDefault())
                .getFromLocationName(query, 6)
                .orEmpty()
                .filter { it.hasLatitude() && it.hasLongitude() }
                .map { address ->
                    val name = address.getAddressLine(0)?.takeIf { it.isNotBlank() }
                        ?: listOfNotNull(
                            address.locality,
                            address.adminArea,
                            address.countryName,
                        ).joinToString(", ")
                    PlaceSuggestion(
                        name = name.ifBlank { query },
                        lat = address.latitude,
                        lon = address.longitude,
                        countryCode = address.countryCode
                            ?.trim()
                            ?.uppercase(Locale.ROOT)
                            ?.takeIf { it.isNotEmpty() },
                        countryName = address.countryName?.trim()?.takeIf { it.isNotEmpty() },
                    )
                }
        }.getOrDefault(emptyList())
    }

/** Reverse-geocode just the country for an origin or a located tag. */
internal suspend fun reverseGeocodeCountry(context: Context, geo: GeoDto): PlaceInfo? =
    withContext(Dispatchers.IO) {
        if (!Geocoder.isPresent()) return@withContext null
        runCatching {
            @Suppress("DEPRECATION")
            Geocoder(context, Locale.getDefault())
                .getFromLocation(geo.lat, geo.lon, 1)
                .orEmpty()
                .firstOrNull()
                ?.let { address ->
                    val code = address.countryCode
                        ?.trim()
                        ?.uppercase(Locale.ROOT)
                        ?.takeIf { it.isNotEmpty() }
                    val name = address.countryName?.trim()?.takeIf { it.isNotEmpty() }
                    if (code == null && name == null) null else PlaceInfo(code, name)
                }
        }.getOrNull()
    }
