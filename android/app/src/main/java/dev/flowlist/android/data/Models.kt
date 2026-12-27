package dev.flowlist.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

@Serializable
data class Snapshot(
    val revision: Long = 0,
    @SerialName("schema_version") val schemaVersion: Int = 1,
    val db: Db = Db(),
    val history: HistoryInfo? = null,
    val vault: VaultInfoDto = VaultInfoDto(),
)

@Serializable
data class VaultInfoDto(
    val exists: Boolean = false,
    val unlocked: Boolean = false,
    val locked: List<LockedContainerDto> = emptyList(),
)

/**
 * A vault with locked items stays on this phone: pushing or pulling the shared
 * library would either expose its contents or overwrite the placeholders.
 * An empty vault (set up in Privacy but holding nothing) does not pause sync.
 */
fun VaultInfoDto?.blocksMacSync(): Boolean =
    this != null && exists && locked.isNotEmpty()

@Serializable
data class LockedContainerDto(
    val kind: String = "",
    val id: String = "",
    val name: String? = null,
    /// Folder id when the locked folder/project sits inside an unlocked folder.
    val parent: String? = null,
)

data class VaultResult(
    val ok: Boolean,
    val recoveryKey: String? = null,
    val error: String? = null,
)

@Serializable
data class HistoryInfo(
    @SerialName("can_undo") val canUndo: Boolean = false,
    @SerialName("can_redo") val canRedo: Boolean = false,
    @SerialName("undo_label") val undoLabel: String? = null,
    @SerialName("redo_label") val redoLabel: String? = null,
)

@Serializable
data class Db(
    val tasks: Map<String, TaskDto> = emptyMap(),
    val projects: Map<String, ProjectDto> = emptyMap(),
    val folders: Map<String, FolderDto> = emptyMap(),
    val tags: Map<String, TagDto> = emptyMap(),
    val perspectives: Map<String, PerspectiveDto> = emptyMap(),
    /// Kanban boards and their per-board placements.
    val boards: Map<String, BoardDto> = emptyMap(),
    /// Saved report definitions, passed through unchanged.
    val reports: Map<String, JsonElement> = emptyMap(),
    @SerialName("inbox_order") val inboxOrder: List<String> = emptyList(),
    @SerialName("tag_roots") val tagRoots: List<String> = emptyList(),
    /// Containers hidden inside the vault; kept so a cached migration does not
    /// drop locked placeholders.
    val locked: List<JsonElement> = emptyList(),
    val root: List<JsonElement> = emptyList(),
    val settings: SettingsDto = SettingsDto(),
)

@Serializable
data class BoardDto(
    val id: String = "",
    val name: String = "",
    val description: String = "",
    val filter: JsonElement = JsonObject(emptyMap()),
    val columns: List<BoardColumnDto> = emptyList(),
    val placements: Map<String, CardPlacementDto> = emptyMap(),
    @SerialName("swimlane_by") val swimlaneBy: String? = null,
    @SerialName("card_fields") val cardFields: List<String> = emptyList(),
    val position: Int = 0,
    val archived: Boolean = false,
    val icon: JsonElement? = null,
    @SerialName("created_at") val createdAt: String = "",
    @SerialName("modified_at") val modifiedAt: String = "",
)

@Serializable
data class BoardColumnDto(
    val id: String = "",
    val name: String = "",
    val kind: String = "normal",
    @SerialName("wip_limit") val wipLimit: Int? = null,
    @SerialName("wip_policy") val wipPolicy: String = "block",
    val color: String? = null,
    val description: String = "",
)

@Serializable
data class CardPlacementDto(
    val column: String = "",
    val rank: Double = 0.0,
    @SerialName("entered_at") val enteredAt: String = "",
    val previous: PreviousPlacementDto? = null,
    val color: String? = null,
    val manual: Boolean = false,
)

@Serializable
data class PreviousPlacementDto(
    val column: String = "",
    val rank: Double = 0.0,
)

@Serializable
data class GeoDto(val lat: Double = 0.0, val lon: Double = 0.0)

@Serializable
data class TaskAlertDto(
    val event: String = "due",
    @SerialName("offset_minutes") val offsetMinutes: Int = 0,
)

@Serializable
data class SettingsDto(
    @SerialName("default_review_days") val defaultReviewDays: Int = 7,
    @SerialName("show_completed_days") val showCompletedDays: Int = 30,
    @SerialName("changed_days") val changedDays: Int = 7,
    @SerialName("trash_retention_days") val trashRetentionDays: Int = 30,
    @SerialName("default_due_time") val defaultDueTime: String? = "17:00:00",
    @SerialName("default_defer_time") val defaultDeferTime: String? = null,
    @SerialName("current_location") val currentLocation: GeoDto? = null,
    @SerialName("current_location_name") val currentLocationName: String? = null,
    @SerialName("home_tag") val homeTag: String? = null,
    @SerialName("week_starts_on") val weekStartsOn: Int = 0,
    @SerialName("nearby_radius_km") val nearbyRadiusKm: Double = 10.0,
    @SerialName("nearby_map_provider") val nearbyMapProvider: String = "apple",
    @SerialName("due_soon_days") val dueSoonDays: Int = 2,
    @SerialName("forecast_due_counts") val forecastDueCounts: Boolean = false,
    @SerialName("seeded_running_view") val seededRunningView: Boolean = false,
    @SerialName("cleared_running_icon") val clearedRunningIcon: Boolean = false,
    @SerialName("auto_archive_closed_projects") val autoArchiveClosedProjects: Boolean = true,
    @SerialName("forecast_tag") val forecastTag: String? = null,
    @SerialName("forecast_flagged") val forecastFlagged: Boolean = false,
    @SerialName("default_defer_notification") val defaultDeferNotification: Boolean = false,
    @SerialName("default_planned_notification") val defaultPlannedNotification: Boolean = false,
    @SerialName("default_latest_start_notification") val defaultLatestStartNotification: Boolean = false,
    @SerialName("default_due_notification") val defaultDueNotification: Boolean = true,
    @SerialName("default_custom_notification_time") val defaultCustomNotificationTime: String? = "09:00:00",
    val sidebar: SidebarDto = SidebarDto(),
    /// Pass-through JSON for shared library settings Android does not edit yet.
    val urgency: JsonElement = JsonObject(emptyMap()),
    val udas: JsonElement = JsonObject(emptyMap()),
)

@Serializable
data class SidebarDto(
    @SerialName("show_perspectives") val showPerspectives: Boolean = true,
    @SerialName("show_priorities") val showPriorities: Boolean = true,
    @SerialName("show_library") val showLibrary: Boolean = true,
    @SerialName("show_saved") val showSaved: Boolean = true,
    @SerialName("show_reports") val showReports: Boolean = false,
    @SerialName("show_tags") val showTags: Boolean = true,
    @SerialName("counts_perspectives") val countsPerspectives: Boolean = false,
    @SerialName("counts_priorities") val countsPriorities: Boolean = false,
    @SerialName("counts_library") val countsLibrary: Boolean = true,
    @SerialName("counts_tags") val countsTags: Boolean = false,
    val hidden: Set<String> = emptySet(),
    @SerialName("counts_hidden") val countsHidden: Set<String> = emptySet(),
    @SerialName("counts_configured") val countsConfigured: Boolean = false,
) {
    /// Android keeps its current counts visible until the first count toggle;
    /// after that it follows the shared per-row set exactly.
    fun isCountHidden(key: String): Boolean =
        if (countsConfigured) key in countsHidden else false
}

@Serializable
data class TaskDto(
    val id: String,
    val title: String = "",
    val notes: String = "",
    val project: String? = null,
    val parent: String? = null,
    /// Project section this task is filed under, when the project has headings.
    val heading: String? = null,
    val tags: List<String> = emptyList(),
    val checklist: List<ChecklistDto> = emptyList(),
    val attachments: List<String> = emptyList(),
    val due: StampDto? = null,
    val defer: StampDto? = null,
    val planned: StampDto? = null,
    @SerialName("estimate_min") val estimateMin: Int? = null,
    val flagged: Boolean = false,
    @SerialName("fullscreen_reminder") val fullscreenReminder: Boolean = false,
    /// Absolute full-screen reminder times chosen item by item (UTC seconds).
    @SerialName("fullscreen_notifications") val fullscreenNotifications: Set<Long> = emptySet(),
    @SerialName("reminder_at") val reminderAt: StampDto? = null,
    @SerialName("reminder_match_due") val reminderMatchDue: Boolean = true,
    val priority: String? = null,
    val completed: Boolean = false,
    @SerialName("completed_at") val completedAt: String? = null,
    @SerialName("trashed_at") val trashedAt: String? = null,
    @SerialName("child_order") val childOrder: List<String> = emptyList(),
    @SerialName("created_at") val createdAt: String = "",
    @SerialName("modified_at") val modifiedAt: String = "",
    val repeat: JsonElement? = null,
    @SerialName("repeat_series") val repeatSeries: String? = null,
    val sequential: Boolean = false,
    @SerialName("steps_one_off") val stepsOneOff: Boolean = false,
    val alerts: List<TaskAlertDto> = emptyList(),
    @SerialName("removed_notifications") val removedNotifications: Set<String> = emptySet(),
    @SerialName("custom_notifications") val customNotifications: List<StampDto> = emptyList(),
    /// Shared fields Android only passes through today.
    val annotations: List<AnnotationDto> = emptyList(),
    @SerialName("started_at") val startedAt: String? = null,
    val depends: List<String> = emptyList(),
    val udas: Map<String, String> = emptyMap(),
    /// Opt-in Workspace collaboration metadata, preserved when Android saves.
    val assignee: ActorDto? = null,
    @SerialName("created_by") val createdBy: ActorDto? = null,
    @SerialName("updated_by") val updatedBy: ActorDto? = null,
    @SerialName("external_ref") val externalRef: ExternalRefDto? = null,
)

@Serializable
data class ActorDto(
    val provider: String = "external",
    val id: String = "",
    val name: String = "",
)

@Serializable
data class ExternalRefDto(
    val provider: String = "",
    @SerialName("workspace_id") val workspaceId: String = "",
    @SerialName("company_id") val companyId: Long? = null,
    @SerialName("entity_type") val entityType: String = "",
    @SerialName("entity_id") val entityId: String = "",
    val url: String? = null,
    val summary: String? = null,
)

@Serializable
data class AnnotationDto(
    val id: String = "",
    val at: String = "",
    val text: String = "",
)

/// A date in a batch edit: leave it alone, clear it, or set one value.
sealed class BatchDate {
    data object Keep : BatchDate()
    data object Clear : BatchDate()
    data class Set(val stamp: StampDto) : BatchDate()
}

/// Only the fields the user filled in are applied to the selection.
data class BatchEdit(
    val projectId: String? = null,
    val clearProject: Boolean = false,
    val addTagIds: Set<String> = emptySet(),
    val removeTagIds: Set<String> = emptySet(),
    val due: BatchDate = BatchDate.Keep,
    val defer: BatchDate = BatchDate.Keep,
    val planned: BatchDate = BatchDate.Keep,
    val priority: String? = null,
    val clearPriority: Boolean = false,
    val flagged: Boolean? = null,
    val estimate: Int? = null,
    val clearEstimate: Boolean = false,
)

@Serializable
data class CleanupPlanDto(
    val projects: List<String> = emptyList(),
    val tasks: List<String> = emptyList(),
)

@Serializable
data class ChecklistDto(
    val id: String = "",
    val title: String = "",
    val completed: Boolean = false,
)

@Serializable
data class StampDto(
    val at: String,
    @SerialName("has_time") val hasTime: Boolean = false,
    /// "floating" keeps wall-clock time; an IANA zone id stores a fixed
    /// moment. Empty means legacy data whose `at` is already an instant.
    val zone: String = "",
) {
    val isFloating: Boolean get() = zone == "floating"

    /// Display time in the device zone plus the real UTC instant as the zone
    /// offset. Floating stamps store wall-clock fields encoded as UTC, so
    /// attach those fields to the system zone; fixed stamps are instants.
    fun local(): ZonedDateTime? = runCatching {
        val instant = Instant.parse(at)
        if (isFloating) {
            instant.atOffset(ZoneOffset.UTC).toLocalDateTime().atZone(ZoneId.systemDefault())
        } else {
            instant.atZone(ZoneId.systemDefault())
        }
    }.getOrNull()

    fun instantMillis(): Long? = local()?.toInstant()?.toEpochMilli()

    /// A short label for the date picker: Floating or the fixed IANA zone.
    fun zoneLabel(): String = if (isFloating) "Floating" else zone.ifEmpty { ZoneId.systemDefault().id }

    companion object {
        fun floating(date: LocalDate, time: LocalTime, hasTime: Boolean): StampDto {
            val clock = if (hasTime) time else LocalTime.MIDNIGHT
            return StampDto(
                at = date.atTime(clock).toInstant(ZoneOffset.UTC).toString(),
                hasTime = hasTime,
                zone = "floating",
            )
        }

        fun fixed(
            date: LocalDate,
            time: LocalTime,
            hasTime: Boolean,
            zone: ZoneId = ZoneId.systemDefault(),
        ): StampDto {
            val clock = if (hasTime) time else LocalTime.MIDNIGHT
            return StampDto(
                at = date.atTime(clock).atZone(zone).toInstant().toString(),
                hasTime = hasTime,
                zone = zone.id,
            )
        }
    }
}

/**
 * Keep task rows that can be shown at the top of a flat list: roots and
 * subtasks whose parent is not present in the same list.
 */
fun List<TaskView>.rootOrOrphans(): List<TaskView> {
    val ids = map { it.id }.toSet()
    return filter { it.parent == null || it.parent !in ids }
}

@Serializable
data class ProjectDto(
    val id: String,
    val name: String = "",
    val notes: String = "",
    val status: String = "active",
    val flagged: Boolean = false,
    @SerialName("completed_at") val completedAt: String? = null,
    @SerialName("dropped_at") val droppedAt: String? = null,
    val folder: String? = null,
    @SerialName("fullscreen_reminder") val fullscreenReminder: Boolean = false,
    @SerialName("next_review") val nextReview: String? = null,
    @SerialName("last_reviewed") val lastReviewed: String? = null,
    @SerialName("review_interval_days") val reviewIntervalDays: Int = 7,
    @SerialName("complete_with_last_action") val completeWithLastAction: Boolean = false,
    /// `null` is a legacy file that archived closed projects implicitly; `false`
    /// means the user explicitly unarchived a done/dropped project.
    val archived: Boolean? = null,
    @SerialName("task_order") val taskOrder: List<String> = emptyList(),
    val headings: List<ProjectHeadingDto> = emptyList(),
    val sequential: Boolean = false,
    val kind: String = "parallel",
    val icon: String = "project",
    val tags: List<String> = emptyList(),
    val attachments: List<String> = emptyList(),
    val due: StampDto? = null,
    val defer: StampDto? = null,
    val planned: StampDto? = null,
    val alerts: List<TaskAlertDto> = emptyList(),
    @SerialName("removed_notifications") val removedNotifications: Set<String> = emptySet(),
    @SerialName("custom_notifications") val customNotifications: List<StampDto> = emptyList(),
    @SerialName("created_at") val createdAt: String = "",
    @SerialName("modified_at") val modifiedAt: String = "",
)

val ProjectDto.isArchived: Boolean
    get() = archived ?: (status == "done" || status == "dropped")

val ProjectDto.isOpen: Boolean
    get() = status == "active" || status == "on_hold"

@Serializable
data class ProjectHeadingDto(
    val id: String = "",
    val title: String = "",
)

/// The unheaded part of a project followed by each heading in project order.
data class ProjectSection(
    val heading: ProjectHeadingDto?,
    val tasks: List<TaskView>,
)

/// Splits visible project roots into sections. Tasks under a missing heading
/// fall back to the unheaded section, as on the Mac.
fun Db.projectSections(project: ProjectDto, roots: List<TaskView>): List<ProjectSection> {
    if (project.headings.isEmpty()) return listOf(ProjectSection(null, roots))
    val known = project.headings.map { it.id }.toSet()
    val sections = mutableListOf(
        ProjectSection(
            heading = null,
            tasks = roots.filter { it.heading == null || it.heading !in known },
        ),
    )
    project.headings.forEach { heading ->
        sections += ProjectSection(
            heading = heading,
            tasks = roots.filter { it.heading == heading.id },
        )
    }
    return sections
}

@Serializable
data class FolderDto(
    val id: String,
    val name: String = "",
    val parent: String? = null,
    @SerialName("fullscreen_reminder") val fullscreenReminder: Boolean = false,
    @SerialName("child_order") val childOrder: List<JsonElement> = emptyList(),
)

@Serializable
data class TagDto(
    val id: String,
    val name: String = "",
    val parent: String? = null,
    val status: String = "available",
    val location: GeoDto? = null,
    @SerialName("child_order") val childOrder: List<String> = emptyList(),
)

@Serializable
data class PerspectiveDto(
    val id: String = "",
    val name: String = "",
    val filter: JsonElement? = null,
    @SerialName("group_by") val groupBy: String = "none",
    val sort: String = "manual",
    @SerialName("project_group_by") val projectGroupBy: String = "none",
    @SerialName("project_sort") val projectSort: String = "manual",
    @SerialName("show_completed") val showCompleted: Boolean = false,
    val position: Int = 0,
    val pinned: Boolean = false,
    val icon: String? = null,
    val description: String = "",
)

@Serializable
data class PairResponse(
    val token: String,
    @SerialName("device_id") val deviceId: String = "",
    @SerialName("device_name") val deviceName: String = "",
)

@Serializable
data class OpsResponse(
    val revision: Long = 0,
    val stale: Boolean = false,
    val results: List<OpResult> = emptyList(),
    val db: Db? = null,
)

@Serializable
data class OpResult(
    val id: String = "",
    val ok: Boolean = false,
    val error: String? = null,
    val duplicate: Boolean = false,
)

@Serializable
data class ApiErrorResponse(val error: String = "Something went wrong")

data class TaskEdit(
    val title: String,
    val notes: String,
    val project: String?,
    val heading: String? = null,
    val due: StampDto?,
    val defer: StampDto?,
    val planned: StampDto?,
    val priority: String?,
    val flagged: Boolean,
    val fullscreenReminder: Boolean,
    val reminderAt: StampDto?,
    val reminderMatchDue: Boolean,
    val estimateMin: Int?,
    val tags: Set<String>,
    val repeat: JsonElement? = null,
    /// Apply the priority to the whole repeating series, not just this task.
    val priorityAll: Boolean = false,
    val sequential: Boolean = false,
    val stepsOneOff: Boolean = false,
    val alerts: List<TaskAlertDto> = emptyList(),
    val removedNotifications: Set<String> = emptySet(),
    val customNotifications: List<StampDto> = emptyList(),
)

data class TaskView(
    val id: String,
    val title: String,
    val notes: String,
    val projectName: String?,
    val projectId: String?,
    val parent: String?,
    val tags: List<String>,
    val due: StampDto?,
    val defer: StampDto?,
    val planned: StampDto? = null,
    /// Effective dates including inherited project and parent dates.
    val effectiveDue: StampDto? = due,
    val effectiveDefer: StampDto? = defer,
    val effectivePlanned: StampDto? = planned,
    /// Effective tag ids and names including parent and project tags.
    val effectiveTagIds: List<String> = emptyList(),
    val effectiveTags: List<String> = tags,
    /// The raw repeat rule, so rows can draw the Mac's repeat summary.
    val repeat: JsonElement? = null,
    val flagged: Boolean,
    val fullscreenReminder: Boolean,
    val reminderAt: StampDto?,
    val reminderMatchDue: Boolean,
    val priority: String?,
    val completed: Boolean,
    val pending: Boolean,
    val checklistDone: Int,
    val checklistTotal: Int,
    val estimateMin: Int?,
    val attachments: List<String> = emptyList(),
    val completedAt: String? = null,
    val createdAt: String = "",
    val modifiedAt: String = "",
    val trashed: Boolean = false,
    /// The first unavailable tag (own or inherited) blocking this task.
    val blockedByTag: String? = null,
    /// The earlier task in a sequential list that must finish first.
    val blockedByTask: String? = null,
    /// Project name when this task belongs to an On Hold project.
    val blockedByProject: String? = null,
    /// True when the task belongs to a Single action project (no steps).
    val singleActionProject: Boolean = false,
    /// Project section this task is filed under, when the project has headings.
    val heading: String? = null,
)

val TaskDto.isActive: Boolean
    get() = !completed && trashedAt == null

fun repeatWeekdayName(index: Int): String? = when (index % 7) {
    0 -> "Sunday"
    1 -> "Monday"
    2 -> "Tuesday"
    3 -> "Wednesday"
    4 -> "Thursday"
    5 -> "Friday"
    else -> "Saturday"
}

fun repeatOrdinal(nth: Int): String = when (nth) {
    1 -> "first"
    2 -> "second"
    3 -> "third"
    4 -> "fourth"
    else -> "fifth"
}

/// Hourly and minute rules advance the clock, so the anchor they schedule from
/// must carry a time. A date-only anchor is refused instead of guessing one,
/// and the message names the due or defer date the rule uses.
fun repeatClockMessage(
    unit: String?,
    mode: String,
    due: StampDto?,
    defer: StampDto?,
): String? {
    if (unit != "hours" && unit != "minutes") return null
    val (anchor, label) = when {
        mode == "defer_another" && defer != null -> defer to "defer"
        mode == "defer_another" -> due to "due"
        due != null -> due to "due"
        else -> defer to "defer"
    }
    return if (anchor != null && !anchor.hasTime) {
        "Add a time to the $label date first"
    } else {
        null
    }
}

fun repeatNeedsClock(
    unit: String?,
    mode: String,
    due: StampDto?,
    defer: StampDto?,
): Boolean = repeatClockMessage(unit, mode, due, defer) != null

/// The Mac's row metadata for a repeat rule, e.g. "every 2 weeks (defer
/// another)" or "every Monday and Friday after completion for 6 times". The
/// row owns the glyph, so this is the label only.
fun repeatRowLabel(repeat: JsonElement?): String? {
    val rule = repeat as? JsonObject ?: return null
    val unit = (rule["unit"] as? JsonPrimitive)?.content ?: return null
    val every = (rule["every"] as? JsonPrimitive)?.content?.toIntOrNull()
        ?.coerceAtLeast(1) ?: 1
    val days = (rule["weekdays"] as? JsonArray)
        ?.mapNotNull { (it as? JsonPrimitive)?.content?.toIntOrNull() }
        ?.filter { it in 0..6 }
        ?.distinct()
        ?.sorted()
        .orEmpty()
    val pattern = rule["pattern"] as? JsonObject
    val patternKind = (pattern?.get("kind") as? JsonPrimitive)?.content
    val months = if (every == 1) "every month" else "every $every months"
    val cadence = when (patternKind) {
        "nth_weekday" -> {
            val nth = (pattern["nth"] as? JsonPrimitive)?.content?.toIntOrNull() ?: 1
            val weekday = (pattern["weekday"] as? JsonPrimitive)?.content?.toIntOrNull() ?: 1
            "the ${repeatOrdinal(nth)} ${repeatWeekdayName(weekday)} of $months"
        }
        "last_weekend_day" -> "the last weekend day of $months"
        else -> if (days.isEmpty()) {
            val noun = when (unit) {
                "minutes" -> "minute"
                "hours" -> "hour"
                "weeks" -> "week"
                "months" -> "month"
                "years" -> "year"
                else -> "day"
            }
            if (every == 1) "every $noun" else "every $every ${noun}s"
        } else {
            val names = days.map {
                when (it) {
                    0 -> "Sunday"
                    1 -> "Monday"
                    2 -> "Tuesday"
                    3 -> "Wednesday"
                    4 -> "Thursday"
                    5 -> "Friday"
                    else -> "Saturday"
                }
            }
            val joined = when (names.size) {
                1 -> names.first()
                2 -> "${names[0]} and ${names[1]}"
                else -> names.dropLast(1).joinToString(", ") + ", and " + names.last()
            }
            "every $joined"
        }
    }
    val schedule = if ((rule["schedule"] as? JsonPrimitive)?.content == "after_completion") {
        " after completion"
    } else {
        ""
    }
    val mode = if ((rule["mode"] as? JsonPrimitive)?.content == "defer_another") {
        " (defer another)"
    } else {
        ""
    }
    val endObject = rule["end"] as? JsonObject
    val endValue = (endObject?.get("date") as? JsonPrimitive)?.content
    val end = when ((endObject?.get("kind") as? JsonPrimitive)?.content) {
        "on_date" -> endValue?.let { " until $it" }.orEmpty()
        "after_count" -> endValue?.toIntOrNull()?.let { " for $it times" }.orEmpty()
        else -> ""
    }
    return "$cadence$schedule$mode$end"
}

/// A task opts into full-screen reminders itself, through a parent task, or
/// through its project or any folder above the project.
fun Db.reminderStamp(task: TaskDto): StampDto? =
    if (task.reminderMatchDue) effectiveDue(task) else task.reminderAt

/// Every full-screen reminder moment for a task: selected custom times when
/// present, otherwise the single derived due/reminder moment.
fun Db.fullscreenReminderStamps(task: TaskDto): List<StampDto> {
    val stamps = if (task.fullscreenNotifications.isNotEmpty()) {
        task.fullscreenNotifications.sorted().mapNotNull { seconds ->
            runCatching {
                val at = java.time.Instant.ofEpochSecond(seconds).toString()
                StampDto(at = at, hasTime = true, zone = ZoneId.systemDefault().id)
            }.getOrNull()
        }
    } else if (wantsFullscreenReminder(task)) {
        listOfNotNull(reminderStamp(task))
    } else {
        emptyList()
    }
    return stamps.sortedBy { it.instantMillis() }.distinctBy { it.instantMillis() }
}

fun Db.wantsFullscreenReminder(task: TaskDto): Boolean {
    if (task.fullscreenReminder) return true
    var parent = task.parent
    while (parent != null) {
        val ancestor = tasks[parent] ?: break
        if (ancestor.fullscreenReminder) return true
        parent = ancestor.parent
    }
    val project = effectiveProject(task) ?: return false
    if (!project.isArchived && project.fullscreenReminder) return true
    var folder = project.folder
    while (folder != null) {
        val node = folders[folder] ?: break
        if (node.fullscreenReminder) return true
        folder = node.parent
    }
    return false
}

/** Library manual order: projects in container order, then the inbox. */
fun Db.manualRank(): Map<String, Int> {
    val order = mutableListOf<String>()
    val seen = mutableSetOf<String>()
    val childrenByParent = tasks.values.groupBy { it.parent }
    val projectRoots = tasks.values
        .filter { it.parent == null && it.project != null }
        .groupBy { it.project!! }
    fun addTask(id: String) {
        if (!seen.add(id)) return
        val task = tasks[id] ?: return
        order += id
        val known = task.childOrder.toSet()
        task.childOrder.forEach { addTask(it) }
        childrenByParent[id].orEmpty()
            .filter { it.id !in known }
            .sortedBy { it.title.lowercase() }
            .forEach { addTask(it.id) }
    }
    val visitedProjects = mutableSetOf<String>()
    fun addProject(id: String) {
        val project = projects[id] ?: return
        visitedProjects += id
        val known = project.taskOrder.toSet()
        project.taskOrder.forEach { addTask(it) }
        projectRoots[id].orEmpty()
            .filter { it.id !in known }
            .sortedBy { it.title.lowercase() }
            .forEach { addTask(it.id) }
    }
    fun visit(node: JsonElement) {
        val obj = node as? JsonObject ?: return
        val id = (obj["id"] as? JsonPrimitive)?.content ?: return
        when ((obj["kind"] as? JsonPrimitive)?.content) {
            "project" -> addProject(id)
            "folder" -> {
                val fromFolder = folders[id]?.childOrder.orEmpty()
                val nested = (obj["child_order"] as? JsonArray)?.toList().orEmpty()
                (fromFolder.takeIf { it.isNotEmpty() } ?: nested).forEach { visit(it) }
            }
        }
    }
    root.forEach { visit(it) }
    projects.values
        .filter { it.id !in visitedProjects }
        .sortedBy { it.name.lowercase() }
        .forEach { addProject(it.id) }
    val roots = inboxOrder.ifEmpty {
        tasks.values.filter { it.project == null && it.parent == null }.map { it.id }
    }
    roots.forEach { addTask(it) }
    val knownRoots = roots.toSet()
    tasks.values
        .filter { it.project == null && it.parent == null && it.id !in knownRoots }
        .sortedBy { it.title.lowercase() }
        .forEach { addTask(it.id) }
    tasks.values.filter { it.id !in seen }.sortedBy { it.id }.forEach { addTask(it.id) }
    return order.withIndex().associate { it.value to it.index }
}

/** Searchable text for a task, matching the shared search haystack. */
fun Db.searchText(task: TaskDto): String {
    val parts = mutableListOf(task.title, task.notes)
    task.annotations.forEach { parts.add(it.text) }
    task.checklist.forEach { parts.add(it.title) }
    effectiveProject(task)?.let { project ->
        parts.add(project.name)
        parts.add(project.notes)
        folderPath(project.folder).takeIf { it.isNotEmpty() }?.let { parts.add(it) }
    }
    effectiveTagIds(task).forEach { id -> tags[id]?.name?.let { parts.add(it) } }
    var parent = task.parent
    var guard = 0
    while (parent != null && guard < 64) {
        val ancestor = tasks[parent] ?: break
        parts.add(ancestor.title)
        parent = ancestor.parent
        guard += 1
    }
    return parts.joinToString("\n").lowercase()
}

/** A task plus every descendant in its child hierarchy. */
fun Db.taskSubtreeIds(taskId: String): Set<String> {
    val out = linkedSetOf<String>()
    val childrenByParent = tasks.values.groupBy { it.parent }
    fun visit(id: String) {
        if (!out.add(id)) return
        childrenByParent[id].orEmpty().forEach { visit(it.id) }
    }
    visit(taskId)
    return out
}

fun Db.childrenByParent(
    includeCompleted: Boolean = false,
    includeArchived: Boolean = false,
): Map<String, List<TaskView>> {
    val children = taskViews(
        includeCompleted = includeCompleted,
        includeArchived = includeArchived,
    ).filter { it.parent != null }
    return children.groupBy { it.parent!! }
}

fun Db.taskViews(
    pending: Set<String> = emptySet(),
    includeCompleted: Boolean = false,
    includeTrashed: Boolean = false,
    includeArchived: Boolean = false,
): List<TaskView> {
    val rank = manualRank()
    return tasks.values
        .asSequence()
        .filter { task ->
            (includeCompleted || !task.completed) &&
                (includeTrashed || task.trashedAt == null) &&
                (includeArchived || !taskProjectIsArchived(task))
        }
        .sortedBy { rank[it.id] ?: Int.MAX_VALUE }
        .map { task -> viewOf(task, pending) }
        .toList()
}

/** Whether a task's project is archived (legacy closed projects count too). */
fun Db.taskProjectIsArchived(task: TaskDto): Boolean =
    effectiveProject(task)?.isArchived == true

/** A task is in Today/Forecast only while its project is open and unarchived. */
fun Db.taskProjectIsOpen(task: TaskDto): Boolean {
    val project = effectiveProject(task) ?: return true
    return project.isOpen && !project.isArchived
}

/// Every task that belongs to a project, including subtasks whose own project
/// field is empty because their parent carries it.
fun Db.projectTaskIds(project: String, includeCompleted: Boolean = false): Set<String> {
    return tasks.values
        .asSequence()
        .filter { task ->
            (includeCompleted || !task.completed) &&
                task.trashedAt == null &&
                effectiveProject(task)?.id == project
        }
        .map { it.id }
        .toSet()
}

fun Db.inbox(): List<TaskView> {
    val byId = tasks
    val order = inboxOrder.ifEmpty {
        byId.values.filter { it.project == null && it.parent == null }.map { it.id }
    }
    return order
        .mapNotNull { byId[it] }
        .filter {
            // Inbox means unscheduled, exactly as on the Mac: giving a task a
            // due or defer date moves it to Today or Forecast.
            it.isActive &&
                it.project == null &&
                it.parent == null &&
                it.due == null &&
                it.defer == null
        }
        .map { viewOf(it) }
}

fun Db.today(): List<TaskView> {
    val today = LocalDate.now()
    return tasks.values
        .asSequence()
        .filter { it.isActive && taskProjectIsOpen(it) }
        .filter { task ->
            val due = effectiveDue(task)?.local()?.toLocalDate()
            val planned = effectivePlanned(task)?.local()?.toLocalDate()
            val defer = effectiveDefer(task)?.local()?.toLocalDate()
            val duePastOrToday = due != null && !due.isAfter(today)
            val deferred = !duePastOrToday && defer != null && !defer.isAfter(today)
            val plannedPastOrToday = planned != null && !planned.isAfter(today)
            duePastOrToday || deferred || plannedPastOrToday
        }
        .sortedWith(
            compareBy(
                {
                    effectiveDue(it)?.instantMillis()
                        ?: effectivePlanned(it)?.instantMillis()
                        ?: Long.MAX_VALUE
                },
                { it.title.lowercase() },
            ),
        )
        .map { viewOf(it) }
        .toList()
}

/// Tasks a home-screen widget shows for one of its modes. Completed rows are
/// appended only when the widget opts in, newest first, so checking one off
/// leaves a short visible trail instead of making the row vanish.
fun Db.widgetTasks(mode: String, showCompleted: Boolean): List<TaskView> {
    val today = LocalDate.now()
    val active = when (mode) {
        "inbox" -> inbox()
        "upcoming" -> tasks.values
            .asSequence()
            .filter { it.isActive && it.parent == null && taskProjectIsOpen(it) }
            .filter { task ->
                val due = effectiveDue(task)?.local()?.toLocalDate()
                due != null && due.isAfter(today) && !due.isAfter(today.plusDays(14))
            }
            .sortedWith(
                compareBy({ effectiveDue(it)?.instantMillis() ?: Long.MAX_VALUE }, { it.title.lowercase() }),
            )
            .map { viewOf(it) }
            .toList()
        else -> today()
    }
    if (!showCompleted) return active
    val done = tasks.values
        .asSequence()
        .filter { it.completed && !taskProjectIsArchived(it) }
        .filter { task ->
            when (mode) {
                "inbox" -> task.project == null && task.parent == null
                "upcoming" -> {
                    val due = effectiveDue(task)?.local()?.toLocalDate()
                    due != null && due.isAfter(today) && !due.isAfter(today.plusDays(14))
                }
                else -> {
                    val completedToday = task.completedAt
                        ?.let { runCatching { Instant.parse(it) }.getOrNull() }
                        ?.atZone(ZoneId.systemDefault())
                        ?.toLocalDate() == today
                    completedToday || effectiveDue(task)?.local()?.toLocalDate() == today
                }
            }
        }
        .sortedByDescending { it.completedAt.orEmpty() }
        .take(3)
        .map { viewOf(it) }
        .toList()
    return active + done
}

fun Db.forecast(): Map<LocalDate, List<TaskView>> {
    val today = LocalDate.now()
    val horizon = today.plusDays(14)
    return tasks.values
        .asSequence()
        .filter { it.isActive && it.parent == null && taskProjectIsOpen(it) }
        .filter { task ->
            val due = effectiveDue(task)?.local()?.toLocalDate() ?: return@filter false
            !due.isAfter(horizon)
        }
        .map { viewOf(it) }
        .groupBy { it.effectiveDue?.local()?.toLocalDate() ?: today }
        .toSortedMap()
}

/// Forecast's dated tasks: due dates always, defer dates unless due-only, and
/// planned dates when the planned toggle is on. A task appears once per day
/// even when two of its dates land together.
fun TaskDto.latestStartDate(): LocalDate? {
    val dueStamp = due ?: return null
    val estimate = estimateMin ?: return null
    val local = dueStamp.local() ?: return null
    val anchor = if (dueStamp.hasTime) {
        local
    } else {
        local.toLocalDate().atTime(9, 0).atZone(local.zone)
    }
    return anchor.minusMinutes(estimate.toLong()).toLocalDate()
}

/** Latest start using the task's effective due date. */
fun Db.latestStartDate(task: TaskDto): LocalDate? {
    val dueStamp = effectiveDue(task) ?: return null
    val estimate = task.estimateMin ?: return null
    val local = dueStamp.local() ?: return null
    val anchor = if (dueStamp.hasTime) {
        local
    } else {
        local.toLocalDate().atTime(9, 0).atZone(local.zone)
    }
    return anchor.minusMinutes(estimate.toLong()).toLocalDate()
}

fun Db.forecastTaskDays(
    dueOnly: Boolean,
    includePlanned: Boolean,
    includeLatestStart: Boolean = false,
): Map<LocalDate, List<TaskView>> {
    val days = sortedMapOf<LocalDate, LinkedHashMap<String, TaskView>>()
    val today = LocalDate.now()
    for (task in tasks.values) {
        if (!task.isActive) continue
        if (!taskProjectIsOpen(task)) continue
        val dates = linkedSetOf<LocalDate>()
        val due = effectiveDue(task)?.local()?.toLocalDate()
        val defer = effectiveDefer(task)?.local()?.toLocalDate()
        val planned = effectivePlanned(task)?.local()?.toLocalDate()
        due?.let { dates += it }
        if (!dueOnly) {
            if (defer != null && !defer.isBefore(today)) dates += defer
            if (includePlanned) planned?.let { dates += it }
            if (includeLatestStart) latestStartDate(task)?.let { dates += it }
        }
        for (date in dates) {
            days.getOrPut(date) { linkedMapOf() }[task.id] = viewOf(task)
        }
    }
    return days.mapValues { (_, values) ->
        values.values.sortedWith(
            compareBy(
                {
                    it.effectiveDue?.local()?.toLocalDate()
                        ?: it.effectivePlanned?.local()?.toLocalDate()
                        ?: it.effectiveDefer?.local()?.toLocalDate()
                },
                { it.title.lowercase() },
            ),
        )
    }
}

/// Project deadlines on their due date, plus defer and planned dates unless
/// due-only. A project appears once per day.
fun Db.forecastProjectDays(
    dueOnly: Boolean,
    includePlanned: Boolean,
): Map<LocalDate, List<ProjectDto>> {
    val days = sortedMapOf<LocalDate, LinkedHashMap<String, ProjectDto>>()
    for (project in projects.values) {
        if (project.isArchived || !project.isOpen) continue
        val dates = linkedSetOf<LocalDate>()
        project.due?.local()?.toLocalDate()?.let { dates += it }
        if (!dueOnly) {
            project.defer?.local()?.toLocalDate()?.let { dates += it }
            if (includePlanned) project.planned?.local()?.toLocalDate()?.let { dates += it }
        }
        for (date in dates) {
            days.getOrPut(date) { linkedMapOf() }[project.id] = project
        }
    }
    return days.mapValues { (_, values) ->
        values.values.sortedWith(
            compareBy(
                {
                    it.due?.local()?.toLocalDate()
                        ?: it.planned?.local()?.toLocalDate()
                        ?: it.defer?.local()?.toLocalDate()
                },
                { it.name.lowercase() },
            ),
        )
    }
}

/// Undated tasks that belong in Forecast because of the chosen tag or the
/// flagged option. Tagged wins, matching the Mac.
fun Db.forecastUndated(): Pair<List<TaskView>, List<TaskView>> {
    val tagged = mutableListOf<TaskView>()
    val flagged = mutableListOf<TaskView>()
    val tag = settings.forecastTag
    for (task in tasks.values) {
        if (!task.isActive) continue
        if (!taskProjectIsOpen(task)) continue
        if (effectiveDue(task) != null || effectiveDefer(task) != null || effectivePlanned(task) != null) {
            continue
        }
        if (tag != null && effectiveTagIds(task).contains(tag)) {
            tagged += viewOf(task)
        } else if (settings.forecastFlagged && task.flagged) {
            flagged += viewOf(task)
        }
    }
    return tagged.sortedBy { it.title.lowercase() } to
        flagged.sortedBy { it.title.lowercase() }
}

fun Db.viewOf(task: TaskDto, pending: Set<String> = emptySet()): TaskView {
    val effective = effectiveProject(task)
    val effectiveTagIds = effectiveTagIds(task).sorted()
    return TaskView(
        id = task.id,
        title = task.title,
        notes = task.notes,
        projectName = task.project?.let { projects[it]?.name },
        projectId = task.project,
        parent = task.parent,
        tags = task.tags.mapNotNull { tags[it]?.name },
        due = task.due,
        defer = task.defer,
        planned = task.planned,
        effectiveDue = effectiveDue(task),
        effectiveDefer = effectiveDefer(task),
        effectivePlanned = effectivePlanned(task),
        effectiveTagIds = effectiveTagIds,
        effectiveTags = effectiveTagIds.mapNotNull { tags[it]?.name },
        repeat = task.repeat,
        flagged = task.flagged,
        fullscreenReminder = task.fullscreenReminder,
        reminderAt = task.reminderAt,
        reminderMatchDue = task.reminderMatchDue,
        priority = task.priority,
        completed = task.completed,
        pending = task.id in pending,
        checklistDone = task.checklist.count { it.completed },
        checklistTotal = task.checklist.size,
        estimateMin = task.estimateMin,
        attachments = task.attachments,
        completedAt = task.completedAt,
        createdAt = task.createdAt,
        modifiedAt = task.modifiedAt,
        trashed = task.trashedAt != null,
        blockedByTag = tagBlocking(task)?.name,
        blockedByTask = sequenceBlocker(task.id)?.title,
        blockedByProject = effective?.takeIf { it.status == "on_hold" }?.name,
        singleActionProject = effective?.kind == "single_actions",
        heading = task.heading,
    )
}

fun StampDto.label(): String {
    val moment = local() ?: return ""
    val date = moment.toLocalDate()
    val today = LocalDate.now()
    val clock = if (hasTime) {
        moment.format(DateTimeFormatter.ofPattern("HH:mm", Locale.getDefault()))
    } else {
        ""
    }
    val day = when {
        date == today -> "Today"
        date == today.minusDays(1) -> "Yesterday"
        date == today.plusDays(1) -> "Tomorrow"
        date.year == today.year -> {
            moment.format(DateTimeFormatter.ofPattern("EEE, d MMM", Locale.getDefault()))
        }
        else -> moment.format(DateTimeFormatter.ofPattern("d MMM yyyy", Locale.getDefault()))
    }
    return if (clock.isEmpty()) day else "$day · $clock"
}

fun StampDto.isToday(): Boolean = local()?.toLocalDate() == LocalDate.now()

fun StampDto.isOverdue(): Boolean {
    val moment = local() ?: return false
    val now = ZonedDateTime.now()
    return if (hasTime) moment.isBefore(now) else moment.toLocalDate().isBefore(LocalDate.now())
}

fun Db.completedTasks(): List<TaskView> {
    val days = settings.showCompletedDays.toLong().coerceAtLeast(1)
    val cutoff = System.currentTimeMillis() - days * 24 * 60 * 60 * 1000
    return taskViews(includeCompleted = true)
        .filter { it.completed && !it.trashed }
        .filter { task ->
            task.completedAt?.let {
                runCatching { Instant.parse(it).toEpochMilli() }.getOrNull()
            }?.let { it >= cutoff } == true
        }
        .sortedByDescending { it.completedAt.orEmpty() }
}

fun Db.trashedTasks(): List<TaskView> =
    taskViews(includeCompleted = true, includeTrashed = true, includeArchived = true)
        .filter { task ->
            task.trashed && (task.parent == null || tasks[task.parent]?.trashedAt == null)
        }
        .sortedByDescending { it.modifiedAt }

fun Db.archivedProjects(): List<ProjectDto> =
    projects.values
        .filter { it.isArchived }
        .sortedBy { it.name.lowercase() }

fun Db.reviewProjects(): List<ProjectDto> =
    projects.values
        .filter { it.isOpen && !it.isArchived }
        .filter { project ->
            val next = project.nextReview ?: return@filter false
            runCatching { LocalDate.parse(next) }.getOrNull()?.let { !it.isAfter(LocalDate.now()) } == true
        }
        .sortedBy { it.nextReview.orEmpty() }

fun Db.flaggedTasks(): List<TaskView> =
    taskViews().filter { it.flagged }

/// Children in their outline order, with any child missing from the parent's
/// order appended by title so a hand-edited library still shows everything.
fun Db.orderedChildTasks(parentId: String): List<TaskDto> {
    val parent = tasks[parentId] ?: return emptyList()
    val seen = mutableSetOf<String>()
    val result = mutableListOf<TaskDto>()
    parent.childOrder.forEach { id ->
        tasks[id]?.takeIf { it.parent == parentId && it.isActive }?.let {
            result.add(it)
            seen.add(id)
        }
    }
    tasks.values
        .filter { it.parent == parentId && it.isActive && it.id !in seen }
        .sortedBy { it.title.lowercase() }
        .forEach { result.add(it) }
    return result
}

fun Db.priorityGroups(): List<Pair<String, List<TaskView>>> {
    val views = taskViews()
    return listOf(
        "High" to views.filter { it.priority == "high" },
        "Medium" to views.filter { it.priority == "medium" },
        "Low" to views.filter { it.priority == "low" },
    ).filter { it.second.isNotEmpty() }
}

fun Db.changedTasks(days: Long = settings.changedDays.toLong()): List<TaskView> {
    val cutoff = System.currentTimeMillis() - days.coerceAtLeast(1) * 24 * 60 * 60 * 1000
    return taskViews()
        .filter { task ->
            runCatching { Instant.parse(task.modifiedAt).toEpochMilli() }
                .getOrNull()
                ?.let { it >= cutoff } == true
        }
        .sortedByDescending { it.modifiedAt }
}

fun Db.attachmentTasks(): List<TaskView> =
    taskViews().filter { it.attachments.isNotEmpty() }

private fun Db.tagFamily(tagId: String): Set<String> {
    val ids = mutableSetOf(tagId)
    var changed = true
    while (changed) {
        changed = false
        tags.values.forEach { tag ->
            if (tag.parent in ids && ids.add(tag.id)) changed = true
        }
    }
    return ids
}

/// Own tags plus parent task tags and the effective project's tags, matching
/// the shared query engine's inherited tags.
fun Db.effectiveTagIds(task: TaskDto): Set<String> {
    val out = task.tags.toMutableSet()
    var parent = task.parent
    var guard = 0
    while (parent != null && guard < 64) {
        val ancestor = tasks[parent] ?: break
        out.addAll(ancestor.tags)
        parent = ancestor.parent
        guard += 1
    }
    effectiveProject(task)?.tags?.let { out.addAll(it) }
    return out
}

/// Distinct active tasks carrying at least one effective tag. The Tags
/// destination is a list of tag rows, but its drawer badge counts the work
/// behind them.
fun Db.taggedTaskCount(): Int =
    tasks.values.count {
        it.isActive && !taskProjectIsArchived(it) && effectiveTagIds(it).isNotEmpty()
    }

/// Distinct active tasks carrying an effective tag that has a place attached.
fun Db.geotaggedTaskCount(): Int {
    val located = tags.values.filter { it.location != null }.map { it.id }.toSet()
    return tasks.values.count {
        it.isActive && !taskProjectIsArchived(it) &&
            effectiveTagIds(it).any { id -> id in located }
    }
}

fun Db.tasksForTag(tagId: String): List<TaskView> {
    val ids = tagFamily(tagId)
    return tasks.values
        .asSequence()
        .filter {
            it.isActive && !taskProjectIsArchived(it) && effectiveTagIds(it).any { id -> id in ids }
        }
        .map { viewOf(it) }
        .toList()
}

/** Distance in kilometres between two coordinates on the globe. */
fun geoDistanceKm(origin: GeoDto, place: GeoDto): Double {
    val earth = 6371.0
    val dLat = Math.toRadians(place.lat - origin.lat)
    val dLon = Math.toRadians(place.lon - origin.lon)
    val a = kotlin.math.sin(dLat / 2) * kotlin.math.sin(dLat / 2) +
        kotlin.math.cos(Math.toRadians(origin.lat)) *
        kotlin.math.cos(Math.toRadians(place.lat)) *
        kotlin.math.sin(dLon / 2) * kotlin.math.sin(dLon / 2)
    return earth * 2 * kotlin.math.atan2(kotlin.math.sqrt(a), kotlin.math.sqrt(1 - a))
}

/**
 * Tasks per located tag, assigning each open task once to its nearest located
 * effective tag, matching the shared Nearby query instead of counting a task
 * under every located tag it carries.
 */
fun Db.nearbyPlaceCounts(origin: GeoDto?): Map<String, Int> {
    val counts = mutableMapOf<String, Int>()
    for (task in tasks.values) {
        if (!task.isActive || !taskProjectIsOpen(task)) continue
        var bestTag: String? = null
        var bestDistance = Double.MAX_VALUE
        for (tagId in effectiveTagIds(task)) {
            val location = tags[tagId]?.location ?: continue
            val distance = origin?.let { geoDistanceKm(it, location) } ?: 0.0
            if (bestTag == null || distance < bestDistance) {
                bestTag = tagId
                bestDistance = distance
            }
        }
        if (bestTag != null) counts[bestTag] = (counts[bestTag] ?: 0) + 1
    }
    return counts
}

/**
 * One pass over the open tasks for every known tag's usage count, including
 * child-tag roll-up: a task carrying a child tag counts for its ancestors too.
 */
fun Db.tagUsageCounts(): Map<String, Int> {
    val counts = tags.keys.associateWith { 0 }.toMutableMap()
    for (task in tasks.values) {
        if (task.completed || task.trashedAt != null || taskProjectIsArchived(task)) continue
        val hit = mutableSetOf<String>()
        for (tagId in effectiveTagIds(task)) {
            var cursor: String? = tagId
            var guard = 0
            while (cursor != null && guard < 64) {
                if (cursor in counts) hit += cursor
                cursor = tags[cursor]?.parent
                guard += 1
            }
        }
        hit.forEach { counts[it] = counts.getValue(it) + 1 }
    }
    return counts
}

fun Db.tagUsageCount(tagId: String): Int {
    val ids = tagFamily(tagId)
    return tasks.values.count { task ->
        !task.completed && task.trashedAt == null && !taskProjectIsArchived(task) &&
            effectiveTagIds(task).any { it in ids }
    }
}

/// The URL part of an attachment. A named link stores `url<TAB>name`.
fun attachmentUrl(value: String): String = value.substringBefore('\t')

/// The name shown in an attachment row: the optional name, or the last path
/// segment for an unnamed link or file.
fun attachmentDisplayName(value: String): String {
    val name = value.substringAfter('\t', "").trim()
    if (name.isNotEmpty()) return name
    return value.substringAfterLast('/')
}

/// Files the phone can render itself: images and PDFs.
fun canPreviewAttachment(path: String): Boolean {
    if (path.startsWith("http://") || path.startsWith("https://")) return false
    val extension = path.substringAfterLast('.', "").lowercase()
    return extension in setOf("png", "jpg", "jpeg", "webp", "gif", "bmp", "pdf")
}

/// The site's own favicon. Fetching it from the host avoids a third-party
/// favicon service; Coil shows the chain icon when it is missing.
fun faviconUrls(value: String): List<String> {
    val url = attachmentUrl(value)
    val host = runCatching { java.net.URI(url).host }.getOrNull() ?: return emptyList()
    val schemes = if (url.startsWith("http://")) listOf("http", "https") else listOf("https", "http")
    return schemes.flatMap { scheme ->
        listOf(
            "$scheme://$host/favicon.ico",
            "$scheme://$host/favicon.png",
            "$scheme://$host/apple-touch-icon.png",
            "$scheme://$host/apple-touch-icon-precomposed.png",
        )
    }
}

fun linkWithName(url: String, name: String): String {
    val trimmed = name.trim()
    return if (trimmed.isEmpty()) url.trim() else "${url.trim()}\t$trimmed"
}

/// The first tag in a task's own or project's tag chain that is not
/// available. The chain includes ancestors, matching the Mac's inherited
/// blocked/on-hold rules.
fun Db.tagBlocking(task: TaskDto): TagDto? {
    for (id in effectiveTagIds(task)) {
        var tag = tags[id]
        while (tag != null) {
            if (tag.status != "available") return tag
            tag = tag.parent?.let { tags[it] }
        }
    }
    return null
}

/// True when the tag or any ancestor is blocked or on hold.
fun Db.tagIsBlocked(tagId: String): Boolean {
    var tag = tags[tagId]
    while (tag != null) {
        if (tag.status != "available") return true
        tag = tag.parent?.let { tags[it] }
    }
    return false
}

fun tagStatusLabel(status: String): String = when (status) {
    "blocked" -> "Blocked"
    "on_hold" -> "On Hold"
    else -> "Available"
}

/// A tag's `parent/child` path, as the batch and quick-entry commands expect.
fun Db.tagPath(id: String): String? {
    val names = mutableListOf<String>()
    var cursor: TagDto? = tags[id]
    var guard = 0
    while (cursor != null && guard < 64) {
        names.add(0, cursor.name)
        cursor = cursor.parent?.let { tags[it] }
        guard += 1
    }
    return names.takeIf { it.isNotEmpty() }?.joinToString("/")
}

/// The project a task belongs to, following parents when a subtask omits it.
fun Db.effectiveProject(task: TaskDto): ProjectDto? {
    var cursor = task.parent
    var guard = 0
    while (cursor != null && guard < 64) {
        val ancestor = tasks[cursor] ?: break
        ancestor.project?.let { return projects[it] }
        cursor = ancestor.parent
        guard += 1
    }
    return task.project?.let { projects[it] }
}

private fun stampMillis(stamp: StampDto): Long? = stamp.instantMillis()

/// Effective dates mirror the core: due is the earliest imposed by the task,
/// its parents and project; defer is the latest; planned is the first found.
fun Db.effectiveDue(task: TaskDto): StampDto? {
    var earliest = task.due
    var cursor = task.parent
    var guard = 0
    while (cursor != null && guard < 64) {
        val parent = tasks[cursor] ?: break
        val due = parent.due
        if (due != null && (earliest == null || (stampMillis(due) ?: Long.MAX_VALUE) < (stampMillis(earliest) ?: Long.MAX_VALUE))) {
            earliest = due
        }
        cursor = parent.parent
        guard += 1
    }
    effectiveProject(task)?.due?.let { due ->
        if (earliest == null || (stampMillis(due) ?: Long.MAX_VALUE) < (stampMillis(earliest) ?: Long.MAX_VALUE)) {
            earliest = due
        }
    }
    return earliest
}

fun Db.effectiveDefer(task: TaskDto): StampDto? {
    var latest = task.defer
    var cursor = task.parent
    var guard = 0
    while (cursor != null && guard < 64) {
        val parent = tasks[cursor] ?: break
        val defer = parent.defer
        if (defer != null && (latest == null || (stampMillis(defer) ?: Long.MIN_VALUE) > (stampMillis(latest) ?: Long.MIN_VALUE))) {
            latest = defer
        }
        cursor = parent.parent
        guard += 1
    }
    effectiveProject(task)?.defer?.let { defer ->
        if (latest == null || (stampMillis(defer) ?: Long.MIN_VALUE) > (stampMillis(latest) ?: Long.MIN_VALUE)) {
            latest = defer
        }
    }
    return latest
}

fun Db.effectivePlanned(task: TaskDto): StampDto? {
    if (task.planned != null) return task.planned
    var cursor = task.parent
    var guard = 0
    while (cursor != null && guard < 64) {
        val parent = tasks[cursor] ?: break
        if (parent.planned != null) return parent.planned
        cursor = parent.parent
        guard += 1
    }
    return effectiveProject(task)?.planned
}

/// The On Hold project that blocks completing this task, if any.
fun Db.onHoldProjectFor(taskId: String): ProjectDto? {
    val task = tasks[taskId] ?: return null
    return effectiveProject(task)?.takeIf { it.status == "on_hold" }
}

/// A folder's `Parent / Child` path, or an empty string when unknown.
fun Db.folderPath(id: String?): String {
    val names = mutableListOf<String>()
    var cursor = id
    var guard = 0
    while (cursor != null && guard < 64) {
        val folder = folders[cursor] ?: break
        names.add(0, folder.name)
        cursor = folder.parent
        guard += 1
    }
    return names.joinToString(" / ")
}

/// True when a project is inside the current focus. An empty focus allows all.
fun Db.focusAllowsProject(projectId: String, targets: Collection<String>): Boolean {
    if (targets.isEmpty()) return true
    val project = projects[projectId] ?: return false
    if ("project:$projectId" in targets) return true
    val focusedFolders = targets
        .filter { it.startsWith("folder:") }
        .map { it.removePrefix("folder:") }
        .toSet()
    if (focusedFolders.isEmpty()) return false
    var folder = project.folder
    var guard = 0
    while (folder != null && guard < 64) {
        if (folder in focusedFolders) return true
        folder = folders[folder]?.parent
        guard += 1
    }
    return false
}

fun Db.focusAllowsTask(task: TaskDto, targets: Collection<String>): Boolean {
    if (targets.isEmpty()) return true
    val project = effectiveProject(task) ?: return false
    return focusAllowsProject(project.id, targets)
}

/// The focused folder, its ancestors and its descendants; for project focus
/// the folders above the project.
fun Db.focusAllowsFolder(folderId: String, targets: Collection<String>): Boolean {
    if (targets.isEmpty()) return true
    fun isAncestor(ancestor: String, node: String?): Boolean {
        var current = node
        var guard = 0
        while (current != null && guard < 64) {
            if (current == ancestor) return true
            current = folders[current]?.parent
            guard += 1
        }
        return false
    }
    val focusedFolders = targets
        .filter { it.startsWith("folder:") }
        .map { it.removePrefix("folder:") }
    val focusedProjects = targets
        .filter { it.startsWith("project:") }
        .map { it.removePrefix("project:") }
    if (focusedFolders.any { it == folderId || isAncestor(it, folderId) || isAncestor(folderId, it) }) {
        return true
    }
    return focusedProjects.any { projectId ->
        val folder = projects[projectId]?.folder
        folder != null && isAncestor(folderId, folder)
    }
}

fun Db.focusLabel(key: String): String = when {
    key.startsWith("project:") -> {
        val id = key.removePrefix("project:")
        val project = projects[id] ?: return "Missing project"
        val folder = folderPath(project.folder)
        if (folder.isEmpty()) project.name else "$folder / ${project.name}"
    }
    key.startsWith("folder:") -> folderPath(key.removePrefix("folder:")).ifEmpty { "Missing folder" }
    else -> "Focus"
}

fun Db.focusLabels(targets: Collection<String>): List<String> = targets.map { focusLabel(it) }

/// A copy of the library scoped to focus targets. Every perspective, count
/// and search reads this copy, while edits still go through the full library.
fun Db.scopedToFocus(targets: Collection<String>): Db {
    if (targets.isEmpty()) return this
    val allowedProjects = projects.values
        .filter { focusAllowsProject(it.id, targets) }
        .map { it.id }
        .toSet()
    val allowedFolders = folders.values
        .filter { focusAllowsFolder(it.id, targets) }
        .map { it.id }
        .toSet()
    val allowedTasks = tasks.values
        .filter { focusAllowsTask(it, targets) }
        .map { it.id }
        .toSet()
    fun filterContainers(list: List<JsonElement>): List<JsonElement> = list.filter { element ->
        val node = element as? JsonObject ?: return@filter false
        val kind = (node["kind"] as? JsonPrimitive)?.content
        val id = (node["id"] as? JsonPrimitive)?.content ?: return@filter false
        when (kind) {
            "project" -> id in allowedProjects
            "folder" -> id in allowedFolders
            else -> false
        }
    }
    val scopedTasks = tasks
        .filterKeys { it in allowedTasks }
        .mapValues { (_, task) ->
            task.copy(childOrder = task.childOrder.filter { it in allowedTasks })
        }
    val scopedProjects = projects
        .filterKeys { it in allowedProjects }
        .mapValues { (_, project) ->
            project.copy(taskOrder = project.taskOrder.filter { it in allowedTasks })
        }
    val scopedFolders = folders
        .filterKeys { it in allowedFolders }
        .mapValues { (_, folder) ->
            folder.copy(childOrder = filterContainers(folder.childOrder))
        }
    val usedTags = mutableSetOf<String>()
    fun keepTag(tagId: String) {
        var current: String? = tagId
        var guard = 0
        while (current != null && guard < 64) {
            if (!usedTags.add(current)) break
            current = tags[current]?.parent
            guard += 1
        }
    }
    scopedTasks.values.forEach { task -> task.tags.forEach(::keepTag) }
    scopedProjects.values.forEach { project -> project.tags.forEach(::keepTag) }
    return copy(
        tasks = scopedTasks,
        projects = scopedProjects,
        folders = scopedFolders,
        tags = tags.filterKeys { it in usedTags },
        root = filterContainers(root),
        inboxOrder = inboxOrder.filter { it in allowedTasks },
    )
}

/// Whether a task can be worked on right now, matching the Mac's availability
/// rules: open project, defer dates passed, parent available, no blocked tag
/// and no earlier task in a sequential list.
fun Db.isAvailableNow(task: TaskView): Boolean {
    if (task.completed) return false
    val now = ZonedDateTime.now()
    if (task.effectiveDefer?.local()?.isAfter(now) == true) return false
    val dto = tasks[task.id]
    if (dto != null) {
        val hasOpenDependency = dto.depends.any { id ->
            tasks[id]?.let { dep -> !dep.completed && dep.trashedAt == null } == true
        }
        if (hasOpenDependency) return false
    }
    var projectId = task.projectId
    var parentId = task.parent
    while (parentId != null) {
        val parent = tasks[parentId] ?: break
        if (parent.completed) return false
        if (effectiveDefer(parent)?.local()?.isAfter(now) == true) return false
        if (tagBlocking(parent) != null) return false
        if (sequenceBlocker(parent.id) != null) return false
        parentId = parent.parent
    }
    val project = (dto?.let { effectiveProject(it) } ?: projectId?.let { projects[it] })
    if (project != null) {
        if (project.status != "active" || project.isArchived) return false
        if (project.defer?.local()?.isAfter(now) == true) return false
    }
    if (dto != null && tagBlocking(dto) != null) return false
    if (dto == null && task.blockedByTag != null) return false
    return sequenceBlocker(task.id) == null
}

/** The first available action in its project outline (Mac First Available). */
fun Db.isFirstAvailable(task: TaskView): Boolean {
    if (!isAvailableNow(task)) return false
    val dto = tasks[task.id] ?: return false
    val project = effectiveProject(dto) ?: return true
    if (!project.isOpen || project.isArchived) return false
    if (project.kind == "single_actions") return true
    val ordered = mutableListOf<String>()
    fun visit(id: String) {
        val item = tasks[id] ?: return
        ordered += id
        item.childOrder.forEach(::visit)
    }
    project.taskOrder.forEach(::visit)
    val first = ordered.firstOrNull { id ->
        val candidate = tasks[id] ?: return@firstOrNull false
        !candidate.completed && candidate.trashedAt == null &&
            isAvailableNow(viewOf(candidate))
    }
    return first == task.id
}

/// The earlier incomplete task that blocks this one in a sequential list, or
/// null when completing it is allowed.
fun Db.sequenceBlocker(taskId: String): TaskDto? {
    val task = tasks[taskId] ?: return null
    if (task.completed) return null
    val parent = task.parent?.let { tasks[it] }
    val project = task.project?.let { projects[it] }
    val (order, sequential) = when {
        parent != null -> parent.childOrder to parent.sequential
        project != null -> project.taskOrder to (project.sequential || project.kind == "sequential")
        else -> return null
    }
    if (!sequential) return null
    for (id in order) {
        if (id == taskId) break
        val sibling = tasks[id] ?: continue
        if (!sibling.completed) return sibling
    }
    return null
}
