package dev.flowlist.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.ProjectHeadingDto

internal fun folderPath(folders: Map<String, FolderDto>, id: String?): String {
    val parts = mutableListOf<String>()
    var current = id
    var guard = 0
    while (current != null && guard++ < 32) {
        val folder = folders[current] ?: break
        parts.add(0, folder.name)
        current = folder.parent
    }
    return parts.joinToString(" / ")
}

internal fun projectPathLabel(
    project: ProjectDto,
    folders: Map<String, FolderDto>,
): String {
    val folder = folderPath(folders, project.folder)
    return if (folder.isBlank()) project.name else "$folder / ${project.name}"
}

/**
 * Searchable project destination sheet shared by the task inspector, batch
 * edit and the selection Move action. Keeps Inbox / clear and any leading
 * special choice (such as "Leave unchanged") at the top of the list.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ProjectPickerSheet(
    title: String,
    projects: List<ProjectDto>,
    folders: List<FolderDto> = emptyList(),
    selectedId: String? = null,
    onDismiss: () -> Unit,
    onPick: (String?) -> Unit,
    clearLabel: String = "Inbox",
    showClear: Boolean = true,
    leadingLabel: String? = null,
    onLeading: (() -> Unit)? = null,
    onCreateProject: (() -> Unit)? = null,
    markSelected: Boolean = true,
    selectedLeading: Boolean = false,
    selectedClear: Boolean = selectedId == null && !selectedLeading && markSelected,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by rememberSaveable { mutableStateOf("") }
    val folderMap = remember(folders) { folders.associateBy { it.id } }
    val needle = query.trim().lowercase()
    val sorted = remember(projects, folderMap) {
        projects.sortedWith(
            compareBy<ProjectDto> { projectPathLabel(it, folderMap).lowercase() },
        )
    }
    val filtered = remember(sorted, needle, folderMap) {
        if (needle.isEmpty()) {
            sorted
        } else {
            sorted.filter { project ->
                project.name.lowercase().contains(needle) ||
                    projectPathLabel(project, folderMap).lowercase().contains(needle)
            }
        }
    }
    val showClearRow = showClear && (
        needle.isEmpty() ||
            clearLabel.lowercase().contains(needle) ||
            "inbox".contains(needle)
        )
    val showLeadingRow = leadingLabel != null && onLeading != null && (
        needle.isEmpty() || leadingLabel.lowercase().contains(needle)
        )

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
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 18.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.headlineSmall,
                        color = colors.ink,
                    )
                    Text(
                        text = if (needle.isEmpty()) {
                            "${projects.size} ${if (projects.size == 1) "project" else "projects"}"
                        } else {
                            "${filtered.size} matching"
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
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
                            Icons.Rounded.Close,
                            contentDescription = "Close project picker",
                            tint = colors.ink,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(12.dp))
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("Search projects", color = colors.faint) },
                singleLine = true,
                leadingIcon = {
                    Icon(
                        Icons.Outlined.Search,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(19.dp),
                    )
                },
                trailingIcon = {
                    if (query.isNotEmpty()) {
                        IconButton(onClick = { query = "" }, modifier = Modifier.size(36.dp)) {
                            Icon(
                                Icons.Rounded.Close,
                                contentDescription = "Clear search",
                                tint = colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                shape = FlowFieldShape,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = colors.accent,
                    unfocusedBorderColor = androidx.compose.ui.graphics.Color.Transparent,
                    focusedContainerColor = colors.field,
                    unfocusedContainerColor = colors.field,
                    cursorColor = colors.accent,
                    focusedTextColor = colors.ink,
                    unfocusedTextColor = colors.ink,
                    focusedPlaceholderColor = colors.faint,
                    unfocusedPlaceholderColor = colors.faint,
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(modifier = Modifier.height(10.dp))
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 420.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (showLeadingRow && leadingLabel != null && onLeading != null) {
                    item(key = "leading") {
                        ProjectPickerRow(
                            label = leadingLabel,
                            subtitle = null,
                            selected = selectedLeading,
                            leading = "–",
                        ) {
                            onLeading()
                            onDismiss()
                        }
                    }
                }
                if (showClearRow) {
                    item(key = "inbox") {
                        ProjectPickerRow(
                            label = clearLabel,
                            subtitle = null,
                            selected = selectedClear,
                            leading = "↓",
                        ) {
                            onPick(null)
                        }
                    }
                }
                items(filtered, key = { it.id }) { project ->
                    val subtitle = folderPath(folderMap, project.folder)
                    ProjectPickerRow(
                        label = project.name,
                        subtitle = subtitle.takeIf { it.isNotBlank() },
                        selected = markSelected && selectedId == project.id,
                        leading = null,
                        icon = projectIcon(project.icon),
                    ) {
                        onPick(project.id)
                    }
                }
                if (filtered.isEmpty() && !showClearRow && !showLeadingRow) {
                    item(key = "empty") {
                        Text(
                            text = if (projects.isEmpty()) {
                                "No projects yet."
                            } else {
                                "No projects match “${query.trim()}”."
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.faint,
                            modifier = Modifier.padding(horizontal = 4.dp, vertical = 20.dp),
                        )
                    }
                }
            }
            if (onCreateProject != null) {
                Spacer(modifier = Modifier.height(10.dp))
                Surface(
                    onClick = onCreateProject,
                    modifier = Modifier.height(46.dp),
                    shape = CircleShape,
                    color = colors.field,
                    contentColor = colors.ink,
                    border = androidx.compose.foundation.BorderStroke(
                        1.dp,
                        colors.hairline.copy(alpha = 0.85f),
                    ),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 15.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            Icons.Rounded.Add,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(18.dp),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("New project", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }
    }
}

@Composable
private fun ProjectPickerRow(
    label: String,
    subtitle: String?,
    selected: Boolean,
    leading: String?,
    icon: androidx.compose.ui.graphics.vector.ImageVector? = null,
    onClick: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(if (selected) colors.accent.copy(alpha = 0.10f) else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (selected) colors.accent else colors.faint,
                modifier = Modifier.size(18.dp),
            )
        } else {
            Text(
                text = leading ?: "•",
                style = MaterialTheme.typography.labelLarge,
                color = if (selected) colors.accent else colors.faint,
                modifier = Modifier.width(18.dp),
            )
        }
        Spacer(modifier = Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = label,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                ),
                color = if (selected) colors.accent else colors.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (selected) {
            Icon(
                Icons.Rounded.Check,
                contentDescription = "Selected",
                tint = colors.accent,
                modifier = Modifier.size(17.dp),
            )
        }
    }
}

/** Small heading chooser used by the selection Move flow. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HeadingPickerSheet(
    title: String,
    headings: List<ProjectHeadingDto>,
    selectedId: String? = null,
    onDismiss: () -> Unit,
    onPick: (String?) -> Unit,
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
                .padding(bottom = 18.dp),
        ) {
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
                    color = colors.field,
                    contentColor = colors.ink,
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            Icons.Rounded.Close,
                            contentDescription = "Close heading picker",
                            tint = colors.ink,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(10.dp))
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 360.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                item(key = "none") {
                    ProjectPickerRow(
                        label = "No heading",
                        subtitle = null,
                        selected = selectedId == null,
                        leading = "–",
                    ) { onPick(null) }
                }
                items(headings, key = { it.id }) { heading ->
                    ProjectPickerRow(
                        label = heading.title,
                        subtitle = null,
                        selected = selectedId == heading.id,
                        leading = "#",
                    ) { onPick(heading.id) }
                }
            }
        }
    }
}
