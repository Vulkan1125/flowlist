package dev.flowlist.android.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material3.Button
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Surface
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.folderPath
import dev.flowlist.android.data.isArchived
import dev.flowlist.android.data.isOpen

/// Pick projects and folders that scope every phone perspective and search.
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FocusSheet(
    db: Db,
    selected: Set<String>,
    onApply: (List<String>) -> Unit,
    onClear: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var picked by remember(selected) { mutableStateOf(selected) }
    val projects = remember(db) {
        db.projects.values
            .filter { !it.isArchived && it.isOpen }
            .sortedWith(
                compareBy({ db.folderPath(it.folder).lowercase() }, { it.name.lowercase() }),
            )
    }
    val folders = remember(db) {
        db.folders.values.sortedBy { db.folderPath(it.id).lowercase() }
    }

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
                .padding(bottom = 28.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "Focus",
                    style = MaterialTheme.typography.titleLarge,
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
                        Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                    }
                }
            }
            Text(
                text = "Show only work in the projects and folders you pick. Every perspective and search follows until you clear focus.",
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
                lineHeight = 18.sp,
            )
            if (projects.isNotEmpty()) {
                FocusSectionLabel("Projects")
                projects.forEach { project ->
                    val key = "project:${project.id}"
                    val checked = key in picked
                    FocusOptionRow(
                        checked = checked,
                        title = project.name,
                        subtitle = db.folderPath(project.folder).takeIf { it.isNotEmpty() },
                        leading = {
                            Icon(
                                imageVector = projectIcon(project.icon),
                                contentDescription = null,
                                tint = if (checked) colors.accent else colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        },
                    ) {
                        picked = if (checked) picked - key else picked + key
                    }
                }
            }
            if (folders.isNotEmpty()) {
                FocusSectionLabel("Folders")
                folders.forEach { folder ->
                    val key = "folder:${folder.id}"
                    val checked = key in picked
                    val depth = (folder.parent?.let { db.folderPath(it).split(" / ").size } ?: 0)
                    FocusOptionRow(
                        checked = checked,
                        title = folder.name,
                        subtitle = null,
                        indent = (depth * 14).dp,
                        leading = {
                            Icon(
                                imageVector = Icons.Rounded.Folder,
                                contentDescription = null,
                                tint = if (checked) colors.accent else colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                        },
                    ) {
                        picked = if (checked) picked - key else picked + key
                    }
                }
            }
            if (projects.isEmpty() && folders.isEmpty()) {
                Spacer(modifier = Modifier.height(16.dp))
                Text(
                    text = "Add a project or folder first, then come back to focus on it.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                )
            }
            Spacer(modifier = Modifier.height(16.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (selected.isNotEmpty()) {
                    TextButton(onClick = onClear) {
                        Text("Clear focus", color = colors.danger)
                    }
                }
                Spacer(modifier = Modifier.weight(1f))
                TextButton(onClick = onDismiss) {
                    Text("Cancel", color = colors.faint)
                }
                Spacer(modifier = Modifier.width(6.dp))
                Button(
                    onClick = { onApply(picked.toList()) },
                    enabled = picked.isNotEmpty(),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.onAccent,
                    ),
                ) {
                    Text("Apply")
                }
            }
        }
    }
}

@Composable
private fun FocusSectionLabel(text: String) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.6.sp,
        color = flow.faint,
        modifier = Modifier.padding(top = 18.dp, bottom = 6.dp, start = 2.dp),
    )
}

@Composable
private fun FocusOptionRow(
    checked: Boolean,
    title: String,
    subtitle: String?,
    indent: Dp = 0.dp,
    leading: (@Composable () -> Unit)? = null,
    onToggle: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .clickable(onClick = onToggle)
            .padding(start = indent, top = 4.dp, bottom = 4.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = null,
            colors = CheckboxDefaults.colors(
                checkedColor = colors.accent,
                uncheckedColor = colors.hairline,
            ),
        )
        if (leading != null) {
            leading()
            Spacer(modifier = Modifier.width(8.dp))
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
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
    }
}
