package dev.flowlist.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.folderPath
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.UUID

sealed interface RuleNode {
    val id: String

    data class Group(
        override val id: String,
        val op: String,
        val children: List<RuleNode>,
    ) : RuleNode

    data class Condition(
        override val id: String,
        val condition: JsonObject,
    ) : RuleNode

    data class Comment(override val id: String, val text: String) : RuleNode

    /** Kept verbatim (turned-off or unknown rules) so opening a view never drops them. */
    data class Raw(
        override val id: String,
        val json: JsonElement,
        val label: String,
    ) : RuleNode
}

private fun newRuleId(): String = UUID.randomUUID().toString()

private fun ruleText(obj: JsonObject, key: String): String? =
    (obj[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

private fun ruleBool(obj: JsonObject, key: String): Boolean? =
    (obj[key] as? JsonPrimitive)?.content?.toBooleanStrictOrNull()

private fun ruleNumber(obj: JsonObject, key: String): Int? =
    (obj[key] as? JsonPrimitive)?.content?.toIntOrNull()

private val simpleConditionTypes = setOf(
    "text", "in_inbox", "flagged", "status", "project", "tag", "priority", "due", "deferred", "estimate",
)
private val simpleMultiTypes = setOf("project", "tag", "priority", "due", "deferred")

/** Parse a filter tree into editable rules. Unknown/turned-off nodes stay raw. */
fun parseRuleTree(filter: JsonElement?): RuleNode.Group {
    val parsed = filter?.let { parseRuleNode(it) }
    return when (parsed) {
        null -> RuleNode.Group(newRuleId(), "all", emptyList())
        is RuleNode.Group -> parsed
        else -> RuleNode.Group(newRuleId(), "all", listOf(parsed))
    }
}

private fun parseRuleNode(element: JsonElement): RuleNode {
    val node = element as? JsonObject
        ?: return RuleNode.Raw(newRuleId(), element, "Unsupported rule")
    return when (val type = ruleText(node, "type")) {
        "all", "any", "none" -> {
            val children = (node["nodes"] as? JsonArray)
                ?.map { parseRuleNode(it) }
                .orEmpty()
            RuleNode.Group(newRuleId(), type ?: "all", children)
        }
        "condition" -> (node["condition"] as? JsonObject)?.let {
            RuleNode.Condition(newRuleId(), it)
        } ?: RuleNode.Raw(newRuleId(), node, "Condition")
        "comment" -> RuleNode.Comment(newRuleId(), ruleText(node, "comment").orEmpty())
        "not" -> {
            val inner = node["node"]
            if (inner != null) {
                RuleNode.Group(newRuleId(), "none", listOf(parseRuleNode(inner)))
            } else {
                RuleNode.Raw(newRuleId(), node, "Negated rule")
            }
        }
        "disabled" -> RuleNode.Raw(newRuleId(), node, "Turned-off rule")
        else -> RuleNode.Raw(newRuleId(), node, "Rule")
    }
}

fun RuleNode.toFilterJson(): JsonObject = when (this) {
    is RuleNode.Group -> buildJsonObject {
        put("type", op)
        put("nodes", buildJsonArray { children.forEach { add(it.toFilterJson()) } })
    }
    is RuleNode.Condition -> buildJsonObject {
        put("type", "condition")
        put("condition", condition)
    }
    is RuleNode.Comment -> buildJsonObject {
        put("type", "comment")
        put("comment", text)
    }
    is RuleNode.Raw -> json as? JsonObject ?: buildJsonObject {}
}

/** True when a filter uses rules or nesting the Simple tab cannot express. */
fun isAdvancedFilter(filter: JsonElement?): Boolean {
    val root = filter as? JsonObject ?: return false
    if (ruleText(root, "type") != "all") return true
    val nodes = root["nodes"] as? JsonArray ?: return false
    for (element in nodes) {
        val node = element as? JsonObject ?: return true
        when (ruleText(node, "type")) {
            "condition" -> {
                val condition = node["condition"] as? JsonObject ?: return true
                if (ruleText(condition, "type") !in simpleConditionTypes) return true
            }
            "any" -> {
                val children = (node["nodes"] as? JsonArray)?.map { it as? JsonObject ?: return true }
                    ?: return true
                if (children.isEmpty()) continue
                val types = children.map { child ->
                    val condition = child["condition"] as? JsonObject ?: return true
                    ruleText(condition, "type") ?: return true
                }
                if (types.any { it !in simpleMultiTypes } || types.distinct().size != 1) return true
            }
            else -> return true
        }
    }
    return false
}

fun RuleNode.Group.replaceNode(targetId: String, transform: (RuleNode) -> RuleNode): RuleNode.Group {
    if (id == targetId) return transform(this) as? RuleNode.Group ?: this
    return copy(
        children = children.map { child ->
            if (child.id == targetId) {
                transform(child)
            } else if (child is RuleNode.Group) {
                child.replaceNode(targetId, transform)
            } else {
                child
            }
        },
    )
}

fun RuleNode.Group.removeNode(targetId: String): RuleNode.Group = copy(
    children = children
        .filterNot { it.id == targetId }
        .map { if (it is RuleNode.Group) it.removeNode(targetId) else it },
)

fun RuleNode.Group.addChild(groupId: String, child: RuleNode): RuleNode.Group {
    if (id == groupId) return copy(children = children + child)
    return copy(
        children = children.map { node ->
            if (node is RuleNode.Group) node.addChild(groupId, child) else node
        },
    )
}

private fun defaultCondition(type: String, projects: List<ProjectDto>, folders: List<FolderDto>, tags: List<TagDto>): JsonObject =
    when (type) {
        "text" -> buildJsonObject { put("type", "text"); put("value", "") }
        "search" -> buildJsonObject { put("type", "search"); put("terms", buildJsonArray {}) }
        "project" -> buildJsonObject {
            put("type", "project")
            put("id", projects.firstOrNull()?.id.orEmpty())
        }
        "folder" -> buildJsonObject {
            put("type", "folder")
            put("id", folders.firstOrNull()?.id.orEmpty())
            put("include_children", true)
        }
        "tag" -> buildJsonObject {
            put("type", "tag")
            put("id", tags.firstOrNull()?.id.orEmpty())
            put("include_children", true)
        }
        "priority" -> buildJsonObject { put("type", "priority"); put("value", "high") }
        "status" -> buildJsonObject { put("type", "status"); put("value", "available") }
        "due", "deferred", "planned" -> buildJsonObject {
            put("type", type)
            put("window", "today")
        }
        "flagged" -> buildJsonObject { put("type", "flagged"); put("value", true) }
        "in_inbox" -> buildJsonObject { put("type", "in_inbox") }
        "has_repeat" -> buildJsonObject { put("type", "has_repeat"); put("value", true) }
        "fullscreen_reminder" -> buildJsonObject { put("type", "fullscreen_reminder"); put("value", true) }
        "estimate" -> buildJsonObject {
            put("type", "estimate")
            put("min_minutes", JsonNull)
            put("max_minutes", JsonNull)
        }
        "status_kind" -> buildJsonObject { put("type", "status_kind"); put("value", "due_soon") }
        "availability" -> buildJsonObject { put("type", "availability"); put("value", "available") }
        "has_estimate" -> buildJsonObject { put("type", "has_estimate"); put("value", true) }
        "is_untagged" -> buildJsonObject { put("type", "is_untagged"); put("value", true) }
        "tag_status" -> buildJsonObject { put("type", "tag_status"); put("value", "active_or_on_hold") }
        "tags_any", "tags_all" -> buildJsonObject {
            put("type", type)
            put("ids", buildJsonArray {})
            put("include_children", true)
        }
        "item_kind" -> buildJsonObject { put("type", "item_kind"); put("value", "project") }
        "in_single_actions_list" -> buildJsonObject { put("type", "in_single_actions_list") }
        "project_status" -> buildJsonObject { put("type", "project_status"); put("value", "active") }
        "within" -> buildJsonObject {
            put("type", "within")
            put("project", projects.firstOrNull()?.id?.let { JsonPrimitive(it) } ?: JsonNull)
            put("folder", JsonNull)
            put("include_children", true)
        }
        "has_date" -> buildJsonObject {
            put("type", "has_date")
            put("field", "due")
            put("value", true)
        }
        "date_range" -> buildJsonObject {
            put("type", "date_range")
            put("field", "due")
            put("range", buildJsonObject { put("type", "today") })
        }
        "estimate_less_than" -> buildJsonObject { put("type", "estimate_less_than"); put("minutes", 30) }
        "estimate_greater_than" -> buildJsonObject { put("type", "estimate_greater_than"); put("minutes", 60) }
        else -> buildJsonObject { put("type", type) }
    }

private val addableRules = listOf(
    "text" to "Text",
    "search" to "Search",
    "project" to "Project",
    "folder" to "Folder",
    "tag" to "Tag",
    "priority" to "Priority",
    "flagged" to "Flagged",
    "in_inbox" to "Inbox",
    "status" to "Status",
    "availability" to "Availability",
    "due" to "Due",
    "deferred" to "Defer",
    "planned" to "Planned",
    "has_date" to "Has date",
    "date_range" to "Date in range",
    "project_status" to "Project status",
    "item_kind" to "Item kind",
    "in_single_actions_list" to "Single actions",
    "is_untagged" to "Untagged",
    "tag_status" to "Tag status",
    "tags_any" to "Any tag",
    "tags_all" to "All tags",
    "within" to "Within",
    "has_estimate" to "Has estimate",
    "estimate" to "Estimate range",
    "estimate_less_than" to "Estimate under",
    "estimate_greater_than" to "Estimate over",
    "has_repeat" to "Repeats",
    "status_kind" to "Status kind",
    "fullscreen_reminder" to "Full-screen",
)

private fun windowLabel(window: String?): String = when (window) {
    "overdue" -> "Overdue"
    "today" -> "Today"
    "tomorrow" -> "Tomorrow"
    "next_7_days" -> "Next 7 days"
    "next_30_days" -> "Next 30 days"
    "later" -> "Later"
    "no_date" -> "No date"
    else -> "Any"
}

private fun ruleSummary(
    condition: JsonObject,
    projects: List<ProjectDto>,
    folders: List<FolderDto>,
    tags: List<TagDto>,
): String {
    val type = ruleText(condition, "type").orEmpty()
    return when (type) {
        "text" -> "Text contains “${ruleText(condition, "value").orEmpty()}”"
        "search" -> "Search terms: ${
            (condition["terms"] as? JsonArray)?.joinToString(", ") { (it as? JsonPrimitive)?.content.orEmpty() }.orEmpty()
        }"
        "project" -> "Project is ${
            projects.firstOrNull { it.id == ruleText(condition, "id") }?.name ?: "…"
        }"
        "folder" -> "Folder is ${
            folders.firstOrNull { it.id == ruleText(condition, "id") }?.let { folderLabel(folders, it) } ?: "…"
        }${if (ruleBool(condition, "include_children") == false) "" else " + children"}"
        "tag" -> "Tag is ${
            tags.firstOrNull { it.id == ruleText(condition, "id") }?.let { "#${it.name}" } ?: "…"
        }${if (ruleBool(condition, "include_children") == false) "" else " + children"}"
        "priority" -> "Priority is ${
            when (ruleText(condition, "value")) { "high" -> "High"; "medium" -> "Medium"; "low" -> "Low"; else -> "…" }
        }"
        "flagged" -> if (ruleBool(condition, "value") == false) "Not flagged" else "Flagged"
        "in_inbox" -> "In Inbox"
        "status" -> "Status is ${
            when (ruleText(condition, "value")) {
                "available" -> "Available"
                "blocked" -> "Blocked"
                "deferred" -> "Deferred"
                "completed" -> "Completed"
                else -> "Any"
            }
        }"
        "availability" -> "Availability is ${
            when (ruleText(condition, "value")) {
                "first_available" -> "First available"
                "remaining" -> "Remaining"
                "completed" -> "Completed"
                "dropped" -> "Dropped"
                else -> "Available"
            }
        }"
        "due" -> "Due is ${windowLabel(ruleText(condition, "window"))}"
        "deferred" -> "Defer is ${windowLabel(ruleText(condition, "window"))}"
        "planned" -> "Planned is ${windowLabel(ruleText(condition, "window"))}"
        "has_repeat" -> if (ruleBool(condition, "value") == false) "Does not repeat" else "Repeats"
        "fullscreen_reminder" -> if (ruleBool(condition, "value") == false) "No full-screen reminder" else "Full-screen reminder"
        "estimate" -> {
            val min = ruleNumber(condition, "min_minutes")
            val max = ruleNumber(condition, "max_minutes")
            when {
                min != null && max != null -> "Estimate ${formatEstimate(min)}–${formatEstimate(max)}"
                min != null -> "Estimate at least ${formatEstimate(min)}"
                max != null -> "Estimate at most ${formatEstimate(max)}"
                else -> "Any estimate"
            }
        }
        "status_kind" -> if (ruleText(condition, "value") == "flagged") "Flagged" else "Due soon"
        "has_estimate" -> if (ruleBool(condition, "value") == false) "No estimate" else "Has estimate"
        "estimate_less_than" -> "Estimate under ${formatEstimate(ruleNumber(condition, "minutes") ?: 0)}"
        "estimate_greater_than" -> "Estimate over ${formatEstimate(ruleNumber(condition, "minutes") ?: 0)}"
        "has_date" -> "${fieldLabel(ruleText(condition, "field"))} ${
            if (ruleBool(condition, "value") == false) "is missing" else "is set"
        }"
        "date_range" -> "${fieldLabel(ruleText(condition, "field"))} ${
            rangeLabel(condition["range"] as? JsonObject)
        }"
        "is_untagged" -> if (ruleBool(condition, "value") == false) "Has tags" else "Untagged"
        "tag_status" -> "Tag is ${
            when (ruleText(condition, "value")) {
                "on_hold" -> "on hold"
                "dropped" -> "dropped"
                "active_with_available_actions" -> "active with available actions"
                "active_with_no_available_actions" -> "active with no available actions"
                else -> "active or on hold"
            }
        }"
        "tags_any" -> "Has any tag${
            tagNamesOf(condition, tags).takeIf { it.isNotEmpty() }?.let { ": $it" }.orEmpty()
        }"
        "tags_all" -> "Has all tags${
            tagNamesOf(condition, tags).takeIf { it.isNotEmpty() }?.let { ": $it" }.orEmpty()
        }"
        "item_kind" -> "Kind is ${
            when (ruleText(condition, "value")) {
                "project" -> "project"
                "group" -> "group"
                "project_or_group" -> "project or group"
                "not_project_or_group" -> "not project or group"
                else -> "…"
            }
        }"
        "in_single_actions_list" -> "In a Single action list"
        "project_status" -> "Project is ${
            when (ruleText(condition, "value")) {
                "active_or_on_hold" -> "active or on hold"
                "on_hold" -> "on hold"
                "completed" -> "completed"
                "dropped" -> "dropped"
                "active_with_no_remaining_actions" -> "active with no remaining actions"
                "active_with_future_defer" -> "active with a future defer date"
                else -> "active"
            }
        }"
        "within" -> {
            val project = ruleText(condition, "project")
            val folder = ruleText(condition, "folder")
            when {
                project != null -> "Within project ${projects.firstOrNull { it.id == project }?.name ?: "…"}"
                folder != null -> "Within folder ${folders.firstOrNull { it.id == folder }?.let { folderLabel(folders, it) } ?: "…"}"
                else -> "Within anything"
            }
        }
        else -> "Rule"
    }
}

private fun fieldLabel(field: String?): String = when (field) {
    "due" -> "Due date"
    "planned" -> "Planned date"
    "defer" -> "Defer date"
    "latest_start" -> "Latest start"
    "completed" -> "Completed date"
    "dropped" -> "Dropped date"
    "added" -> "Added date"
    "changed" -> "Changed date"
    else -> "Date"
}

private fun rangeLabel(range: JsonObject?): String = when (ruleText(range ?: JsonObject(emptyMap()), "type")) {
    "on" -> "on ${ruleText(range!!, "date").orEmpty()}"
    "yesterday" -> "yesterday"
    "tomorrow" -> "tomorrow"
    "in_past" -> "in the past ${ruleNumber(range!!, "amount") ?: 0} ${ruleText(range, "unit").orEmpty()}"
    "in_next" -> "in the next ${ruleNumber(range!!, "amount") ?: 0} ${ruleText(range, "unit").orEmpty()}"
    "between" -> "between ${ruleText(range!!, "from").orEmpty()} and ${ruleText(range, "to").orEmpty()}"
    else -> "today"
}

private fun tagNamesOf(condition: JsonObject, tags: List<TagDto>): String =
    (condition["ids"] as? JsonArray)
        ?.mapNotNull { (it as? JsonPrimitive)?.content }
        ?.mapNotNull { id -> tags.firstOrNull { it.id == id }?.let { "#${it.name}" } }
        ?.joinToString(", ")
        .orEmpty()

private fun folderLabel(folders: List<FolderDto>, folder: FolderDto): String {
    val names = mutableListOf<String>()
    var cursor: FolderDto? = folder
    var guard = 0
    while (cursor != null && guard < 64) {
        names.add(0, cursor.name)
        cursor = cursor.parent?.let { id -> folders.firstOrNull { it.id == id } }
        guard += 1
    }
    return names.joinToString(" / ")
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RuleTreeEditor(
    root: RuleNode.Group,
    onChange: (RuleNode.Group) -> Unit,
    projects: List<ProjectDto>,
    tags: List<TagDto>,
    folders: List<FolderDto>,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier) {
        RuleGroupEditor(
            root = root,
            group = root,
            depth = 0,
            onChange = onChange,
            projects = projects,
            tags = tags,
            folders = folders,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun RuleGroupEditor(
    root: RuleNode.Group,
    group: RuleNode.Group,
    depth: Int,
    onChange: (RuleNode.Group) -> Unit,
    projects: List<ProjectDto>,
    tags: List<TagDto>,
    folders: List<FolderDto>,
) {
    val colors = flow
    var adding by remember(group.id) { mutableStateOf(false) }
    fun updateGroup(transform: (RuleNode.Group) -> RuleNode.Group) {
        onChange(
            root.replaceNode(group.id) { current ->
                if (current is RuleNode.Group) transform(current) else current
            },
        )
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = if (depth == 0) 10.dp else 6.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (depth == 0) colors.field.copy(alpha = 0.55f) else colors.background)
            .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
            .padding(horizontal = 10.dp, vertical = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = if (depth == 0) "Match" else "Group",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                color = colors.faint,
            )
            Spacer(modifier = Modifier.width(8.dp))
            listOf("all" to "All", "any" to "Any", "none" to "None").forEach { (op, label) ->
                RulePill(label, group.op == op) {
                    updateGroup { it.copy(op = op) }
                }
                Spacer(modifier = Modifier.width(4.dp))
            }
            Spacer(modifier = Modifier.weight(1f))
            if (depth > 0) {
                IconButton(
                    onClick = { onChange(root.removeNode(group.id)) },
                    modifier = Modifier.size(24.dp),
                ) {
                    Icon(Icons.Rounded.Close, "Remove group", tint = colors.faint, modifier = Modifier.size(16.dp))
                }
            }
        }
        if (group.children.isEmpty()) {
            Text(
                text = if (group.op == "all") "No rules yet — all tasks match." else "No rules yet.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                modifier = Modifier.padding(top = 6.dp, bottom = 2.dp),
            )
        }
        group.children.forEach { child ->
            when (child) {
                is RuleNode.Group -> RuleGroupEditor(
                    root = root,
                    group = child,
                    depth = depth + 1,
                    onChange = onChange,
                    projects = projects,
                    tags = tags,
                    folders = folders,
                )
                is RuleNode.Condition -> RuleConditionRow(
                    node = child,
                    onUpdate = { updated ->
                        onChange(root.replaceNode(child.id) { updated })
                    },
                    onRemove = { onChange(root.removeNode(child.id)) },
                    projects = projects,
                    tags = tags,
                    folders = folders,
                )
                is RuleNode.Comment -> RuleCommentRow(
                    node = child,
                    onUpdate = { updated ->
                        onChange(root.replaceNode(child.id) { updated })
                    },
                    onRemove = { onChange(root.removeNode(child.id)) },
                )
                is RuleNode.Raw -> RuleRawRow(
                    node = child,
                    onRemove = { onChange(root.removeNode(child.id)) },
                )
            }
        }
        TextButton(
            onClick = { adding = !adding },
            modifier = Modifier.padding(top = 2.dp),
        ) {
            Icon(
                imageVector = if (adding) Icons.Rounded.ExpandLess else Icons.Rounded.Add,
                contentDescription = null,
                tint = colors.accent,
                modifier = Modifier.size(16.dp),
            )
            Spacer(modifier = Modifier.width(6.dp))
            Text(if (adding) "Close rule picker" else "Add rule", color = colors.accent)
        }
        if (adding) {
            FlowRow(
                modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                listOf(
                    "all" to "Group All",
                    "any" to "Group Any",
                    "none" to "Group None",
                ).forEach { (op, label) ->
                    RuleSmallChip(label) {
                        updateGroup { it.copy(children = it.children + RuleNode.Group(newRuleId(), op, emptyList())) }
                        adding = false
                    }
                }
                RuleSmallChip("Comment") {
                    updateGroup { it.copy(children = it.children + RuleNode.Comment(newRuleId(), "")) }
                    adding = false
                }
                addableRules.forEach { (type, label) ->
                    RuleSmallChip(label) {
                        updateGroup {
                            it.copy(
                                children = it.children + RuleNode.Condition(
                                    newRuleId(),
                                    defaultCondition(type, projects, folders, tags),
                                ),
                            )
                        }
                        adding = false
                    }
                }
            }
        }
    }
}

@Composable
private fun RuleConditionRow(
    node: RuleNode.Condition,
    onUpdate: (RuleNode.Condition) -> Unit,
    onRemove: () -> Unit,
    projects: List<ProjectDto>,
    tags: List<TagDto>,
    folders: List<FolderDto>,
) {
    val colors = flow
    var editing by remember(node.id) { mutableStateOf(false) }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 6.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(colors.background),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { editing = !editing }
                .padding(horizontal = 8.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = ruleSummary(node.condition, projects, folders, tags),
                style = MaterialTheme.typography.bodyMedium,
                color = colors.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = onRemove, modifier = Modifier.size(26.dp)) {
                Icon(Icons.Rounded.Close, "Remove rule", tint = colors.faint, modifier = Modifier.size(15.dp))
            }
            Icon(
                imageVector = if (editing) Icons.Rounded.ExpandLess else Icons.Rounded.ExpandMore,
                contentDescription = if (editing) "Collapse rule" else "Edit rule",
                tint = colors.faint,
                modifier = Modifier.size(18.dp),
            )
        }
        if (editing) {
            RuleConditionEditor(
                condition = node.condition,
                onUpdate = { onUpdate(node.copy(condition = it)) },
                projects = projects,
                tags = tags,
                folders = folders,
            )
        }
    }
}

@Composable
private fun RuleCommentRow(
    node: RuleNode.Comment,
    onUpdate: (RuleNode.Comment) -> Unit,
    onRemove: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OutlinedTextField(
            value = node.text,
            onValueChange = { onUpdate(node.copy(text = it)) },
            placeholder = { Text("Comment", color = colors.faint) },
            singleLine = true,
            colors = perspectiveFieldColors(),
            modifier = Modifier.weight(1f),
        )
        IconButton(onClick = onRemove, modifier = Modifier.size(28.dp)) {
            Icon(Icons.Rounded.Close, "Remove comment", tint = colors.faint, modifier = Modifier.size(16.dp))
        }
    }
}

@Composable
private fun RuleRawRow(node: RuleNode.Raw, onRemove: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "${node.label} (edit on Mac)",
            style = MaterialTheme.typography.bodyMedium,
            color = colors.faint,
            modifier = Modifier.weight(1f),
        )
        IconButton(onClick = onRemove, modifier = Modifier.size(26.dp)) {
            Icon(Icons.Rounded.Close, "Remove rule", tint = colors.faint, modifier = Modifier.size(16.dp))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RuleConditionEditor(
    condition: JsonObject,
    onUpdate: (JsonObject) -> Unit,
    projects: List<ProjectDto>,
    tags: List<TagDto>,
    folders: List<FolderDto>,
) {
    val colors = flow
    val type = ruleText(condition, "type").orEmpty()
    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp)) {
        when (type) {
            "text" -> OutlinedTextField(
                value = ruleText(condition, "value").orEmpty(),
                onValueChange = { onUpdate(condition.putRule("value", it)) },
                placeholder = { Text("Text to match", color = colors.faint) },
                singleLine = true,
                colors = perspectiveFieldColors(),
                modifier = Modifier.fillMaxWidth(),
            )
            "search" -> OutlinedTextField(
                value = (condition["terms"] as? JsonArray)
                    ?.joinToString(", ") { (it as? JsonPrimitive)?.content.orEmpty() }.orEmpty(),
                onValueChange = { value ->
                    onUpdate(
                        buildJsonObject {
                            put("type", "search")
                            put(
                                "terms",
                                buildJsonArray {
                                    value.split(',').map { it.trim() }.filter { it.isNotEmpty() }.forEach {
                                        add(JsonPrimitive(it))
                                    }
                                },
                            )
                        },
                    )
                },
                placeholder = { Text("Words separated by commas", color = colors.faint) },
                singleLine = true,
                colors = perspectiveFieldColors(),
                modifier = Modifier.fillMaxWidth(),
            )
            "project" -> RuleDropdown(
                label = "Project",
                value = projects.firstOrNull { it.id == ruleText(condition, "id") }?.name ?: "Choose project",
                options = projects.sortedBy { it.name.lowercase() }.map { it.id to it.name },
                onSelect = { id -> onUpdate(condition.putRule("id", id)) },
            )
            "folder" -> {
                val options = folders
                    .sortedBy { folderLabel(folders, it).lowercase() }
                    .map { it.id to folderLabel(folders, it) }
                RuleDropdown(
                    label = "Folder",
                    value = folders.firstOrNull { it.id == ruleText(condition, "id") }
                        ?.let { folderLabel(folders, it) } ?: "Choose folder",
                    options = options,
                    onSelect = { id -> onUpdate(condition.putRule("id", id)) },
                )
                RuleBoolRow("Include child folders", ruleBool(condition, "include_children") ?: true) { value ->
                    onUpdate(condition.putRule("include_children", value))
                }
            }
            "tag" -> {
                RuleDropdown(
                    label = "Tag",
                    value = tags.firstOrNull { it.id == ruleText(condition, "id") }?.let { "#${it.name}" } ?: "Choose tag",
                    options = tags.sortedBy { it.name.lowercase() }.map { it.id to "#${it.name}" },
                    onSelect = { id -> onUpdate(condition.putRule("id", id)) },
                )
                RuleBoolRow("Include child tags", ruleBool(condition, "include_children") ?: true) { value ->
                    onUpdate(condition.putRule("include_children", value))
                }
            }
            "priority" -> {
                RuleChoiceRow(
                    options = listOf("high" to "High", "medium" to "Medium", "low" to "Low"),
                    selected = ruleText(condition, "value") ?: "high",
                    onSelect = { onUpdate(condition.putRule("value", it)) },
                )
            }
            "flagged", "has_repeat", "fullscreen_reminder", "has_estimate", "is_untagged" -> {
                RuleBoolRow(
                    label = when (type) {
                        "flagged" -> "Flagged"
                        "has_repeat" -> "Repeats"
                        "fullscreen_reminder" -> "Full-screen reminder"
                        "has_estimate" -> "Has estimate"
                        else -> "Untagged"
                    },
                    checked = ruleBool(condition, "value") ?: true,
                ) { value -> onUpdate(condition.putRule("value", value)) }
            }
            "status" -> RuleDropdown(
                label = "Status",
                value = when (ruleText(condition, "value")) {
                    "available" -> "Available"
                    "blocked" -> "Blocked"
                    "deferred" -> "Deferred"
                    "completed" -> "Completed"
                    else -> "Any"
                },
                options = listOf(
                    "any" to "Any",
                    "available" to "Available",
                    "blocked" to "Blocked",
                    "deferred" to "Deferred",
                    "completed" to "Completed",
                ),
                onSelect = { onUpdate(condition.putRule("value", it)) },
            )
            "availability" -> RuleDropdown(
                label = "Availability",
                value = when (ruleText(condition, "value")) {
                    "first_available" -> "First available"
                    "remaining" -> "Remaining"
                    "completed" -> "Completed"
                    "dropped" -> "Dropped"
                    else -> "Available"
                },
                options = listOf(
                    "first_available" to "First available",
                    "available" to "Available",
                    "remaining" to "Remaining",
                    "completed" to "Completed",
                    "dropped" to "Dropped",
                ),
                onSelect = { onUpdate(condition.putRule("value", it)) },
            )
            "due", "deferred", "planned" -> RuleDropdown(
                label = when (type) { "due" -> "Due"; "deferred" -> "Defer"; else -> "Planned" },
                value = windowLabel(ruleText(condition, "window")),
                options = listOf(
                    "overdue" to "Overdue",
                    "today" to "Today",
                    "tomorrow" to "Tomorrow",
                    "next_7_days" to "Next 7 days",
                    "next_30_days" to "Next 30 days",
                    "later" to "Later",
                    "no_date" to "No date",
                ),
                onSelect = { onUpdate(condition.putRule("window", it)) },
            )
            "item_kind" -> RuleDropdown(
                label = "Item kind",
                value = ruleText(condition, "value") ?: "project",
                options = listOf(
                    "project" to "Project",
                    "group" to "Group",
                    "project_or_group" to "Project or group",
                    "not_project_or_group" to "Not project or group",
                ),
                onSelect = { onUpdate(condition.putRule("value", it)) },
            )
            "project_status" -> RuleDropdown(
                label = "Project status",
                value = ruleText(condition, "value") ?: "active",
                options = listOf(
                    "active" to "Active",
                    "active_or_on_hold" to "Active or on hold",
                    "on_hold" to "On hold",
                    "completed" to "Completed",
                    "dropped" to "Dropped",
                    "active_with_no_remaining_actions" to "Active with no remaining actions",
                    "active_with_future_defer" to "Active with a future defer date",
                ),
                onSelect = { onUpdate(condition.putRule("value", it)) },
            )
            "tag_status" -> RuleDropdown(
                label = "Tag status",
                value = ruleText(condition, "value") ?: "active_or_on_hold",
                options = listOf(
                    "active_or_on_hold" to "Active or on hold",
                    "on_hold" to "On hold",
                    "dropped" to "Dropped",
                    "active_with_available_actions" to "Active with available actions",
                    "active_with_no_available_actions" to "Active with no available actions",
                ),
                onSelect = { onUpdate(condition.putRule("value", it)) },
            )
            "status_kind" -> RuleChoiceRow(
                options = listOf("due_soon" to "Due soon", "flagged" to "Flagged"),
                selected = ruleText(condition, "value") ?: "due_soon",
                onSelect = { onUpdate(condition.putRule("value", it)) },
            )
            "has_date" -> {
                RuleDropdown(
                    label = "Date field",
                    value = fieldLabel(ruleText(condition, "field")),
                    options = dateFieldOptions,
                    onSelect = { onUpdate(condition.putRule("field", it)) },
                )
                RuleBoolRow("Has date", ruleBool(condition, "value") ?: true) { value ->
                    onUpdate(condition.putRule("value", value))
                }
            }
            "date_range" -> {
                RuleDropdown(
                    label = "Date field",
                    value = fieldLabel(ruleText(condition, "field")),
                    options = dateFieldOptions,
                    onSelect = { onUpdate(condition.putRule("field", it)) },
                )
                val range = condition["range"] as? JsonObject ?: buildJsonObject { put("type", "today") }
                RuleDropdown(
                    label = "Range",
                    value = rangeLabel(range),
                    options = listOf(
                        "today" to "Today",
                        "yesterday" to "Yesterday",
                        "tomorrow" to "Tomorrow",
                        "on" to "On date",
                        "in_past" to "In the past",
                        "in_next" to "In the next",
                        "between" to "Between",
                    ),
                    onSelect = { mode ->
                        val fresh = when (mode) {
                            "on" -> buildJsonObject {
                                put("type", "on")
                                put("date", java.time.LocalDate.now().toString())
                            }
                            "in_past" -> buildJsonObject {
                                put("type", "in_past")
                                put("amount", 7)
                                put("unit", "days")
                            }
                            "in_next" -> buildJsonObject {
                                put("type", "in_next")
                                put("amount", 7)
                                put("unit", "days")
                            }
                            "between" -> buildJsonObject {
                                put("type", "between")
                                put("from", java.time.LocalDate.now().toString())
                                put("to", java.time.LocalDate.now().plusDays(7).toString())
                            }
                            else -> buildJsonObject { put("type", mode) }
                        }
                        onUpdate(
                            buildJsonObject {
                                put("type", "date_range")
                                put("field", ruleText(condition, "field") ?: "due")
                                put("range", fresh)
                            },
                        )
                    },
                )
                val mode = ruleText(range, "type")
                when (mode) {
                    "on" -> OutlinedTextField(
                        value = ruleText(range, "date").orEmpty(),
                        onValueChange = { value ->
                            onUpdate(condition.putRule("range", buildJsonObject { put("type", "on"); put("date", value) }))
                        },
                        placeholder = { Text("YYYY-MM-DD", color = colors.faint) },
                        singleLine = true,
                        colors = perspectiveFieldColors(),
                        modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                    )
                    "in_past", "in_next" -> Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = ruleNumber(range, "amount")?.toString().orEmpty(),
                            onValueChange = { value ->
                                val amount = value.filter { it.isDigit() }.toIntOrNull() ?: 0
                                onUpdate(
                                    condition.putRule(
                                        "range",
                                        buildJsonObject {
                                            put("type", mode)
                                            put("amount", amount)
                                            put("unit", ruleText(range, "unit") ?: "days")
                                        },
                                    ),
                                )
                            },
                            placeholder = { Text("Amount", color = colors.faint) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            colors = perspectiveFieldColors(),
                            modifier = Modifier.weight(1f),
                        )
                        RuleDropdown(
                            label = "Unit",
                            value = ruleText(range, "unit") ?: "days",
                            options = listOf("hours" to "Hours", "days" to "Days", "weeks" to "Weeks", "months" to "Months", "years" to "Years"),
                            onSelect = { unit ->
                                onUpdate(
                                    condition.putRule(
                                        "range",
                                        buildJsonObject {
                                            put("type", mode)
                                            put("amount", ruleNumber(range, "amount") ?: 0)
                                            put("unit", unit)
                                        },
                                    ),
                                )
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    "between" -> Column(modifier = Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = ruleText(range, "from").orEmpty(),
                            onValueChange = { value ->
                                onUpdate(
                                    condition.putRule(
                                        "range",
                                        buildJsonObject {
                                            put("type", "between")
                                            put("from", value)
                                            put("to", ruleText(range, "to")?.let { JsonPrimitive(it) } ?: JsonNull)
                                        },
                                    ),
                                )
                            },
                            placeholder = { Text("From YYYY-MM-DD", color = colors.faint) },
                            singleLine = true,
                            colors = perspectiveFieldColors(),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OutlinedTextField(
                            value = ruleText(range, "to").orEmpty(),
                            onValueChange = { value ->
                                onUpdate(
                                    condition.putRule(
                                        "range",
                                        buildJsonObject {
                                            put("type", "between")
                                            put("from", ruleText(range, "from")?.let { JsonPrimitive(it) } ?: JsonNull)
                                            put("to", value)
                                        },
                                    ),
                                )
                            },
                            placeholder = { Text("To YYYY-MM-DD", color = colors.faint) },
                            singleLine = true,
                            colors = perspectiveFieldColors(),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
            "tags_any", "tags_all" -> {
                val ids = (condition["ids"] as? JsonArray)
                    ?.mapNotNull { (it as? JsonPrimitive)?.content }
                    ?.toSet()
                    .orEmpty()
                PerspectiveMultiSelect(
                    label = if (type == "tags_any") "Any of these tags" else "All of these tags",
                    selected = ids,
                    anyLabel = "No tags selected",
                    options = tags.sortedBy { it.name.lowercase() }.map { it.id to "#${it.name}" },
                    onToggle = { id ->
                        val next = if (id in ids) ids - id else ids + id
                        onUpdate(
                            buildJsonObject {
                                put("type", type)
                                put("ids", buildJsonArray { next.sorted().forEach { add(JsonPrimitive(it)) } })
                                put("include_children", ruleBool(condition, "include_children") ?: true)
                            },
                        )
                    },
                    onClear = {
                        onUpdate(
                            buildJsonObject {
                                put("type", type)
                                put("ids", buildJsonArray {})
                                put("include_children", ruleBool(condition, "include_children") ?: true)
                            },
                        )
                    },
                )
                RuleBoolRow("Include child tags", ruleBool(condition, "include_children") ?: true) { value ->
                    onUpdate(condition.putRule("include_children", value))
                }
            }
            "within" -> {
                val project = ruleText(condition, "project")
                val folder = ruleText(condition, "folder")
                RuleChoiceRow(
                    options = listOf("project" to "Project", "folder" to "Folder", "any" to "Anything"),
                    selected = when {
                        project != null -> "project"
                        folder != null -> "folder"
                        else -> "any"
                    },
                    onSelect = { mode ->
                        onUpdate(
                            buildJsonObject {
                                put("type", "within")
                                put(
                                    "project",
                                    if (mode == "project") JsonPrimitive(projects.firstOrNull()?.id.orEmpty()) else JsonNull,
                                )
                                put(
                                    "folder",
                                    if (mode == "folder") JsonPrimitive(folders.firstOrNull()?.id.orEmpty()) else JsonNull,
                                )
                                put("include_children", true)
                            },
                        )
                    },
                )
                if (project != null) {
                    RuleDropdown(
                        label = "Project",
                        value = projects.firstOrNull { it.id == project }?.name ?: "Choose project",
                        options = projects.sortedBy { it.name.lowercase() }.map { it.id to it.name },
                        onSelect = { id -> onUpdate(condition.putRule("project", id)) },
                    )
                }
                if (folder != null) {
                    RuleDropdown(
                        label = "Folder",
                        value = folders.firstOrNull { it.id == folder }?.let { folderLabel(folders, it) } ?: "Choose folder",
                        options = folders.sortedBy { it.name.lowercase() }.map { it.id to folderLabel(folders, it) },
                        onSelect = { id -> onUpdate(condition.putRule("folder", id)) },
                    )
                    RuleBoolRow("Include child folders", ruleBool(condition, "include_children") ?: true) { value ->
                        onUpdate(condition.putRule("include_children", value))
                    }
                }
            }
            "estimate" -> Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = ruleNumber(condition, "min_minutes")?.toString().orEmpty(),
                    onValueChange = { value ->
                        val minutes = value.filter { it.isDigit() }.toIntOrNull()
                        onUpdate(condition.putNullableNumber("min_minutes", minutes))
                    },
                    placeholder = { Text("Min minutes", color = colors.faint) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    colors = perspectiveFieldColors(),
                    modifier = Modifier.weight(1f),
                )
                OutlinedTextField(
                    value = ruleNumber(condition, "max_minutes")?.toString().orEmpty(),
                    onValueChange = { value ->
                        val minutes = value.filter { it.isDigit() }.toIntOrNull()
                        onUpdate(condition.putNullableNumber("max_minutes", minutes))
                    },
                    placeholder = { Text("Max minutes", color = colors.faint) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    colors = perspectiveFieldColors(),
                    modifier = Modifier.weight(1f),
                )
            }
            "estimate_less_than", "estimate_greater_than" -> OutlinedTextField(
                value = ruleNumber(condition, "minutes")?.toString().orEmpty(),
                onValueChange = { value ->
                    onUpdate(condition.putRule("minutes", value.filter { it.isDigit() }.toIntOrNull() ?: 0))
                },
                placeholder = { Text("Minutes", color = colors.faint) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                colors = perspectiveFieldColors(),
                modifier = Modifier.fillMaxWidth(),
            )
            "in_inbox", "in_single_actions_list" -> Text(
                text = if (type == "in_inbox") "Matches tasks with no project." else "Matches tasks in a Single action project.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
            else -> Text(
                text = "This rule type is edited on the Mac.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
        }
    }
}

private fun JsonObject.putRule(key: String, value: String): JsonObject = JsonObject(this + (key to JsonPrimitive(value)))
private fun JsonObject.putRule(key: String, value: Boolean): JsonObject = JsonObject(this + (key to JsonPrimitive(value)))
private fun JsonObject.putRule(key: String, value: Int): JsonObject = JsonObject(this + (key to JsonPrimitive(value)))
private fun JsonObject.putRule(key: String, value: JsonElement): JsonObject = JsonObject(this + (key to value))
private fun JsonObject.putNullableNumber(key: String, value: Int?): JsonObject =
    JsonObject(this + (key to (value?.let { JsonPrimitive(it) } ?: JsonNull)))

private val dateFieldOptions = listOf(
    "due" to "Due date",
    "planned" to "Planned date",
    "defer" to "Defer date",
    "latest_start" to "Latest start",
    "completed" to "Completed date",
    "dropped" to "Dropped date",
    "added" to "Added date",
    "changed" to "Changed date",
)

@Composable
fun RulePill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = flow
    Text(
        text = label,
        style = MaterialTheme.typography.labelSmall,
        color = if (selected) colors.accent else colors.faint,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(if (selected) colors.accent.copy(alpha = 0.14f) else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 4.dp),
    )
}

@Composable
fun RuleSmallChip(label: String, onClick: () -> Unit) {
    val colors = flow
    Text(
        text = label,
        style = MaterialTheme.typography.labelSmall,
        color = colors.ink,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .border(1.dp, colors.hairline, RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp),
    )
}

@Composable
private fun RuleChoiceRow(
    options: List<Pair<String, String>>,
    selected: String,
    onSelect: (String) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        options.forEach { (value, label) ->
            RulePill(label, value == selected) { onSelect(value) }
        }
    }
}

@Composable
private fun RuleBoolRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier.fillMaxWidth().clickable { onChange(!checked) }.padding(vertical = 2.dp),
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
        Text(label, style = MaterialTheme.typography.bodyMedium, color = colors.ink)
    }
}

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun RuleDropdown(
    label: String,
    value: String,
    options: List<Pair<String, String>>,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    var expanded by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(
        expanded = expanded,
        onExpandedChange = { expanded = it },
        modifier = modifier.padding(top = 6.dp),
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
            modifier = Modifier.fillMaxWidth().menuAnchor(),
        )
        ExposedDropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            modifier = Modifier.heightIn(max = 300.dp),
            shape = RoundedCornerShape(12.dp),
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
