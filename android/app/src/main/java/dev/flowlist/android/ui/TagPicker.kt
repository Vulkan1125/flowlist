package dev.flowlist.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.material.icons.outlined.Tag
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ExpandMore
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.TagDto

/**
 * Searchable tag list shared by task, project and batch editors. Tags are
 * chosen from a filtered list instead of a wall of chips.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TagPickerSheet(
    title: String,
    tags: List<TagDto>,
    selected: Set<String>,
    onToggle: (String) -> Unit,
    onDismiss: () -> Unit,
    onNewTag: (() -> Unit)? = null,
    singleSelect: Boolean = false,
    clearLabel: String? = null,
    onClear: (() -> Unit)? = null,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by rememberSaveable { mutableStateOf("") }
    val needle = query.trim().lowercase()
    val filtered = remember(tags, needle) {
        tags
            .filter { needle.isEmpty() || it.name.lowercase().contains(needle) }
            .sortedBy { it.name.lowercase() }
    }
    val showNone = singleSelect && onClear != null && needle.isEmpty()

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
                        text = if (singleSelect) {
                            if (selected.isEmpty()) clearLabel ?: "None" else "Selected"
                        } else if (selected.isEmpty()) {
                            "No tags selected"
                        } else {
                            "${selected.size} selected"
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
                            contentDescription = "Close tag picker",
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
                placeholder = { Text("Search tags", color = colors.faint) },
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
                    unfocusedBorderColor = Color.Transparent,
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
            if (filtered.isEmpty() && !showNone) {
                Text(
                    text = if (tags.isEmpty()) {
                        "No tags yet."
                    } else {
                        "No tags match “${query.trim()}”."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                    modifier = Modifier.padding(horizontal = 4.dp, vertical = 20.dp),
                )
            } else {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 380.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (showNone) {
                        item(key = "none") {
                            TagPickerRow(
                                label = clearLabel ?: "None",
                                leading = "–",
                                status = null,
                                checked = selected.isEmpty(),
                            ) {
                                onClear?.invoke()
                                onDismiss()
                            }
                        }
                    }
                    items(filtered, key = { it.id }) { tag ->
                        TagPickerRow(
                            label = tag.name,
                            leading = "#",
                            status = tag.status.takeIf { it != "available" }?.replace('_', ' '),
                            checked = tag.id in selected,
                        ) {
                            onToggle(tag.id)
                            if (singleSelect) onDismiss()
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.height(14.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (onNewTag != null) {
                    Surface(
                        onClick = onNewTag,
                        modifier = Modifier.height(46.dp),
                        shape = CircleShape,
                        color = colors.field,
                        contentColor = colors.ink,
                        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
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
                            Text("New tag", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
                Spacer(modifier = Modifier.weight(1f))
                Surface(
                    onClick = onDismiss,
                    modifier = Modifier.height(46.dp),
                    shape = CircleShape,
                    color = colors.accent,
                    contentColor = colors.onAccent,
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 26.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("Done", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }
    }
}

@Composable
private fun TagPickerRow(
    label: String,
    leading: String,
    status: String?,
    checked: Boolean,
    onClick: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(if (checked) colors.accent.copy(alpha = 0.10f) else colors.field)
            .border(
                1.dp,
                if (checked) colors.accent.copy(alpha = 0.38f) else Color.Transparent,
                RoundedCornerShape(16.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(11.dp))
                .background(if (checked) colors.accent.copy(alpha = 0.15f) else colors.card),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                leading,
                style = MaterialTheme.typography.titleMedium,
                color = if (checked) colors.accent else colors.faint,
            )
        }
        Spacer(modifier = Modifier.width(11.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.W500),
            color = colors.ink,
            maxLines = 1,
            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (status != null) {
            Text(
                text = status,
                style = MaterialTheme.typography.labelSmall,
                color = colors.warning,
                modifier = Modifier.padding(end = 8.dp),
            )
        }
        TagCheck(checked)
    }
}

@Composable
private fun TagCheck(checked: Boolean) {
    val colors = flow
    Box(
        modifier = Modifier
            .size(26.dp)
            .clip(CircleShape)
            .background(if (checked) colors.accent else Color.Transparent)
            .border(
                2.dp,
                if (checked) colors.accent else colors.faint.copy(alpha = 0.5f),
                CircleShape,
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (checked) {
            Icon(
                Icons.Rounded.Check,
                contentDescription = null,
                tint = colors.onAccent,
                modifier = Modifier.size(15.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SelectedTagChips(
    tags: List<TagDto>,
    selected: Set<String>,
    onRemove: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val chosen = tags
        .filter { it.id in selected }
        .sortedBy { it.name.lowercase() }
    if (chosen.isEmpty()) return
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        chosen.forEach { tag ->
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(colors.accent.copy(alpha = 0.12f))
                    .border(1.dp, colors.accent.copy(alpha = 0.32f), CircleShape)
                    .padding(start = 11.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "#${tag.name}",
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.W600,
                    color = colors.accent,
                    maxLines = 1,
                )
                Spacer(modifier = Modifier.width(4.dp))
                Box(
                    modifier = Modifier
                        .size(18.dp)
                        .clip(CircleShape)
                        .clickable { onRemove(tag.id) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        Icons.Rounded.Close,
                        contentDescription = "Remove ${tag.name}",
                        tint = colors.accent,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
        }
    }
}

@Composable
fun TagPickerButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        modifier = modifier.height(38.dp),
        shape = CircleShape,
        color = colors.field,
        contentColor = colors.ink,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
        tonalElevation = 0.dp,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 13.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                Icons.Outlined.Tag,
                contentDescription = null,
                tint = colors.accent,
                modifier = Modifier.size(16.dp),
            )
            Spacer(modifier = Modifier.width(6.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.W600,
                color = colors.ink,
            )
        }
    }
}

/** Searchable multi-select tag field used by perspective filters. */
@Composable
fun TagMultiSelectField(
    label: String,
    tags: List<TagDto>,
    selected: Set<String>,
    anyLabel: String,
    onChange: (Set<String>) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    var open by remember { mutableStateOf(false) }
    val chosen = tags.filter { it.id in selected }
    val summary = when {
        chosen.isEmpty() -> anyLabel
        chosen.size <= 2 -> chosen.joinToString(", ") { "#${it.name}" }
        else -> "${chosen.size} selected"
    }
    Column(modifier = modifier) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
            modifier = Modifier.padding(start = 2.dp, bottom = 6.dp),
        )
        Surface(
            onClick = { open = true },
            modifier = Modifier.fillMaxWidth(),
            shape = FlowFieldShape,
            color = colors.field,
            contentColor = colors.ink,
            border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.75f)),
            tonalElevation = 0.dp,
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = summary,
                    style = MaterialTheme.typography.bodyMedium,
                    color = if (chosen.isEmpty()) colors.faint else colors.ink,
                    maxLines = 1,
                    overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Icon(
                    androidx.compose.material.icons.Icons.Rounded.ExpandMore,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
    }
    if (open) {
        TagPickerSheet(
            title = label,
            tags = tags,
            selected = selected,
            onToggle = { id ->
                onChange(if (id in selected) selected - id else selected + id)
            },
            onDismiss = { open = false },
        )
    }
}

/** Single-select tag field with a clear option (Settings → Library → Forecast). */
@Composable
fun TagSingleSelectField(
    label: String,
    tags: List<TagDto>,
    selectedId: String?,
    anyLabel: String,
    onSelect: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    var open by remember { mutableStateOf(false) }
    val chosen = tags.firstOrNull { it.id == selectedId }
    Column(modifier = modifier) {
        Text(
            text = label.uppercase(),
            style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 0.6.sp),
            fontWeight = FontWeight.Bold,
            color = colors.faint,
            modifier = Modifier.padding(start = 2.dp, bottom = 6.dp),
        )
        Surface(
            onClick = { open = true },
            modifier = Modifier.fillMaxWidth(),
            shape = FlowFieldShape,
            color = colors.field,
            contentColor = colors.ink,
            border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.75f)),
            tonalElevation = 0.dp,
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = chosen?.let { "#${it.name}" } ?: anyLabel,
                    style = MaterialTheme.typography.bodyMedium,
                    color = if (chosen == null) colors.faint else colors.ink,
                    maxLines = 1,
                    overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Icon(
                    androidx.compose.material.icons.Icons.Rounded.ExpandMore,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
    }
    if (open) {
        TagPickerSheet(
            title = label,
            tags = tags,
            selected = setOfNotNull(selectedId),
            onToggle = { id -> onSelect(if (id == selectedId) null else id) },
            onDismiss = { open = false },
            singleSelect = true,
            clearLabel = anyLabel,
            onClear = { onSelect(null) },
        )
    }
}
