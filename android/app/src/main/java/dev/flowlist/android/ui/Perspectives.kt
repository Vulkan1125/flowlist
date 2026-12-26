package dev.flowlist.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.clickable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.PerspectiveDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.Snapshot
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.reminderStamp
import dev.flowlist.android.data.effectiveProject
import dev.flowlist.android.data.folderPath
import dev.flowlist.android.data.isAvailableNow
import dev.flowlist.android.data.latestStartDate
import dev.flowlist.android.data.taskViews
import dev.flowlist.android.data.wantsFullscreenReminder
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import dev.flowlist.android.data.isArchived
import dev.flowlist.android.data.isFirstAvailable
import dev.flowlist.android.data.effectiveTagIds
import dev.flowlist.android.data.childrenByParent
import dev.flowlist.android.data.searchText

data class PerspectiveEditorTarget(val perspective: PerspectiveDto? = null)

data class PerspectiveDraft(
    val name: String = "",
    val text: String = "",
    val projects: Set<String> = emptySet(),
    val tags: Set<String> = emptySet(),
    val priorities: Set<String> = emptySet(),
    val dues: Set<String> = emptySet(),
    val defers: Set<String> = emptySet(),
    val inboxOnly: Boolean = false,
    val flaggedOnly: Boolean = false,
    val status: String = "any",
    val tagChildren: Boolean = true,
    val estimateMin: Int? = null,
    val estimateMax: Int? = null,
    val group: String = "project",
    val sort: String = "due",
    val projectGroupBy: String = "none",
    val projectSort: String = "manual",
    val showCompleted: Boolean = false,
    val pinned: Boolean = false,
    val icon: String? = null,
    val description: String = "",
    /// Filter JSON from the Comprehensive rule tree, when that tab saved.
    val customFilter: JsonElement? = null,
)

private fun JsonObject.text(key: String): String? =
    (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

private fun JsonObject.boolean(key: String): Boolean? =
    (this[key] as? JsonPrimitive)?.content?.toBooleanStrictOrNull()

private fun JsonObject.number(key: String): Int? =
    (this[key] as? JsonPrimitive)?.content?.toIntOrNull()

fun draftFrom(perspective: PerspectiveDto?): PerspectiveDraft {
    if (perspective == null) return PerspectiveDraft()
    var text = ""
    val projects = mutableSetOf<String>()
    val tags = mutableSetOf<String>()
    val priorities = mutableSetOf<String>()
    val dues = mutableSetOf<String>()
    val defers = mutableSetOf<String>()
    var inboxOnly = false
    var flaggedOnly = false
    var status = "any"
    var tagChildren = true
    var estimateMin: Int? = null
    var estimateMax: Int? = null

    fun visit(element: JsonElement?) {
        val node = element as? JsonObject ?: return
        when (node.text("type")) {
            "all", "any" -> (node["nodes"] as? JsonArray)?.forEach { visit(it) }
            "condition" -> {
                val condition = node["condition"] as? JsonObject ?: return
                when (condition.text("type")) {
                    "text" -> text = condition.text("value").orEmpty()
                    "project" -> condition.text("id")?.let { projects += it }
                    "tag" -> {
                        condition.text("id")?.let { tags += it }
                        condition.boolean("include_children")?.let { tagChildren = it }
                    }
                    "priority" -> condition.text("value")?.let { priorities += it }
                    "due" -> condition.text("window")?.let { dues += it }
                    "deferred" -> condition.text("window")?.let { defers += it }
                    "in_inbox" -> inboxOnly = true
                    "flagged" -> {
                        if (condition.boolean("value") != false) flaggedOnly = true
                    }
                    "status" -> status = condition.text("value") ?: "any"
                    "estimate" -> {
                        estimateMin = condition.number("min_minutes")
                        estimateMax = condition.number("max_minutes")
                    }
                }
            }
        }
    }
    visit(perspective.filter)
    return PerspectiveDraft(
        name = perspective.name,
        text = text,
        projects = projects,
        tags = tags,
        priorities = priorities,
        dues = dues,
        defers = defers,
        inboxOnly = inboxOnly,
        flaggedOnly = flaggedOnly,
        status = status,
        tagChildren = tagChildren,
        estimateMin = estimateMin,
        estimateMax = estimateMax,
        group = perspective.groupBy,
        sort = perspective.sort,
        projectGroupBy = perspective.projectGroupBy,
        projectSort = perspective.projectSort,
        showCompleted = perspective.showCompleted,
        pinned = perspective.pinned,
        icon = perspective.icon,
        description = perspective.description,
    )
}

fun PerspectiveDraft.toFilter(): JsonObject = buildJsonObject {
    put("type", "all")
    put(
        "nodes",
        buildJsonArray {
            fun condition(value: JsonObject) {
                add(
                    buildJsonObject {
                        put("type", "condition")
                        put("condition", value)
                    },
                )
            }

            fun group(values: List<JsonObject>) {
                when (values.size) {
                    0 -> Unit
                    1 -> condition(values.first())
                    else -> add(
                        buildJsonObject {
                            put("type", "any")
                            put(
                                "nodes",
                                buildJsonArray {
                                    values.forEach { value ->
                                        add(
                                            buildJsonObject {
                                                put("type", "condition")
                                                put("condition", value)
                                            },
                                        )
                                    }
                                },
                            )
                        },
                    )
                }
            }

            if (text.isNotBlank()) {
                condition(buildJsonObject { put("type", "text"); put("value", text.trim()) })
            }
            if (inboxOnly) {
                condition(buildJsonObject { put("type", "in_inbox") })
            }
            if (flaggedOnly) {
                condition(buildJsonObject { put("type", "flagged"); put("value", true) })
            }
            if (status != "any") {
                condition(buildJsonObject { put("type", "status"); put("value", status) })
            }
            group(
                projects.sorted().map { id ->
                    buildJsonObject { put("type", "project"); put("id", id) }
                },
            )
            group(
                tags.sorted().map { id ->
                    buildJsonObject {
                        put("type", "tag")
                        put("id", id)
                        put("include_children", tagChildren)
                    }
                },
            )
            group(
                priorities.sorted().map { value ->
                    buildJsonObject { put("type", "priority"); put("value", value) }
                },
            )
            group(
                dues.sorted().map { window ->
                    buildJsonObject { put("type", "due"); put("window", window) }
                },
            )
            group(
                defers.sorted().map { window ->
                    buildJsonObject { put("type", "deferred"); put("window", window) }
                },
            )
            if (estimateMin != null || estimateMax != null) {
                condition(
                    buildJsonObject {
                        put("type", "estimate")
                        put("min_minutes", estimateMin?.let { JsonPrimitive(it) } ?: JsonNull)
                        put("max_minutes", estimateMax?.let { JsonPrimitive(it) } ?: JsonNull)
                    },
                )
            }
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun PerspectiveEditorSheet(
    target: PerspectiveEditorTarget,
    projects: List<ProjectDto>,
    tags: List<TagDto>,
    folders: List<FolderDto>,
    rememberedTab: String?,
    onTabChange: (String) -> Unit,
    onDismiss: () -> Unit,
    onSave: (PerspectiveDraft) -> Unit,
    onDelete: (() -> Unit)?,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val initial = remember(target.perspective?.id) { draftFrom(target.perspective) }
    var name by remember(target.perspective?.id) { mutableStateOf(initial.name) }
    var description by remember(target.perspective?.id) { mutableStateOf(initial.description) }
    var text by remember(target.perspective?.id) { mutableStateOf(initial.text) }
    var projectIds by remember(target.perspective?.id) { mutableStateOf(initial.projects) }
    var tagIds by remember(target.perspective?.id) { mutableStateOf(initial.tags) }
    var priorityIds by remember(target.perspective?.id) { mutableStateOf(initial.priorities) }
    var dueIds by remember(target.perspective?.id) { mutableStateOf(initial.dues) }
    var deferIds by remember(target.perspective?.id) { mutableStateOf(initial.defers) }
    var inboxOnly by remember(target.perspective?.id) { mutableStateOf(initial.inboxOnly) }
    var flaggedOnly by remember(target.perspective?.id) { mutableStateOf(initial.flaggedOnly) }
    var status by remember(target.perspective?.id) { mutableStateOf(initial.status) }
    var tagChildren by remember(target.perspective?.id) { mutableStateOf(initial.tagChildren) }
    var estimateMin by remember(target.perspective?.id) {
        mutableStateOf(initial.estimateMin?.toString().orEmpty())
    }
    var estimateMax by remember(target.perspective?.id) {
        mutableStateOf(initial.estimateMax?.toString().orEmpty())
    }
    var group by remember(target.perspective?.id) { mutableStateOf(initial.group) }
    var sort by remember(target.perspective?.id) { mutableStateOf(initial.sort) }
    var projectGroup by remember(target.perspective?.id) { mutableStateOf(initial.projectGroupBy) }
    var projectSort by remember(target.perspective?.id) { mutableStateOf(initial.projectSort) }
    var showCompleted by remember(target.perspective?.id) { mutableStateOf(initial.showCompleted) }
    var pinned by remember(target.perspective?.id) { mutableStateOf(initial.pinned) }
    var icon by remember(target.perspective?.id) { mutableStateOf(initial.icon) }
    var iconPickerOpen by remember { mutableStateOf(false) }
    var emojiText by remember {
        mutableStateOf(initial.icon?.takeIf { value -> projectIconChoices.none { it.first == value } }.orEmpty())
    }
    val initialAdvanced = remember(target.perspective?.id) {
        isAdvancedFilter(target.perspective?.filter)
    }
    var tab by remember(target.perspective?.id) {
        mutableStateOf(
            if (rememberedTab == "comprehensive" || (rememberedTab == null && initialAdvanced)) {
                "comprehensive"
            } else {
                "simple"
            },
        )
    }
    var rootRule by remember(target.perspective?.id) {
        mutableStateOf(parseRuleTree(target.perspective?.filter))
    }
    fun simpleDraft(): PerspectiveDraft = PerspectiveDraft(
        name = name.trim(),
        text = text.trim(),
        projects = projectIds,
        tags = tagIds,
        priorities = priorityIds,
        dues = dueIds,
        defers = deferIds,
        inboxOnly = inboxOnly,
        flaggedOnly = flaggedOnly,
        status = status,
        tagChildren = tagChildren,
        estimateMin = estimateMin.toIntOrNull(),
        estimateMax = estimateMax.toIntOrNull(),
        group = group,
        sort = sort,
        projectGroupBy = projectGroup,
        projectSort = projectSort,
        showCompleted = showCompleted,
        pinned = pinned,
        icon = icon,
        description = description.trim(),
    )
    fun switchTab(next: String) {
        if (next == tab) return
        if (next == "comprehensive") {
            rootRule = parseRuleTree(simpleDraft().toFilter())
        } else {
            val filter = rootRule.toFilterJson()
            val simple = draftFrom(PerspectiveDto(filter = filter))
            text = simple.text
            projectIds = simple.projects
            tagIds = simple.tags
            priorityIds = simple.priorities
            dueIds = simple.dues
            deferIds = simple.defers
            inboxOnly = simple.inboxOnly
            flaggedOnly = simple.flaggedOnly
            status = simple.status
            tagChildren = simple.tagChildren
            estimateMin = simple.estimateMin?.toString().orEmpty()
            estimateMax = simple.estimateMax?.toString().orEmpty()
        }
        tab = next
        onTabChange(next)
    }
    val switchColors = SwitchDefaults.colors(
        checkedThumbColor = colors.onAccent,
        checkedTrackColor = colors.accent,
        uncheckedThumbColor = colors.faint,
        uncheckedTrackColor = colors.field,
        uncheckedBorderColor = colors.hairline,
    )

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        modifier = Modifier.statusBarsPadding(),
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
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = if (target.perspective == null) "New perspective" else "Edit perspective",
                    style = MaterialTheme.typography.titleLarge,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.faint)
                }
            }
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                placeholder = { Text("Perspective name", color = colors.faint) },
                singleLine = true,
                colors = perspectiveFieldColors(),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = description,
                onValueChange = { description = it },
                placeholder = { Text("Description (optional)", color = colors.faint) },
                singleLine = true,
                colors = perspectiveFieldColors(),
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )

            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Pin to top",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = pinned,
                    onCheckedChange = { pinned = it },
                    colors = switchColors,
                )
            }

            Text(
                text = "Icon",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                color = colors.faint,
                modifier = Modifier.padding(top = 14.dp, start = 2.dp),
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .clickable { iconPickerOpen = !iconPickerOpen }
                    .padding(vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PerspectiveGlyph(
                    icon = icon,
                    pinned = pinned,
                    tint = colors.accent,
                    modifier = Modifier.size(22.dp),
                )
                Spacer(modifier = Modifier.width(12.dp))
                Text(
                    text = when {
                        icon == null && pinned -> "Pin"
                        icon == null -> "Default"
                        projectIconChoices.any { it.first == icon } ->
                            projectIconChoices.first { it.first == icon }.second
                        else -> "Emoji"
                    },
                    style = MaterialTheme.typography.bodyMedium,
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
                    modifier = Modifier.size(20.dp),
                )
            }
            if (iconPickerOpen) {
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .background(if (icon == null) colors.accent.copy(alpha = 0.14f) else colors.card)
                            .border(
                                1.dp,
                                if (icon == null) colors.accent.copy(alpha = 0.45f) else colors.hairline.copy(alpha = 0.7f),
                                RoundedCornerShape(14.dp),
                            )
                            .clickable {
                                icon = null
                                emojiText = ""
                                iconPickerOpen = false
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        PerspectiveGlyph(
                            icon = null,
                            pinned = pinned,
                            tint = if (icon == null) colors.accent else colors.faint,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                    projectIconChoices.forEach { (slug, label) ->
                        val chosen = icon == slug
                        Box(
                            modifier = Modifier
                                .size(40.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(if (chosen) colors.accent.copy(alpha = 0.14f) else colors.card)
                                .border(
                                    1.dp,
                                    if (chosen) colors.accent.copy(alpha = 0.45f) else colors.hairline.copy(alpha = 0.7f),
                                    RoundedCornerShape(14.dp),
                                )
                                .clickable {
                                    icon = slug
                                    emojiText = ""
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
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = emojiText,
                        onValueChange = {
                            emojiText = it.take(16)
                            if (looksLikeEmoji(emojiText)) icon = emojiText.trim()
                        },
                        placeholder = { Text("Or paste an emoji", color = colors.faint) },
                        singleLine = true,
                        colors = perspectiveFieldColors(),
                        modifier = Modifier.weight(1f),
                    )
                    if (icon != null && !projectIconChoices.any { it.first == icon }) {
                        TextButton(onClick = { icon = null; emojiText = "" }) {
                            Text("Clear", color = colors.faint)
                        }
                    }
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 12.dp)
                    .clip(CircleShape)
                    .background(colors.field)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                listOf("simple" to "Simple", "comprehensive" to "Comprehensive").forEach { (key, label) ->
                    val active = tab == key
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(if (active) colors.accent else Color.Transparent)
                            .clickable { switchTab(key) }
                            .padding(vertical = 9.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelLarge,
                            color = if (active) colors.onAccent else colors.ink,
                        )
                    }
                }
            }

            if (tab == "simple") {
            if (isAdvancedFilter(rootRule.toFilterJson())) {
                Text(
                    text = "This view uses advanced rules. Simple edits the basic filters; switch to Comprehensive to keep the rest.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.warning,
                    lineHeight = 16.sp,
                    modifier = Modifier.padding(top = 8.dp, start = 2.dp, end = 2.dp),
                )
            }
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                placeholder = { Text("Contains text (optional)", color = colors.faint) },
                singleLine = true,
                colors = perspectiveFieldColors(),
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )

            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .clickable {
                            inboxOnly = !inboxOnly
                            if (inboxOnly) {
                                projectIds = emptySet()
                                tagIds = emptySet()
                            }
                        },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(
                        checked = inboxOnly,
                        onCheckedChange = null,
                        colors = CheckboxDefaults.colors(
                            checkedColor = colors.accent,
                            uncheckedColor = colors.hairline,
                        ),
                    )
                    Text("Inbox only", style = MaterialTheme.typography.bodyMedium, color = colors.ink)
                }
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .clickable { flaggedOnly = !flaggedOnly },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(
                        checked = flaggedOnly,
                        onCheckedChange = null,
                        colors = CheckboxDefaults.colors(
                            checkedColor = colors.accent,
                            uncheckedColor = colors.hairline,
                        ),
                    )
                    Text("Flagged only", style = MaterialTheme.typography.bodyMedium, color = colors.ink)
                }
            }

            PerspectiveDropdown(
                label = "Status",
                value = when (status) {
                    "available" -> "Available"
                    "blocked" -> "Blocked"
                    "deferred" -> "Deferred"
                    "completed" -> "Completed"
                    else -> "Any status"
                },
                options = listOf(
                    "any" to "Any status",
                    "available" to "Available",
                    "blocked" to "Blocked",
                    "deferred" to "Deferred",
                    "completed" to "Completed",
                ),
            ) { status = it ?: "any" }

            Spacer(modifier = Modifier.height(6.dp))
            PerspectiveMultiSelect(
                label = "Projects",
                selected = projectIds,
                anyLabel = "Any project",
                options = projects.sortedBy { it.name.lowercase() }.map { it.id to it.name },
                onToggle = { id ->
                    projectIds = if (id in projectIds) projectIds - id else projectIds + id
                },
                onClear = { projectIds = emptySet() },
            )

            TagMultiSelectField(
                label = "Tags",
                tags = tags,
                selected = tagIds,
                anyLabel = "Any tag",
                onChange = { tagIds = it },
                modifier = Modifier.padding(top = 12.dp),
            )
            if (tagIds.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Include child tags",
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.ink,
                        modifier = Modifier.weight(1f),
                    )
                    Switch(
                        checked = tagChildren,
                        onCheckedChange = { tagChildren = it },
                        colors = switchColors,
                    )
                }
            }

            PerspectiveMultiSelect(
                label = "Priorities",
                selected = priorityIds,
                anyLabel = "Any priority",
                options = listOf("high" to "P1", "medium" to "P2", "low" to "P3"),
                onToggle = { value ->
                    priorityIds = if (value in priorityIds) {
                        priorityIds - value
                    } else {
                        priorityIds + value
                    }
                },
                onClear = { priorityIds = emptySet() },
            )

            PerspectiveMultiSelect(
                label = "Due dates",
                selected = dueIds,
                anyLabel = "Any date",
                options = listOf(
                    "overdue" to "Overdue",
                    "today" to "Today",
                    "tomorrow" to "Tomorrow",
                    "next_7_days" to "Next 7 days",
                    "next_30_days" to "Next 30 days",
                    "no_date" to "No date",
                ),
                onToggle = { value ->
                    dueIds = if (value in dueIds) dueIds - value else dueIds + value
                },
                onClear = { dueIds = emptySet() },
            )

            PerspectiveMultiSelect(
                label = "Defer dates",
                selected = deferIds,
                anyLabel = "Any defer date",
                options = listOf(
                    "today" to "Today",
                    "tomorrow" to "Tomorrow",
                    "next_7_days" to "Next 7 days",
                    "next_30_days" to "Next 30 days",
                    "no_date" to "No date",
                ),
                onToggle = { value ->
                    deferIds = if (value in deferIds) deferIds - value else deferIds + value
                },
                onClear = { deferIds = emptySet() },
            )

            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = estimateMin,
                    onValueChange = { value ->
                        estimateMin = value.filter { it.isDigit() }.take(4)
                    },
                    placeholder = { Text("Min minutes", color = colors.faint) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    colors = perspectiveFieldColors(),
                    modifier = Modifier.weight(1f),
                )
                OutlinedTextField(
                    value = estimateMax,
                    onValueChange = { value ->
                        estimateMax = value.filter { it.isDigit() }.take(4)
                    },
                    placeholder = { Text("Max minutes", color = colors.faint) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    colors = perspectiveFieldColors(),
                    modifier = Modifier.weight(1f),
                )
            }
            Text(
                text = "Filter by estimate. Leave either blank for any duration.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                modifier = Modifier.padding(start = 2.dp, top = 4.dp),
            )
            } else {
                Text(
                    text = "Combine rules with All, Any or None. Groups can nest for more precise views.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    lineHeight = 16.sp,
                    modifier = Modifier.padding(top = 8.dp, start = 2.dp, end = 2.dp),
                )
                RuleTreeEditor(
                    root = rootRule,
                    onChange = { rootRule = it },
                    projects = projects,
                    tags = tags,
                    folders = folders,
                    modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
                )
            }

            PerspectiveDropdown(
                label = "Group by",
                value = when (group) {
                    "project" -> "Project"
                    "due_date" -> "Due date"
                    "defer_date" -> "Defer date"
                    "tag" -> "Tag"
                    "folder" -> "Folder"
                    "flagged" -> "Flagged"
                    "estimate" -> "Estimate"
                    else -> "None"
                },
                options = listOf(
                    "none" to "None",
                    "project" to "Project",
                    "folder" to "Folder",
                    "tag" to "Tag",
                    "due_date" to "Due date",
                    "defer_date" to "Defer date",
                    "flagged" to "Flagged",
                    "estimate" to "Estimate",
                ),
            ) { group = it ?: "none" }

            PerspectiveDropdown(
                label = "Sort",
                value = when (sort) {
                    "due" -> "Due"
                    "defer" -> "Defer"
                    "name" -> "Name"
                    "priority" -> "Priority"
                    "flagged" -> "Flagged"
                    "estimate" -> "Estimate"
                    "created" -> "Created"
                    "completed_at" -> "Completed"
                    else -> "Manual"
                },
                options = listOf(
                    "manual" to "Manual",
                    "due" to "Due",
                    "defer" to "Defer",
                    "name" to "Name",
                    "priority" to "Priority",
                    "flagged" to "Flagged",
                    "estimate" to "Estimate",
                    "created" to "Created",
                    "completed_at" to "Completed",
                ),
            ) { sort = it ?: "manual" }

            PerspectiveDropdown(
                label = "Group projects by",
                value = perspectiveProjectGroupOptions.firstOrNull { it.first == projectGroup }?.second ?: "None",
                options = perspectiveProjectGroupOptions,
            ) { projectGroup = it ?: "none" }

            PerspectiveDropdown(
                label = "Sort projects by",
                value = perspectiveProjectSortOptions.firstOrNull { it.first == projectSort }?.second ?: "Manual",
                options = perspectiveProjectSortOptions,
            ) { projectSort = it ?: "manual" }

            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Show completed tasks",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = showCompleted,
                    onCheckedChange = { showCompleted = it },
                    colors = switchColors,
                )
            }

            Spacer(modifier = Modifier.height(18.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (onDelete != null) {
                    TextButton(onClick = onDelete) { Text("Delete", color = colors.danger) }
                }
                Spacer(modifier = Modifier.weight(1f))
                TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
                Spacer(modifier = Modifier.width(6.dp))
                Button(
                    onClick = {
                        onSave(
                            PerspectiveDraft(
                                name = name.trim(),
                                text = text.trim(),
                                projects = projectIds,
                                tags = tagIds,
                                priorities = priorityIds,
                                dues = dueIds,
                                defers = deferIds,
                                inboxOnly = inboxOnly,
                                flaggedOnly = flaggedOnly,
                                status = status,
                                tagChildren = tagChildren,
                                estimateMin = estimateMin.toIntOrNull(),
                                estimateMax = estimateMax.toIntOrNull(),
                                group = group,
                                sort = sort,
                                projectGroupBy = projectGroup,
                                projectSort = projectSort,
                                showCompleted = showCompleted,
                                pinned = pinned,
                                icon = icon,
                                description = description.trim(),
                                customFilter = if (tab == "comprehensive") rootRule.toFilterJson() else null,
                            ),
                        )
                    },
                    enabled = name.isNotBlank(),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.onAccent,
                    ),
                ) {
                    Text("Save")
                }
            }
        }
    }
}

/** A saved view glyph: an emoji, a named icon, or the pin/default fallback. */
@Composable
fun PerspectiveGlyph(
    icon: String?,
    pinned: Boolean,
    tint: Color,
    modifier: Modifier = Modifier,
) {
    val emoji = icon != null && projectIconChoices.none { it.first == icon }
    if (emoji) {
        Text(
            text = icon.orEmpty(),
            style = MaterialTheme.typography.titleMedium,
            color = tint,
            modifier = modifier,
        )
    } else {
        Icon(
            imageVector = projectIcon(icon ?: if (pinned) "pin" else "project"),
            contentDescription = null,
            tint = tint,
            modifier = modifier,
        )
    }
}

private fun looksLikeEmoji(value: String): Boolean {
    val trimmed = value.trim()
    return trimmed.isNotEmpty() &&
        trimmed.length <= 16 &&
        trimmed.none { it.code < 0x2000 && it.isLetterOrDigit() }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PerspectiveDropdown(
    label: String,
    value: String,
    options: List<Pair<String?, String>>,
    onSelect: (String?) -> Unit,
) {
    val colors = flow
    var expanded by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(
        expanded = expanded,
        onExpandedChange = { expanded = it },
        modifier = Modifier.padding(top = 12.dp),
    ) {
        OutlinedTextField(
            value = value,
            onValueChange = {},
            readOnly = true,
            singleLine = true,
            label = { Text(label) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded) },
            shape = FlowFieldShape,
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = colors.accent,
                unfocusedBorderColor = Color.Transparent,
                focusedContainerColor = colors.field,
                unfocusedContainerColor = colors.field,
                focusedTextColor = colors.ink,
                unfocusedTextColor = colors.ink,
                focusedLabelColor = colors.faint,
                unfocusedLabelColor = colors.faint,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .menuAnchor(),
        )
        ExposedDropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            modifier = Modifier.heightIn(max = 320.dp),
            shape = RoundedCornerShape(18.dp),
            containerColor = colors.raised,
        ) {
            options.forEach { (key, text) ->
                DropdownMenuItem(
                    text = { Text(text, color = colors.ink) },
                    onClick = {
                        onSelect(key)
                        expanded = false
                    },
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PerspectiveMultiSelect(
    label: String,
    selected: Set<String>,
    anyLabel: String,
    options: List<Pair<String, String>>,
    onToggle: (String) -> Unit,
    onClear: () -> Unit,
) {
    val colors = flow
    var expanded by remember { mutableStateOf(false) }
    val chosen = options.filter { it.first in selected }.map { it.second }
    val summary = when {
        chosen.isEmpty() -> anyLabel
        chosen.size <= 2 -> chosen.joinToString(", ")
        else -> "${chosen.size} selected"
    }
    ExposedDropdownMenuBox(
        expanded = expanded,
        onExpandedChange = { expanded = it },
        modifier = Modifier.padding(top = 12.dp),
    ) {
        OutlinedTextField(
            value = summary,
            onValueChange = {},
            readOnly = true,
            singleLine = true,
            label = { Text(label) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded) },
            shape = FlowFieldShape,
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = colors.accent,
                unfocusedBorderColor = Color.Transparent,
                focusedContainerColor = colors.field,
                unfocusedContainerColor = colors.field,
                focusedTextColor = colors.ink,
                unfocusedTextColor = colors.ink,
                focusedLabelColor = colors.faint,
                unfocusedLabelColor = colors.faint,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .menuAnchor(),
        )
        ExposedDropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            modifier = Modifier.heightIn(max = 360.dp),
            shape = RoundedCornerShape(18.dp),
            containerColor = colors.raised,
        ) {
            DropdownMenuItem(
                text = { Text(anyLabel, color = colors.ink) },
                leadingIcon = {
                    Checkbox(
                        checked = selected.isEmpty(),
                        onCheckedChange = null,
                        modifier = Modifier.size(20.dp),
                        colors = CheckboxDefaults.colors(
                            checkedColor = colors.accent,
                            uncheckedColor = colors.hairline,
                        ),
                    )
                },
                onClick = onClear,
            )
            options.forEach { (key, text) ->
                val active = key in selected
                DropdownMenuItem(
                    text = { Text(text, color = if (active) colors.accent else colors.ink) },
                    leadingIcon = {
                        Checkbox(
                            checked = active,
                            onCheckedChange = null,
                            modifier = Modifier.size(20.dp),
                            colors = CheckboxDefaults.colors(
                                checkedColor = colors.accent,
                                uncheckedColor = colors.hairline,
                            ),
                        )
                    },
                    onClick = { onToggle(key) },
                )
            }
        }
    }
}

@Composable
fun perspectiveFieldColors() = OutlinedTextFieldDefaults.colors(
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

/// Number of tasks a saved perspective matches right now. Subtasks count too,
/// matching the Mac sidebar badge, which counts every row the query returns.
fun matchingPerspectiveTasks(db: Db?, perspective: PerspectiveDto): List<TaskView> {
    db ?: return emptyList()
    return db.taskViews(includeCompleted = perspective.showCompleted)
        .filter { task -> matchesFilter(db, task, perspective.filter) }
}

fun matchingPerspectiveTaskIds(db: Db?, perspective: PerspectiveDto): Set<String> =
    matchingPerspectiveTasks(db, perspective).map { it.id }.toSet()

fun countPerspectiveTasks(db: Db?, perspective: PerspectiveDto): Int =
    matchingPerspectiveTasks(db, perspective).size

/// True when a saved view has any task or project to show, so hide-empty keeps
/// views that currently only match projects.
fun perspectiveHasMatches(db: Db?, perspective: PerspectiveDto): Boolean {
    db ?: return false
    return countPerspectiveTasks(db, perspective) > 0 ||
        matchingProjects(db, perspective).isNotEmpty()
}

@Composable
fun SavedPerspectiveView(
    perspective: PerspectiveDto,
    snapshot: Snapshot?,
    priority: String = "all",
    availableOnly: Boolean = false,
    swipeActions: Boolean,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onProject: (ProjectDto) -> Unit,
) {
    val colors = flow
    val db = snapshot?.db
    val all = remember(snapshot, perspective) {
        db?.taskViews(includeCompleted = perspective.showCompleted).orEmpty()
    }
    val children = remember(snapshot, perspective.showCompleted) {
        db?.childrenByParent(includeCompleted = perspective.showCompleted).orEmpty()
    }
    val tasks = remember(all, perspective, priority, availableOnly, db) {
        val matched = all.filter { task -> matchesFilter(db, task, perspective.filter) }
        val matchedIds = matched.map { it.id }.toSet()
        // A matching subtask whose parent did not match stays visible at the
        // top of the saved view instead of being counted but hidden.
        val visible = matched.filter { it.parent == null || it.parent !in matchedIds }
        sortTasks(filterViewTasks(db, visible, priority, availableOnly), perspective.sort)
    }
    val projects = remember(db, perspective) {
        if (db == null) emptyList() else matchingProjects(db, perspective)
    }
    val projectIds = remember(projects) { projects.map { it.id }.toSet() }
    val nestedByProject = remember(tasks, projectIds, db, perspective.projectGroupBy) {
        if (db == null || perspective.projectGroupBy == "none" || projectIds.isEmpty()) {
            emptyMap()
        } else {
            tasks
                .filter { effectiveProjectId(db, it) in projectIds }
                .groupBy { effectiveProjectId(db, it).orEmpty() }
        }
    }
    val nestedIds = remember(nestedByProject) {
        nestedByProject.values.flatten().map { it.id }.toSet()
    }
    val remaining = remember(tasks, nestedIds) {
        if (nestedIds.isEmpty()) tasks else tasks.filter { it.id !in nestedIds }
    }
    val sections = remember(remaining, perspective) {
        if (perspective.groupBy == "none") {
            taskSections(remaining, perspective.sort).map { it.label to it.tasks }
        } else {
            val map = LinkedHashMap<String, MutableList<TaskView>>()
            remaining.forEach { task ->
                val label = groupLabel(db, task, perspective.groupBy)
                map.getOrPut(label) { mutableListOf() }.add(task)
            }
            map.map { it.key to it.value.toList() }
        }
    }
    val projectBlocks = remember(projects, perspective.projectGroupBy, db) {
        when (perspective.projectGroupBy) {
            "none" -> emptyList()
            "project" -> projects.map { null to listOf(it) }
            else -> projectGroupBlocks(db, projects, perspective.projectGroupBy)
                .map { it.title to it.projects }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        if (perspective.description.isNotBlank()) {
            Text(
                text = perspective.description,
                style = MaterialTheme.typography.bodySmall,
                color = colors.faint,
                modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 10.dp, bottom = 2.dp),
            )
        }
        if (tasks.isEmpty() && projects.isEmpty()) {
            Box(
                modifier = Modifier.fillMaxWidth().weight(1f),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "No tasks match this perspective.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                )
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(bottom = 100.dp),
            ) {
                if (projects.isNotEmpty()) {
                    if (perspective.projectGroupBy == "none") {
                        item(key = "saved-projects-header") { SectionLabel("Projects") }
                        items(projects, key = { "saved-project-${it.id}" }) { project ->
                            ForecastProjectRow(project = project, onOpen = { onProject(project) })
                        }
                    } else {
                        projectBlocks.forEachIndexed { blockIndex, (title, blockProjects) ->
                            if (title != null) {
                                item(key = "saved-project-block-$blockIndex-$title") {
                                    SectionLabel(title)
                                }
                            }
                            blockProjects.forEach { project ->
                                item(key = "saved-project-${project.id}") {
                                    ForecastProjectRow(
                                        project = project,
                                        onOpen = { onProject(project) },
                                    )
                                }
                                val nested = nestedByProject[project.id].orEmpty()
                                items(nested, key = { "saved-nested-${it.id}" }) { task ->
                                    TaskTreeItem(
                                        task = task,
                                        children = children,
                                        pending = task.id in pending,
                                        swipeActions = swipeActions,
                                        depth = 1,
                                        onToggle = onToggle,
                                        onTrash = onTrash,
                                        onClick = onClick,
                                    )
                                }
                            }
                        }
                    }
                }
                sections.forEach { (label, items) ->
                    if (label != null) {
                        item(key = "section-$label") { SectionLabel(label) }
                    }
                    items(items) { task ->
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
}

// ---------------------------------------------------------------------------
// Project rows in saved views

fun matchingProjects(db: Db, perspective: PerspectiveDto): List<ProjectDto> {
    val matched = db.projects.values.filter { project ->
        if (project.isArchived) return@filter false
        if (!perspective.showCompleted && (project.status == "done" || project.status == "dropped")) {
            return@filter false
        }
        matchesProjectFilter(db, project, perspective.filter)
    }
    return sortProjects(db, matched, perspective.projectSort)
}

/// Projects in the library outline order (root and folder child orders).
fun Db.projectsInLibraryOrder(): List<ProjectDto> {
    val result = mutableListOf<ProjectDto>()
    val visited = mutableSetOf<String>()
    fun visit(element: JsonElement) {
        val node = element as? JsonObject ?: return
        val kind = node.text("kind")
        val id = node.text("id") ?: return
        when (kind) {
            "project" -> projects[id]?.let {
                if (visited.add(it.id)) result.add(it)
            }
            "folder" -> {
                if (!visited.add("folder:$id")) return
                folders[id]?.childOrder?.forEach(::visit)
            }
        }
    }
    root.forEach(::visit)
    projects.values
        .filter { it.id !in visited }
        .sortedBy { it.name.lowercase() }
        .forEach { result.add(it) }
    return result
}

fun sortProjects(db: Db, projects: List<ProjectDto>, sort: String): List<ProjectDto> {
    if (sort == "manual") {
        val order = db.projectsInLibraryOrder().withIndex().associate { it.value.id to it.index }
        return projects.sortedBy { order[it.id] ?: Int.MAX_VALUE }
    }
    fun instant(value: String?): Instant? =
        value?.let { runCatching { Instant.parse(it) }.getOrNull() }
    fun stamp(value: StampDto?): Instant? =
        value?.let { runCatching { Instant.parse(it.at) }.getOrNull() }
    fun reviewDate(project: ProjectDto): LocalDate? =
        project.nextReview?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    fun <T : Comparable<T>> ascending(selector: (ProjectDto) -> T?): Comparator<ProjectDto> =
        Comparator { left, right ->
            val l = selector(left)
            val r = selector(right)
            when {
                l == null && r == null -> 0
                l == null -> 1
                r == null -> -1
                else -> l.compareTo(r)
            }
        }
    fun <T : Comparable<T>> descending(selector: (ProjectDto) -> T?): Comparator<ProjectDto> =
        Comparator { left, right ->
            val l = selector(left)
            val r = selector(right)
            when {
                l == null && r == null -> 0
                l == null -> 1
                r == null -> -1
                else -> r.compareTo(l)
            }
        }
    val comparator: Comparator<ProjectDto> = when (sort) {
        "name" -> compareBy { it.name.lowercase() }
        "due" -> ascending { stamp(it.due) }.thenBy { it.name.lowercase() }
        "defer" -> ascending { stamp(it.defer) }.thenBy { it.name.lowercase() }
        "planned" -> ascending { stamp(it.planned) }.thenBy { it.name.lowercase() }
        "next_review" -> ascending { reviewDate(it) }.thenBy { it.name.lowercase() }
        "created" -> ascending { instant(it.createdAt) }.thenBy { it.name.lowercase() }
        "added_date" -> descending { instant(it.createdAt) }.thenBy { it.name.lowercase() }
        "changed_date" -> descending { instant(it.modifiedAt) }.thenBy { it.name.lowercase() }
        "dropped_date" -> descending { instant(it.droppedAt) }.thenBy { it.name.lowercase() }
        "flagged" -> compareByDescending<ProjectDto> { it.flagged }
            .thenBy { it.name.lowercase() }
        else -> ascending { it.name.lowercase() }
    }
    return projects.sortedWith(comparator)
}

data class ProjectGroupBlock(
    val title: String,
    val order: Long,
    val projects: List<ProjectDto>,
)

private fun humanGroupDate(date: LocalDate, today: LocalDate): String {
    val relative = java.time.temporal.ChronoUnit.DAYS.between(today, date).toInt()
    val monthDay = DateTimeFormatter.ofPattern("MMM d", Locale.getDefault())
    val weekday = DateTimeFormatter.ofPattern("EEEE", Locale.getDefault())
    return when {
        relative == -1 -> "Yesterday"
        relative == 0 -> "Today"
        relative == 1 -> "Tomorrow"
        relative in 2..6 -> date.format(weekday)
        relative < -1 -> "${date.format(monthDay)} (${-relative}d ago)"
        relative in 7..13 -> "${date.format(weekday)} ${date.format(monthDay)}"
        date.year == today.year -> date.format(monthDay)
        else -> "${date.format(monthDay)}, ${date.year}"
    }
}

private fun Db.folderOrderMap(): Map<String, Long> {
    val order = LinkedHashMap<String, Long>()
    var next = 0L
    fun visit(element: JsonElement) {
        val node = element as? JsonObject ?: return
        val id = node["id"] as? JsonPrimitive ?: return
        val key = id.content
        when (node.text("kind")) {
            "folder" -> {
                if (!order.containsKey(key)) order[key] = next++
                (node["child_order"] as? JsonArray)?.forEach(::visit)
            }
            "project" -> Unit
        }
    }
    root.forEach(::visit)
    return order
}
/** Bucket matched projects the way the Mac and CLI project grouping does. */
fun projectGroupBlocks(
    db: Db?,
    projects: List<ProjectDto>,
    groupBy: String,
    today: LocalDate = LocalDate.now(),
): List<ProjectGroupBlock> {
    if (groupBy == "none" || groupBy == "project") return emptyList()
    val folderOrder = db?.folderOrderMap().orEmpty()
    val buckets = LinkedHashMap<String, Triple<String, Long, MutableList<ProjectDto>>>()
    projects.forEach { project ->
        val (key, title, order) = projectGroupKey(db, project, groupBy, today, folderOrder)
        val entry = buckets.getOrPut(key) { Triple(title, order, mutableListOf()) }
        entry.third.add(project)
    }
    return buckets.values
        .map { ProjectGroupBlock(it.first, it.second, it.third.toList()) }
        .sortedWith(compareBy<ProjectGroupBlock> { it.order }.thenBy { it.title.lowercase() })
}

private fun projectGroupKey(
    db: Db?,
    project: ProjectDto,
    groupBy: String,
    today: LocalDate,
    folderOrder: Map<String, Long>,
): Triple<String, String, Long> {
    fun dateGroup(
        value: LocalDate?,
        prefix: String,
        missing: String,
        reverse: Boolean = false,
    ): Triple<String, String, Long> {
        if (value == null) {
            return Triple("$prefix:none", missing, Long.MAX_VALUE / 2)
        }
        val relative = java.time.temporal.ChronoUnit.DAYS.between(today, value)
        val order = if (reverse) -relative else relative
        return Triple(
            "$prefix:$value",
            humanGroupDate(value, today),
            order,
        )
    }
    fun stampDate(value: StampDto?): LocalDate? =
        value?.local()?.toLocalDate()
    fun instantDate(value: String?): LocalDate? =
        value?.let {
            runCatching { Instant.parse(it).atZone(ZoneId.systemDefault()).toLocalDate() }.getOrNull()
        }
    return when (groupBy) {
        "folder" -> {
            val path = db?.folderPath(project.folder).orEmpty()
            if (path.isEmpty()) {
                Triple("no-folder", "No Folder", Long.MAX_VALUE / 2)
            } else {
                val order = project.folder?.let { folderOrder[it] }
                    ?: (Long.MAX_VALUE / 2 - 1)
                Triple("folder:${project.folder}", path, order)
            }
        }
        "due_date" -> dateGroup(stampDate(project.due), "due", "No Due Date")
        "defer_date" -> dateGroup(stampDate(project.defer), "defer", "No Defer Date")
        "planned_date" -> dateGroup(stampDate(project.planned), "planned", "No Planned Date")
        "next_review" -> dateGroup(
            project.nextReview?.let { runCatching { LocalDate.parse(it) }.getOrNull() },
            "review",
            "No Review Date",
        )
        "added_date" -> dateGroup(instantDate(project.createdAt), "added", "No Added Date", reverse = true)
        "changed_date" -> dateGroup(instantDate(project.modifiedAt), "changed", "No Changed Date", reverse = true)
        else -> Triple("all", "Projects", 0)
    }
}
private fun matchesProjectFilter(db: Db, project: ProjectDto, filter: JsonElement?): Boolean {
    if (filter == null) return true
    return matchesProjectNode(db, project, filter)
}

private fun matchesProjectNode(db: Db, project: ProjectDto, element: JsonElement): Boolean {
    val node = element as? JsonObject ?: return true
    val children = (node["nodes"] as? JsonArray)?.filterNot(::ignorable) ?: emptyList()
    return when (node.text("type")) {
        "all" -> children.all { matchesProjectNode(db, project, it) }
        "any" -> children.any { matchesProjectNode(db, project, it) }
        "none" -> children.none { matchesProjectNode(db, project, it) }
        "not" -> (node["node"] as? JsonElement)?.let { !matchesProjectNode(db, project, it) } ?: true
        "comment", "disabled" -> true
        "condition" -> {
            val condition = node["condition"] as? JsonObject ?: return true
            matchesProjectCondition(db, project, condition)
        }
        else -> true
    }
}

private fun matchesProjectCondition(db: Db, project: ProjectDto, condition: JsonObject): Boolean {
    val today = LocalDate.now()
    val now = java.time.ZonedDateTime.now()
    return when (condition.text("type")) {
        "text" -> {
            val needle = condition.text("value").orEmpty().trim().lowercase()
            needle.isBlank() ||
                project.name.lowercase().contains(needle) ||
                project.notes.lowercase().contains(needle)
        }
        "search" -> {
            val parts = mutableListOf(project.name, project.notes)
            db.folderPath(project.folder).takeIf { it.isNotEmpty() }?.let { parts.add(it) }
            project.tags.forEach { id -> db.tags[id]?.name?.let { parts.add(it) } }
            val haystack = parts.joinToString("\n").lowercase()
            stringList(condition, "terms").all { term ->
                term.isBlank() || haystack.contains(term.trim().lowercase())
            }
        }
        "project" -> project.id == condition.text("id")
        "folder" -> {
            val folder = condition.text("id") ?: return true
            val includeChildren = condition.boolean("include_children") ?: false
            folderContains(db, project.folder, folder, includeChildren)
        }
        "tag" -> {
            val tagId = condition.text("id") ?: return true
            val includeChildren = condition.boolean("include_children") ?: false
            val wanted = tagIds(db, tagId, includeChildren)
            project.tags.any { it in wanted }
        }
        "in_inbox" -> false
        "flagged" -> project.flagged == (condition.boolean("value") ?: true)
        "priority" -> false
        "status" -> when (condition.text("value")) {
            "any" -> true
            "completed" -> project.status == "done"
            "available" -> projectIsAvailable(db, project)
            "blocked" -> false
            "deferred" -> project.defer?.local()?.isAfter(now) == true
            else -> true
        }
        "due" -> windowMatches(project.due?.local()?.toLocalDate(), condition.text("window"), today)
        "deferred" -> windowMatches(project.defer?.local()?.toLocalDate(), condition.text("window"), today)
        "planned" -> windowMatches(project.planned?.local()?.toLocalDate(), condition.text("window"), today)
        "has_repeat" -> false
        "fullscreen_reminder" -> project.fullscreenReminder == (condition.boolean("value") ?: true)
        "estimate", "estimate_less_than" -> false
        "has_estimate" -> false
        "status_kind" -> when (condition.text("value")) {
            "flagged" -> project.flagged
            "due_soon" -> {
                if (project.status == "done" || project.status == "dropped") {
                    false
                } else {
                    val days = db.settings.dueSoonDays.toLong()
                    val due = project.due?.local()?.toLocalDate()
                    due != null && !due.isAfter(today.plusDays(days))
                }
            }
            else -> true
        }
        "availability" -> when (condition.text("value")) {
            "first_available", "available" -> projectIsAvailable(db, project)
            "remaining" -> project.status == "active" || project.status == "on_hold"
            "completed" -> project.status == "done"
            "dropped" -> project.status == "dropped"
            else -> true
        }
        "has_date" -> {
            val field = condition.text("field") ?: return true
            val expected = condition.boolean("value") ?: true
            (projectDateFor(project, field) != null) == expected
        }
        "date_range" -> {
            val field = condition.text("field") ?: return true
            val range = condition["range"] as? JsonObject ?: return true
            projectDateFor(project, field)?.let { rangeMatches(it, range, today) } == true
        }
        "is_untagged" -> {
            val expected = condition.boolean("value") ?: true
            project.tags.isEmpty() == expected
        }
        "tag_status" -> {
            val value = condition.text("value")
            project.tags.any { tagId ->
                val status = db.tags[tagId]?.status
                when (value) {
                    "active_or_on_hold" -> status in listOf("available", "on_hold")
                    "on_hold" -> status == "on_hold"
                    "dropped" -> status == "dropped"
                    "active_with_available_actions" -> status == "available" &&
                        projectTagHasAvailableAction(db, tagId)
                    "active_with_no_available_actions" -> status == "available" &&
                        !projectTagHasAvailableAction(db, tagId)
                    else -> true
                }
            }
        }
        "tags_any" -> {
            val ids = stringList(condition, "ids")
            val includeChildren = condition.boolean("include_children") ?: false
            val wanted = ids.flatMap { tagIds(db, it, includeChildren) }.toSet()
            project.tags.any { it in wanted }
        }
        "tags_all" -> {
            val ids = stringList(condition, "ids")
            if (ids.isEmpty()) return true
            val includeChildren = condition.boolean("include_children") ?: false
            val wanted = ids.flatMap { tagIds(db, it, includeChildren) }.toSet()
            wanted.all { it in project.tags }
        }
        "item_kind" -> when (condition.text("value")) {
            "project", "project_or_group" -> true
            "group", "not_project_or_group" -> false
            else -> true
        }
        "in_single_actions_list" -> project.kind == "single_actions"
        "project_status" -> when (condition.text("value")) {
            "active" -> project.status == "active"
            "active_or_on_hold" -> project.status == "active" || project.status == "on_hold"
            "on_hold" -> project.status == "on_hold"
            "completed" -> project.status == "done"
            "dropped" -> project.status == "dropped"
            "active_with_no_remaining_actions" -> project.status == "active" &&
                db.tasks.values.none { task ->
                    !task.completed && task.trashedAt == null &&
                        db.effectiveProject(task)?.id == project.id
                }
            "active_with_future_defer" -> project.status == "active" &&
                project.defer?.local()?.isAfter(now) == true
            else -> true
        }
        "within" -> {
            val projectId = condition.text("project")
            val folder = condition.text("folder")
            val includeChildren = condition.boolean("include_children") ?: false
            when {
                projectId != null -> project.id == projectId
                folder != null -> folderContains(db, project.folder, folder, includeChildren)
                else -> true
            }
        }
        else -> true
    }
}

private fun projectIsAvailable(db: Db, project: ProjectDto): Boolean {
    if (project.status != "active" || project.isArchived) return false
    if (project.defer?.local()?.isAfter(java.time.ZonedDateTime.now()) == true) return false
    val active = db.taskViews().filter { view ->
        db.tasks[view.id]?.let { db.effectiveProject(it)?.id } == project.id
    }
    val hasAvailable = active.any { db.isAvailableNow(it) }
    if (project.kind == "single_actions") return hasAvailable
    return active.isEmpty() || hasAvailable
}

private fun projectTagHasAvailableAction(db: Db, tagId: String): Boolean {
    val wanted = tagIds(db, tagId, true)
    return db.taskViews().any { view ->
        view.effectiveTagIds.any { it in wanted } && db.isAvailableNow(view)
    }
}

private fun projectDateFor(project: ProjectDto, field: String): LocalDate? = when (field) {
    "due" -> project.due?.local()?.toLocalDate()
    "planned" -> project.planned?.local()?.toLocalDate()
    "defer" -> project.defer?.local()?.toLocalDate()
    "completed" -> (project.completedAt ?: project.modifiedAt.takeIf { project.status == "done" })
        ?.let(::parseDate)
    "dropped" -> (project.droppedAt ?: project.modifiedAt.takeIf { project.status == "dropped" })
        ?.let(::parseDate)
    "added" -> project.createdAt.takeIf { it.isNotBlank() }?.let(::parseDate)
    "changed" -> project.modifiedAt.takeIf { it.isNotBlank() }?.let(::parseDate)
    else -> null
}

fun boardMatchesFilter(db: Db?, task: TaskView, filter: JsonElement?): Boolean =
    matchesFilter(db, task, filter)

private fun matchesFilter(db: Db?, task: TaskView, filter: JsonElement?): Boolean {
    if (filter == null) return true
    return matchesNode(db, task, filter)
}

private fun ignorable(element: JsonElement): Boolean {
    val node = element as? JsonObject ?: return false
    return node.text("type") == "comment" || node.text("type") == "disabled"
}

private fun matchesNode(db: Db?, task: TaskView, element: JsonElement): Boolean {
    val node = element as? JsonObject ?: return true
    val children = (node["nodes"] as? JsonArray)?.filterNot(::ignorable) ?: emptyList()
    return when (node.text("type")) {
        "all" -> children.all { matchesNode(db, task, it) }
        "any" -> children.any { matchesNode(db, task, it) }
        "none" -> children.none { matchesNode(db, task, it) }
        "not" -> (node["node"] as? JsonElement)?.let { !matchesNode(db, task, it) } ?: true
        "comment", "disabled" -> true
        "condition" -> {
            val condition = node["condition"] as? JsonObject ?: return true
            matchesCondition(db, task, condition)
        }
        else -> true
    }
}

private fun matchesCondition(db: Db?, task: TaskView, condition: JsonObject): Boolean {
    val today = LocalDate.now()
    val due = task.effectiveDue?.local()?.toLocalDate()
    val dto = db?.tasks?.get(task.id)
    return when (condition.text("type")) {
        "text" -> {
            val needle = condition.text("value").orEmpty().lowercase()
            needle.isBlank() || searchText(db, task).contains(needle)
        }
        "search" -> {
            val haystack = searchText(db, task)
            val terms = stringList(condition, "terms")
            terms.all { it.isBlank() || haystack.contains(it.lowercase()) }
        }
        "project" -> effectiveProjectId(db, task) == condition.text("id")
        "folder" -> {
            val folder = condition.text("id") ?: return true
            val includeChildren = condition.boolean("include_children") ?: false
            folderContains(db, effectiveProjectId(db, task)?.let { db?.projects?.get(it)?.folder }, folder, includeChildren)
        }
        "tag" -> {
            val tagId = condition.text("id") ?: return true
            val includeChildren = condition.boolean("include_children") ?: false
            val wanted = tagIds(db, tagId, includeChildren)
            task.effectiveTagIds.any { it in wanted }
        }
        "in_inbox" -> effectiveProjectId(db, task) == null
        "flagged" -> task.flagged == (condition.boolean("value") ?: true)
        "priority" -> task.priority == condition.text("value")
        "status" -> when (condition.text("value")) {
            "completed" -> task.completed
            "available" -> db?.isAvailableNow(task) ?: (!task.completed && task.blockedByTag == null)
            "blocked" -> !task.completed && (db?.let { !it.isAvailableNow(task) } ?: (task.blockedByTag != null))
            "deferred" -> task.effectiveDefer?.local()?.isAfter(java.time.ZonedDateTime.now()) == true
            else -> true
        }
        "due" -> windowMatches(due, condition.text("window"), today)
        "deferred" -> windowMatches(task.effectiveDefer?.local()?.toLocalDate(), condition.text("window"), today)
        "planned" -> windowMatches(task.effectivePlanned?.local()?.toLocalDate(), condition.text("window"), today)
        "has_repeat" -> {
            val expected = condition.boolean("value") ?: true
            (dto?.repeat != null) == expected
        }
        "fullscreen_reminder" -> {
            val expected = condition.boolean("value") ?: true
            val data = db ?: return false
            val taskDto = data.tasks[task.id] ?: return false
            // Match the Mac rule: a mark only counts when it has a due or
            // explicit reminder time to fire.
            val effective = data.wantsFullscreenReminder(taskDto) &&
                data.reminderStamp(taskDto) != null
            effective == expected
        }
        "estimate" -> {
            val minutes = task.estimateMin ?: return false
            val min = condition.number("min_minutes")
            val max = condition.number("max_minutes")
            (min == null || minutes >= min) && (max == null || minutes <= max)
        }
        "status_kind" -> when (condition.text("value")) {
            "flagged" -> task.flagged
            "due_soon" -> {
                val days = db?.settings?.dueSoonDays ?: 2
                !task.completed && projectStatus(db, task) !in listOf("done", "dropped") &&
                    due != null && !due.isAfter(today.plusDays(days.toLong()))
            }
            else -> true
        }
        "availability" -> when (condition.text("value")) {
            "available" -> db?.isAvailableNow(task) ?: false
            "first_available" -> db?.let { it.isAvailableNow(task) && it.isFirstAvailable(task) } ?: false
            "remaining" -> !task.completed && projectStatus(db, task) !in listOf("done", "dropped")
            "completed" -> task.completed ||
                projectStatus(db, task) == "done"
            "dropped" -> projectStatus(db, task) == "dropped"
            else -> true
        }
        "has_estimate" -> {
            val expected = condition.boolean("value") ?: true
            (task.estimateMin != null) == expected
        }
        "estimate_less_than" -> {
            val limit = condition.number("minutes") ?: return true
            task.estimateMin?.let { it < limit } == true
        }
        "estimate_greater_than" -> {
            val limit = condition.number("minutes") ?: return true
            task.estimateMin?.let { it > limit } == true
        }
        "has_date" -> {
            val field = condition.text("field") ?: return true
            val expected = condition.boolean("value") ?: true
            (dateFor(task, field) != null) == expected
        }
        "date_range" -> {
            val field = condition.text("field") ?: return true
            val range = condition["range"] as? JsonObject ?: return true
            dateFor(task, field)?.let { rangeMatches(it, range, today) } == true
        }
        "is_untagged" -> {
            val expected = condition.boolean("value") ?: true
            effectiveTagIds(db, task).isEmpty() == expected
        }
        "tag_status" -> when (condition.text("value")) {
            "active_or_on_hold" -> effectiveTagIds(db, task).any {
                db?.tags?.get(it)?.status in listOf("available", "on_hold")
            }
            "on_hold" -> effectiveTagIds(db, task).any { db?.tags?.get(it)?.status == "on_hold" }
            "dropped" -> effectiveTagIds(db, task).any { db?.tags?.get(it)?.status == "dropped" }
            "active_with_available_actions" -> effectiveTagIds(db, task).any { tagId ->
                db?.tags?.get(tagId)?.status == "available" && tagHasAvailableAction(db, tagId, task)
            }
            "active_with_no_available_actions" -> effectiveTagIds(db, task).any { tagId ->
                db?.tags?.get(tagId)?.status == "available" && !tagHasAvailableAction(db, tagId, task)
            }
            else -> true
        }
        "tags_any" -> {
            val ids = stringList(condition, "ids")
            val includeChildren = condition.boolean("include_children") ?: false
            val wanted = ids.flatMap { tagIds(db, it, includeChildren) }.toSet()
            effectiveTagIds(db, task).any { it in wanted }
        }
        "tags_all" -> {
            val ids = stringList(condition, "ids")
            if (ids.isEmpty()) return true
            val includeChildren = condition.boolean("include_children") ?: false
            val tagged = effectiveTagIds(db, task)
            val wanted = ids.flatMap { id -> tagIds(db, id, includeChildren) }.toSet()
            wanted.all { it in tagged }
        }
        "item_kind" -> {
            val group = hasChildren(db, task)
            when (condition.text("value")) {
                "project" -> false
                "group" -> group
                "project_or_group" -> group
                "not_project_or_group" -> !group
                else -> true
            }
        }
        "in_single_actions_list" -> {
            val project = effectiveProjectId(db, task)?.let { db?.projects?.get(it) }
            project?.kind == "single_actions"
        }
        "project_status" -> {
            val status = projectStatus(db, task)
            when (condition.text("value")) {
                "active" -> status == "active"
                "active_or_on_hold" -> status == "active" || status == "on_hold"
                "on_hold" -> status == "on_hold"
                "completed" -> status == "done"
                "dropped" -> status == "dropped"
                "active_with_no_remaining_actions" -> {
                    val targetProject = effectiveProjectId(db, task)
                    status == "active" && db?.tasks?.values?.none {
                        !it.completed && it.trashedAt == null &&
                            db.effectiveProject(it)?.id == targetProject
                    } == true
                }
                "active_with_future_defer" -> {
                    val project = effectiveProjectId(db, task)?.let { db?.projects?.get(it) }
                    status == "active" && project?.defer?.local()?.isAfter(java.time.ZonedDateTime.now()) == true
                }
                else -> true
            }
        }
        "within" -> {
            val project = condition.text("project")
            val folder = condition.text("folder")
            val includeChildren = condition.boolean("include_children") ?: false
            when {
                project != null -> effectiveProjectId(db, task) == project
                folder != null -> folderContains(
                    db,
                    effectiveProjectId(db, task)?.let { db?.projects?.get(it)?.folder },
                    folder,
                    includeChildren,
                )
                else -> true
            }
        }
        else -> true
    }
}

private fun stringList(condition: JsonObject, key: String): List<String> =
    (condition[key] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.content } ?: emptyList()

private fun effectiveProjectId(db: Db?, task: TaskView): String? {
    val dto = db?.tasks?.get(task.id)
    if (dto != null && db != null) return db.effectiveProject(dto)?.id
    var parent = task.parent
    var guard = 0
    while (parent != null && guard < 64) {
        val ancestor = db?.tasks?.get(parent) ?: break
        ancestor.project?.let { return it }
        parent = ancestor.parent
        guard += 1
    }
    return task.projectId
}

private fun effectiveTagIds(db: Db?, task: TaskView): Set<String> {
    if (task.effectiveTagIds.isNotEmpty()) return task.effectiveTagIds.toSet()
    val dto = db?.tasks?.get(task.id) ?: return task.tags.toSet()
    return db.effectiveTagIds(dto)
}

private fun projectStatus(db: Db?, task: TaskView): String? =
    effectiveProjectId(db, task)?.let { db?.projects?.get(it)?.status }

private fun hasChildren(db: Db?, task: TaskView): Boolean =
    db?.tasks?.values?.any { it.parent == task.id } == true

private fun tagIds(db: Db?, root: String, includeChildren: Boolean): Set<String> {
    if (db == null) return emptySet()
    val ids = mutableSetOf(root)
    if (includeChildren) {
        var changed = true
        while (changed) {
            changed = false
            db.tags.values.forEach { tag ->
                if (tag.parent in ids && ids.add(tag.id)) changed = true
            }
        }
    }
    return ids
}

private fun tagHasAvailableAction(db: Db?, root: String, task: TaskView): Boolean {
    val data = db ?: return false
    val wanted = tagIds(data, root, true)
    return data.taskViews().any { candidate ->
        candidate.effectiveTagIds.any { it in wanted } && data.isAvailableNow(candidate)
    }
}

private fun searchText(db: Db?, task: TaskView): String {
    val dto = db?.tasks?.get(task.id)
    if (db != null && dto != null) return db.searchText(dto)
    val parts = mutableListOf(task.title, task.notes)
    task.projectName?.let { parts.add(it) }
    task.effectiveTags.takeIf { it.isNotEmpty() }?.let { parts.addAll(it) } ?: parts.addAll(task.tags)
    var parent = task.parent
    var guard = 0
    while (parent != null && guard < 64) {
        val ancestor = db?.tasks?.get(parent) ?: break
        parts.add(ancestor.title)
        parent = ancestor.parent
        guard += 1
    }
    return parts.joinToString("\n").lowercase()
}

private fun dateFor(task: TaskView, field: String): LocalDate? = when (field) {
    "due" -> task.effectiveDue?.local()?.toLocalDate()
    "planned" -> task.effectivePlanned?.local()?.toLocalDate()
    "defer" -> task.effectiveDefer?.local()?.toLocalDate()
    "latest_start" -> latestStartFor(task)
    "completed" -> task.completedAt?.let { parseDate(it) }
    "added" -> parseDate(task.createdAt)
    "changed" -> parseDate(task.modifiedAt)
    else -> null
}

private fun latestStartFor(task: TaskView): LocalDate? {
    val due = task.effectiveDue ?: return null
    val estimate = task.estimateMin ?: return null
    val local = due.local() ?: return null
    val anchor = if (due.hasTime) local else local.toLocalDate().atTime(9, 0).atZone(local.zone)
    return anchor.minusMinutes(estimate.toLong()).toLocalDate()
}

private fun parseDate(value: String): LocalDate? =
    runCatching { java.time.Instant.parse(value).atZone(ZoneId.systemDefault()).toLocalDate() }.getOrNull()

private fun rangeMatches(date: LocalDate, range: JsonObject, today: LocalDate): Boolean {
    val mode = range.text("type") ?: return true
    fun parse(text: String?): LocalDate? =
        text?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    return when (mode) {
        "on" -> parse(range.text("date"))?.let { date == it } ?: false
        "yesterday" -> date == today.minusDays(1)
        "today" -> date == today
        "tomorrow" -> date == today.plusDays(1)
        "in_past" -> {
            val amount = (range.number("amount") ?: 0).coerceIn(-100_000, 100_000)
            val shift = shiftDate(today, amount, range.text("unit"))
            !date.isBefore(shift) && !date.isAfter(today)
        }
        "in_next" -> {
            val amount = (range.number("amount") ?: 0).coerceIn(-100_000, 100_000)
            val shift = shiftDate(today, amount, range.text("unit"))
            !date.isBefore(today) && !date.isAfter(shift)
        }
        "between" -> {
            val from = parse(range.text("from"))
            val to = parse(range.text("to"))
            (from == null || !date.isBefore(from)) && (to == null || !date.isAfter(to))
        }
        else -> true
    }
}

private fun shiftDate(today: LocalDate, amount: Int, unit: String?): LocalDate = when (unit) {
    "hours" -> today.plusDays((amount / 24L))
    "weeks" -> today.plusWeeks(amount.toLong())
    "months" -> today.plusMonths(amount.toLong())
    "years" -> today.plusYears(amount.toLong())
    else -> today.plusDays(amount.toLong())
}

private fun windowMatches(date: LocalDate?, window: String?, today: LocalDate): Boolean {
    if (window == null) return true
    return when (window) {
        "overdue" -> date != null && date.isBefore(today)
        "today" -> date == today
        "tomorrow" -> date == today.plusDays(1)
        "next_7_days" -> date != null && !date.isBefore(today) && !date.isAfter(today.plusDays(7))
        "next_30_days" -> date != null && !date.isBefore(today) && !date.isAfter(today.plusDays(30))
        "later" -> date == null || date.isAfter(today)
        "no_date" -> date == null
        else -> true
    }
}

private fun folderContains(db: Db?, folder: String?, target: String, includeChildren: Boolean): Boolean {
    if (folder == null) return false
    if (!includeChildren) return folder == target
    var current: String? = folder
    while (current != null) {
        if (current == target) return true
        current = db?.folders?.get(current)?.parent
    }
    return false
}

private fun tagNames(db: Db?, root: String, includeChildren: Boolean): Set<String> {
    if (db == null) return emptySet()
    val ids = mutableSetOf(root)
    if (includeChildren) {
        var changed = true
        while (changed) {
            changed = false
            db.tags.values.forEach { tag ->
                if (tag.parent in ids && ids.add(tag.id)) changed = true
            }
        }
    }
    return ids.mapNotNull { db.tags[it]?.name }.toSet()
}

fun sortTasks(tasks: List<TaskView>, sort: String): List<TaskView> {
    val comparator: Comparator<TaskView> = when (sort) {
        "due" -> compareBy<TaskView> { it.effectiveDue?.local()?.toLocalDate() ?: LocalDate.MAX }
            .thenBy { it.title.lowercase() }
        "latest_start" -> compareBy<TaskView> { task ->
            val due = task.effectiveDue ?: return@compareBy LocalDateTime.MAX
            val estimate = task.estimateMin ?: return@compareBy LocalDateTime.MAX
            val local = due.local() ?: return@compareBy LocalDateTime.MAX
            val anchor = if (due.hasTime) local else local.toLocalDate().atTime(9, 0).atZone(local.zone)
            anchor.minusMinutes(estimate.toLong()).toLocalDateTime()
        }.thenBy { it.title.lowercase() }
        "name" -> compareBy { it.title.lowercase() }
        "priority" -> compareBy<TaskView> {
            when (it.priority) {
                "high" -> 0
                "medium" -> 1
                "low" -> 2
                else -> 3
            }
        }.thenBy { it.title.lowercase() }
        "flagged" -> compareByDescending<TaskView> { it.flagged }.thenBy { it.title.lowercase() }
        "defer" -> compareBy<TaskView> { it.effectiveDefer?.local()?.toLocalDate() ?: LocalDate.MAX }
            .thenBy { it.title.lowercase() }
        "estimate" -> compareBy<TaskView> { it.estimateMin ?: Int.MAX_VALUE }
            .thenBy { it.title.lowercase() }
        "created" -> compareBy<TaskView> { it.createdAt }.thenBy { it.title.lowercase() }
        "completed_at" -> compareByDescending<TaskView> { it.completedAt.orEmpty() }
            .thenBy { it.title.lowercase() }
        else -> return tasks
    }
    return tasks.sortedWith(comparator)
}

fun groupLabel(db: Db?, task: TaskView, group: String): String {
    val due = task.effectiveDue?.local()?.toLocalDate()
    val defer = task.effectiveDefer?.local()?.toLocalDate()
    val today = LocalDate.now()
    return when (group) {
        "project" -> task.projectName ?: "No project"
        "tag" -> task.effectiveTags.firstOrNull()?.let { "#$it" } ?: "No tag"
        "folder" -> task.projectId
            ?.let { db?.projects?.get(it)?.folder }
            ?.let { db?.folders?.get(it)?.name }
            ?: "No folder"
        "due_date" -> when {
            due == null -> "No date"
            due.isBefore(today) -> "Overdue"
            due == today -> "Today"
            due == today.plusDays(1) -> "Tomorrow"
            else -> due.format(DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()))
        }
        "defer_date" -> when {
            defer == null -> "No defer date"
            defer.isBefore(today) -> "Earlier"
            defer == today -> "Today"
            defer == today.plusDays(1) -> "Tomorrow"
            else -> defer.format(DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()))
        }
        "flagged" -> if (task.flagged) "Flagged" else "Not flagged"
        "estimate" -> {
            val minutes = task.estimateMin
            when {
                minutes == null -> "No estimate"
                minutes < 15 -> "Under 15m"
                minutes <= 30 -> "15–30m"
                minutes <= 60 -> "30m–1h"
                minutes <= 120 -> "1–2h"
                else -> "Over 2h"
            }
        }
        else -> "Tasks"
    }
}

fun sortOptionLabel(sort: String): String = when (sort) {
    "due" -> "Due"
    "latest_start" -> "Latest Start"
    "defer" -> "Defer"
    "name" -> "Name"
    "priority" -> "Priority"
    "flagged" -> "Flagged"
    "estimate" -> "Estimate"
    "created" -> "Created"
    "completed_at" -> "Completed"
    else -> "Manual"
}

val sortOptions: List<String> = listOf(
    "manual", "due", "defer", "latest_start", "name", "priority", "flagged",
    "estimate", "created", "completed_at",
)

val perspectiveProjectGroupOptions: List<Pair<String, String>> = listOf(
    "none" to "None",
    "project" to "Project",
    "folder" to "Folder",
    "due_date" to "Due date",
    "defer_date" to "Defer date",
    "planned_date" to "Planned date",
    "next_review" to "Next review",
    "added_date" to "Added",
    "changed_date" to "Changed",
)

val perspectiveProjectSortOptions: List<Pair<String, String>> = listOf(
    "manual" to "Manual",
    "name" to "Name",
    "due" to "Due",
    "defer" to "Defer",
    "planned" to "Planned",
    "next_review" to "Next review",
    "created" to "Created",
    "added_date" to "Added",
    "changed_date" to "Changed",
    "dropped_date" to "Dropped",
)

/// Groupings offered by a project page. Projects are already one container, so
/// a project grouping would be a single block and is left out.
val projectGroupOptions: List<Pair<String, String>> = listOf(
    "none" to "None",
    "due" to "Due date",
    "defer" to "Defer date",
    "priority" to "Priority",
    "tag" to "Tag",
    "flagged" to "Flagged",
    "estimate" to "Estimate",
    "created" to "Added",
    "completed" to "Completed",
)

/// Groupings shared by the built-in lists. Project and folder blocks only make
/// sense once there is more than one container in the list.
val builtinGroupOptions: List<Pair<String, String>> = listOf(
    "none" to "None",
    "project" to "Project",
    "folder" to "Folder",
    "tag" to "Tag",
    "due" to "Due date",
    "defer" to "Defer date",
    "priority" to "Priority",
    "flagged" to "Flagged",
    "estimate" to "Estimate",
    "created" to "Added",
    "completed" to "Completed",
)

fun groupOptionLabel(group: String): String =
    (builtinGroupOptions.firstOrNull { it.first == group }
        ?: projectGroupOptions.firstOrNull { it.first == group })
        ?.second
        ?: "None"

/// Shared header filters: a priority level and the Mac's First Available rule.
fun filterViewTasks(
    db: Db?,
    tasks: List<TaskView>,
    priority: String,
    availableOnly: Boolean,
): List<TaskView> {
    var out = tasks
    if (priority != "all") {
        out = out.filter { it.priority == priority }
    }
    if (availableOnly) {
        out = out.filter { task -> db?.isAvailableNow(task) ?: (task.blockedByTag == null) }
    }
    return out
}

/// Sections for a chosen grouping, falling back to date sections for a sort.
fun groupSections(
    db: Db?,
    tasks: List<TaskView>,
    group: String,
    sort: String,
): List<TaskSection> = when (group) {
    "none" -> taskSections(tasks, sort)
    "due" -> taskSections(tasks, "due")
    "defer" -> taskSections(tasks, "defer")
    "priority" -> taskSections(tasks, "priority")
    "created" -> taskSections(tasks, "created")
    "completed" -> taskSections(tasks, "completed_at")
    else -> {
        val map = LinkedHashMap<String, MutableList<TaskView>>()
        tasks.forEach { task ->
            map.getOrPut(groupLabel(db, task, group)) { mutableListOf() }.add(task)
        }
        map.map { TaskSection(it.key, it.value.toList()) }
    }
}

data class TaskSection(val label: String?, val tasks: List<TaskView>)

/// Date sections used when a task list is sorted by a date. Other sorts stay
/// as one flat run so their own order is not broken up by headings.
fun taskSections(tasks: List<TaskView>, sort: String): List<TaskSection> {
    if (sort == "priority") {
        val groups = LinkedHashMap<String, MutableList<TaskView>>()
        tasks.forEach { task ->
            val label = when (task.priority) {
                "high" -> "High priority"
                "medium" -> "Medium priority"
                "low" -> "Low priority"
                else -> "No priority"
            }
            groups.getOrPut(label) { mutableListOf() }.add(task)
        }
        return groups.map { TaskSection(it.key, it.value) }
    }
    if (sort !in setOf("due", "defer", "created", "completed_at")) {
        return listOf(TaskSection(null, tasks))
    }
    val today = LocalDate.now()
    val groups = LinkedHashMap<String, MutableList<TaskView>>()
    tasks.forEach { task ->
        val date = when (sort) {
            "due" -> task.effectiveDue?.local()?.toLocalDate()
            "defer" -> task.effectiveDefer?.local()?.toLocalDate()
            "created" -> isoDate(task.createdAt)
            "completed_at" -> isoDate(task.completedAt)
            else -> null
        }
        val label = when {
            date == null -> when (sort) {
                "due" -> "No due date"
                "defer" -> "No defer date"
                "completed_at" -> "No completion date"
                else -> "No date"
            }
            sort == "due" && date.isBefore(today) -> "Overdue"
            date == today -> "Today"
            date == today.minusDays(1) -> "Yesterday"
            date == today.plusDays(1) -> "Tomorrow"
            else -> date.format(DateTimeFormatter.ofPattern("EEE, d MMM", Locale.getDefault()))
        }
        groups.getOrPut(label) { mutableListOf() }.add(task)
    }
    return groups.map { TaskSection(it.key, it.value) }
}

private fun isoDate(value: String?): LocalDate? =
    value?.let {
        runCatching { Instant.parse(it).atZone(ZoneId.systemDefault()).toLocalDate() }.getOrNull()
    }
