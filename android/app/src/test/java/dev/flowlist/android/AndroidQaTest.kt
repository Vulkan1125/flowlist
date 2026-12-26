package dev.flowlist.android

import dev.flowlist.android.data.Db
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.PerspectiveDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.TaskAlertDto
import dev.flowlist.android.data.TaskDto
import dev.flowlist.android.data.addTaskCommand
import dev.flowlist.android.data.archivedProjects
import dev.flowlist.android.data.changedTasks
import dev.flowlist.android.data.completedTasks
import dev.flowlist.android.data.effectiveDue
import dev.flowlist.android.data.forecastTaskDays
import dev.flowlist.android.data.forecastUndated
import dev.flowlist.android.data.geotaggedTaskCount
import dev.flowlist.android.data.isAvailableNow
import dev.flowlist.android.data.isFirstAvailable
import dev.flowlist.android.data.isArchived
import dev.flowlist.android.data.isOpen
import dev.flowlist.android.data.reminderStamp
import dev.flowlist.android.data.reviewProjects
import dev.flowlist.android.data.taggedTaskCount
import dev.flowlist.android.data.tagUsageCount
import dev.flowlist.android.data.tagBlocking
import dev.flowlist.android.data.tasksForTag
import dev.flowlist.android.data.taskProjectIsArchived
import dev.flowlist.android.data.taskProjectIsOpen
import dev.flowlist.android.data.taskViews
import dev.flowlist.android.data.today
import dev.flowlist.android.data.viewOf
import dev.flowlist.android.data.chunkPendingOps
import dev.flowlist.android.data.PendingOp
import dev.flowlist.android.data.childrenByParent
import dev.flowlist.android.data.fullscreenReminderStamps
import dev.flowlist.android.data.manualRank
import dev.flowlist.android.data.rootOrOrphans
import dev.flowlist.android.data.searchText
import dev.flowlist.android.data.taskSubtreeIds
import dev.flowlist.android.data.trashedTasks
import dev.flowlist.android.data.createProjectCommand
import dev.flowlist.android.data.isNewerVersion
import dev.flowlist.android.notify.itemReminders
import dev.flowlist.android.ui.PerspectiveDraft
import dev.flowlist.android.ui.elasticSwipeOffset
import dev.flowlist.android.ui.toFilter
import dev.flowlist.android.ui.countPerspectiveTasks
import dev.flowlist.android.ui.groupLabel
import dev.flowlist.android.ui.matchingProjects
import dev.flowlist.android.ui.matchingPerspectiveTasks
import dev.flowlist.android.data.effectiveProject
import dev.flowlist.android.ui.sortTasks
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import dev.flowlist.android.data.projectTaskIds
import dev.flowlist.android.data.tagUsageCounts
import dev.flowlist.android.data.nearbyPlaceCounts
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime

class AndroidQaTest {
    private fun stamp(date: LocalDate, time: LocalTime = LocalTime.NOON, hasTime: Boolean = true) =
        StampDto.fixed(date, time, hasTime)

    @Test
    fun legacy_and_explicit_archive_flags_filter_projects_and_tasks() {
        val db = Db(
            projects = mapOf(
                "legacy" to ProjectDto(id = "legacy", name = "Legacy", status = "done"),
                "unarchived" to ProjectDto(
                    id = "unarchived",
                    name = "Unarchived",
                    status = "done",
                    archived = false,
                ),
                "archivedActive" to ProjectDto(
                    id = "archivedActive",
                    name = "Archived active",
                    status = "active",
                    archived = true,
                ),
                "open" to ProjectDto(id = "open", name = "Open"),
            ),
            tasks = mapOf(
                "legacyTask" to TaskDto(id = "legacyTask", title = "Legacy task", project = "legacy"),
                "archivedTask" to TaskDto(
                    id = "archivedTask",
                    title = "Archived task",
                    project = "archivedActive",
                    flagged = true,
                ),
                "openTask" to TaskDto(id = "openTask", title = "Open task", project = "open"),
            ),
        )
        assertTrue(db.projects.getValue("legacy").isArchived)
        assertFalse(db.projects.getValue("unarchived").isArchived)
        assertTrue(db.projects.getValue("archivedActive").isArchived)
        assertEquals(setOf("legacy", "archivedActive"), db.archivedProjects().map { it.id }.toSet())
        assertFalse(db.projects.getValue("legacy").isOpen)
        assertTrue(db.projects.getValue("open").isOpen)
        assertTrue(db.taskProjectIsArchived(db.tasks.getValue("archivedTask")))
        assertFalse(db.taskProjectIsArchived(db.tasks.getValue("openTask")))
        assertFalse(db.taskProjectIsOpen(db.tasks.getValue("legacyTask")))
        assertEquals(listOf("openTask"), db.taskViews().map { it.id })
        assertEquals(
            setOf("legacyTask", "archivedTask", "openTask"),
            db.taskViews(includeArchived = true).map { it.id }.toSet(),
        )
        assertTrue(db.taskViews().none { it.flagged })
        assertEquals(
            listOf("open", "unarchived"),
            matchingProjects(
                db,
                PerspectiveDto(showCompleted = true),
            ).map { it.id },
        )
    }

    @Test
    fun today_uses_effective_dates_deferred_today_and_open_projects() {
        val today = LocalDate.now()
        val db = Db(
            projects = mapOf(
                "project" to ProjectDto(
                    id = "project",
                    name = "Project",
                    due = stamp(today, hasTime = false),
                ),
                "archived" to ProjectDto(
                    id = "archived",
                    name = "Archived",
                    status = "active",
                    archived = true,
                ),
            ),
            tasks = mapOf(
                "inherited" to TaskDto(id = "inherited", title = "Inherited", project = "project"),
                "deferred" to TaskDto(
                    id = "deferred",
                    title = "Deferred today",
                    defer = stamp(today, hasTime = false),
                    due = stamp(today.plusDays(1), hasTime = false),
                ),
                "planned" to TaskDto(
                    id = "planned",
                    title = "Planned today",
                    planned = stamp(today, hasTime = false),
                ),
                "overdue" to TaskDto(
                    id = "overdue",
                    title = "Overdue",
                    due = stamp(today.minusDays(1), hasTime = false),
                ),
                "archivedTask" to TaskDto(
                    id = "archivedTask",
                    title = "Archived today",
                    project = "archived",
                ),
            ),
        )
        val titles = db.today().map { it.title }.toSet()
        assertTrue(titles.containsAll(listOf("Inherited", "Deferred today", "Planned today", "Overdue")))
        assertFalse("Archived today" in titles)
    }

    @Test
    fun forecast_uses_effective_dates_inherited_tags_and_latest_start() {
        val today = LocalDate.now()
        val dueDay = today.plusDays(2)
        val db = Db(
            projects = mapOf(
                "project" to ProjectDto(
                    id = "project",
                    name = "Project",
                    due = stamp(dueDay, hasTime = false),
                    tags = listOf("focus"),
                ),
            ),
            tags = mapOf("focus" to TagDto(id = "focus", name = "Focus")),
            settings = SettingsDto(forecastTag = "focus", forecastFlagged = true),
            tasks = mapOf(
                "inherited" to TaskDto(id = "inherited", title = "Inherited", project = "project"),
                "timed" to TaskDto(
                    id = "timed",
                    title = "Timed",
                    due = stamp(today, LocalTime.of(10, 0)),
                    estimateMin = 60,
                ),
            ),
        )
        val days = db.forecastTaskDays(dueOnly = false, includePlanned = true)
        assertEquals(listOf("Inherited"), days[dueDay]?.map { it.title })
        val latest = db.forecastTaskDays(
            dueOnly = false,
            includePlanned = true,
            includeLatestStart = true,
        )
        // Timed starts at 10:00 with a one-hour estimate, so its latest start is 09:00 today.
        assertEquals(listOf("Timed"), latest[today]?.map { it.title })
        val (tagged, _) = db.forecastUndated()
        assertTrue(tagged.isEmpty())
    }

    @Test
    fun forecast_undated_uses_inherited_project_tags_and_skips_archived_projects() {
        val db = Db(
            projects = mapOf(
                "project" to ProjectDto(id = "project", name = "Project", tags = listOf("focus")),
                "archived" to ProjectDto(
                    id = "archived",
                    name = "Archived",
                    archived = true,
                    tags = listOf("focus"),
                ),
            ),
            tags = mapOf("focus" to TagDto(id = "focus", name = "Focus")),
            settings = SettingsDto(forecastTag = "focus", forecastFlagged = true),
            tasks = mapOf(
                "inherited" to TaskDto(id = "inherited", title = "Inherited tag", project = "project"),
                "flagged" to TaskDto(id = "flagged", title = "Flagged", flagged = true),
                "archivedTask" to TaskDto(
                    id = "archivedTask",
                    title = "Archived",
                    project = "archived",
                    flagged = true,
                ),
            ),
        )
        val (tagged, flagged) = db.forecastUndated()
        assertEquals(listOf("Inherited tag"), tagged.map { it.title })
        assertEquals(listOf("Flagged"), flagged.map { it.title })
    }

    @Test
    fun inherited_tags_drive_counts_lists_blocking_and_saved_perspective_filters() {
        val db = Db(
            projects = mapOf(
                "project" to ProjectDto(id = "project", name = "Project", tags = listOf("parent")),
            ),
            tags = mapOf(
                "parent" to TagDto(
                    id = "parent",
                    name = "Health",
                    status = "blocked",
                    location = GeoDto(1.0, 2.0),
                ),
                "child" to TagDto(id = "child", name = "Gym", parent = "parent"),
                "quiet" to TagDto(id = "quiet", name = "Quiet"),
            ),
            tasks = mapOf(
                "projectTask" to TaskDto(
                    id = "projectTask",
                    title = "Project task",
                    project = "project",
                ),
                "ownTask" to TaskDto(
                    id = "ownTask",
                    title = "Own tag",
                    tags = listOf("quiet"),
                ),
                "parentTask" to TaskDto(
                    id = "parentTask",
                    title = "Parent task",
                    tags = listOf("child"),
                ),
                "childTask" to TaskDto(
                    id = "childTask",
                    title = "Child task",
                    parent = "parentTask",
                ),
            ),
        )
        assertEquals("Health", db.tagBlocking(db.tasks.getValue("projectTask"))?.name)
        assertEquals("Health", db.tagBlocking(db.tasks.getValue("childTask"))?.name)
        assertEquals(
            setOf("Project task", "Parent task", "Child task"),
            db.tasksForTag("parent").map { it.title }.toSet(),
        )
        assertTrue(db.tasksForTag("child").map { it.title }.containsAll(listOf("Parent task", "Child task")))
        assertEquals(3, db.tagUsageCount("parent"))
        assertEquals(2, db.tagUsageCount("child"))
        assertEquals(4, db.taggedTaskCount())
        assertEquals(1, db.geotaggedTaskCount())
        val view = db.taskViews().first { it.id == "projectTask" }
        assertEquals("Health", view.blockedByTag)
        assertTrue(view.effectiveTagIds.contains("parent"))
        assertFalse(db.isAvailableNow(view))

        val filter = PerspectiveDraft(tags = setOf("parent"), tagChildren = true).toFilter()
        val perspective = PerspectiveDto(filter = filter)
        assertEquals(3, countPerspectiveTasks(db, perspective))
        val tagFilter = buildJsonObject {
            put("type", "all")
            put(
                "nodes",
                buildJsonArray {
                    add(
                        buildJsonObject {
                            put("type", "condition")
                            put(
                                "condition",
                                buildJsonObject {
                                    put("type", "tag")
                                    put("id", "parent")
                                    put("include_children", true)
                                },
                            )
                        },
                    )
                },
            )
        }
        assertEquals(3, countPerspectiveTasks(db, PerspectiveDto(filter = tagFilter)))
    }

    @Test
    fun completed_changed_and_review_views_skip_archived_items_and_clamp_windows() {
        val now = Instant.now()
        val recent = now.minusSeconds(60).toString()
        val old = now.minusSeconds(3 * 24 * 3600).toString()
        val today = LocalDate.now().toString()
        val db = Db(
            settings = SettingsDto(showCompletedDays = 0, changedDays = 0),
            projects = mapOf(
                "active" to ProjectDto(id = "active", name = "Active", nextReview = today),
                "onHold" to ProjectDto(
                    id = "onHold",
                    name = "On hold",
                    status = "on_hold",
                    nextReview = today,
                ),
                "archived" to ProjectDto(
                    id = "archived",
                    name = "Archived",
                    archived = true,
                    nextReview = today,
                ),
                "legacyDone" to ProjectDto(
                    id = "legacyDone",
                    name = "Legacy done",
                    status = "done",
                    nextReview = today,
                ),
                "openDone" to ProjectDto(
                    id = "openDone",
                    name = "Explicitly open done",
                    status = "done",
                    archived = false,
                    nextReview = today,
                ),
            ),
            tasks = mapOf(
                "recent" to TaskDto(
                    id = "recent",
                    title = "Recent",
                    completed = true,
                    completedAt = recent,
                    modifiedAt = recent,
                ),
                "old" to TaskDto(
                    id = "old",
                    title = "Old",
                    completed = true,
                    completedAt = old,
                    modifiedAt = old,
                ),
                "archivedRecent" to TaskDto(
                    id = "archivedRecent",
                    title = "Archived recent",
                    project = "archived",
                    completed = true,
                    completedAt = recent,
                    modifiedAt = recent,
                ),
                "recentOpen" to TaskDto(
                    id = "recentOpen",
                    title = "Recent open",
                    modifiedAt = recent,
                ),
            ),
        )
        assertEquals(listOf("Recent"), db.completedTasks().map { it.title })
        assertEquals(listOf("Recent open"), db.changedTasks().map { it.title })
        assertEquals(
            setOf("active", "onHold"),
            db.reviewProjects().map { it.id }.toSet(),
        )
    }

    @Test
    fun availability_and_first_available_follow_project_state_and_sequence() {
        val now = LocalDate.now()
        val future = stamp(now.plusDays(1), LocalTime.NOON, hasTime = true)
        val db = Db(
            projects = mapOf(
                "seq" to ProjectDto(
                    id = "seq",
                    name = "Sequence",
                    kind = "sequential",
                    sequential = true,
                    taskOrder = listOf("first", "second"),
                ),
                "hold" to ProjectDto(id = "hold", name = "Hold", status = "on_hold"),
                "archived" to ProjectDto(
                    id = "archived",
                    name = "Archived",
                    archived = true,
                ),
            ),
            tasks = mapOf(
                "first" to TaskDto(id = "first", title = "First", project = "seq"),
                "second" to TaskDto(id = "second", title = "Second", project = "seq"),
                "deferred" to TaskDto(id = "deferred", title = "Deferred", defer = future),
                "onHold" to TaskDto(id = "onHold", title = "On hold", project = "hold"),
                "archivedTask" to TaskDto(id = "archivedTask", title = "Archived", project = "archived"),
            ),
        )
        val views = db.taskViews().associateBy { it.id }
        val first = views.getValue("first")
        val second = views.getValue("second")
        assertTrue(db.isAvailableNow(first))
        assertTrue(db.isFirstAvailable(first))
        assertFalse(db.isAvailableNow(second))
        assertFalse(db.isAvailableNow(views.getValue("deferred")))
        assertFalse(db.isAvailableNow(views.getValue("onHold")))
        val archivedTask = db.viewOf(db.tasks.getValue("archivedTask"))
        assertFalse(db.isAvailableNow(archivedTask))
        val doneDb = db.copy(
            tasks = db.tasks + ("first" to db.tasks.getValue("first").copy(completed = true)),
        )
        val doneFirst = doneDb.taskViews().associateBy { it.id }
        assertTrue(doneDb.isFirstAvailable(doneFirst.getValue("second")))
    }

    @Test
    fun effective_dates_drive_sorting_grouping_and_reminder_stamps() {
        val today = LocalDate.now()
        val db = Db(
            projects = mapOf(
                "p" to ProjectDto(
                    id = "p",
                    name = "Project",
                    tags = listOf("work"),
                    due = stamp(today.plusDays(2), LocalTime.of(15, 0)),
                ),
            ),
            tags = mapOf("work" to TagDto(id = "work", name = "Work")),
            tasks = mapOf(
                "a" to TaskDto(id = "a", title = "A", project = "p"),
                "b" to TaskDto(
                    id = "b",
                    title = "B",
                    due = stamp(today.plusDays(1), LocalTime.of(9, 0)),
                ),
            ),
        )
        val a = db.viewOf(db.tasks.getValue("a"))
        val b = db.viewOf(db.tasks.getValue("b"))
        assertEquals(db.effectiveDue(db.tasks.getValue("a")), a.effectiveDue)
        assertEquals(listOf("B", "A"), sortTasks(listOf(a, b), "due").map { it.title })
        assertEquals("#Work", groupLabel(db, a, "tag"))
        assertEquals(
            stamp(today.plusDays(2), LocalTime.of(15, 0)),
            db.reminderStamp(db.tasks.getValue("a")),
        )
        val reminders = itemReminders(
            db.copy(
                settings = SettingsDto(defaultDueNotification = true),
                tasks = mapOf("editable" to TaskDto(id = "editable", title = "Editable", project = "p")),
            ),
            System.currentTimeMillis(),
        )
        assertTrue(reminders.any { it.itemId == "editable" && it.key.endsWith("default.due") })
    }

    @Test
    fun add_task_command_keeps_the_client_id_for_shared_attachments() {
        val id = "01ARZ3NDEKTSV4RRFFQ69G5FAV"
        val command = addTaskCommand("Shared file", listOf("/tmp/a.pdf"), "note", id)
        assertTrue(command.toString().contains("\"id\":\"$id\""))
    }

    @Test
    fun qr_pairing_requires_a_six_digit_code() {
        assertNull(
            dev.flowlist.android.data.parsePairingQr(
                "flowlist://pair?code=1234&address=192.168.1.5:7777",
            ),
        )
        assertNull(
            dev.flowlist.android.data.parsePairingQr(
                "flowlist://pair?code=12345x&address=192.168.1.5:7777",
            ),
        )
        assertNotNull(
            dev.flowlist.android.data.parsePairingQr(
                "flowlist://pair?code=123456&address=192.168.1.5:7777",
            ),
        )
    }
    @Test
    fun manual_order_children_and_effective_project_respect_container_and_parent_order() {
        val db = Db(
            tasks = mapOf(
                "a1" to TaskDto(id = "a1", title = "A1", project = "first", parent = "ignored"),
                "b1" to TaskDto(id = "b1", title = "B1", project = "second"),
                "a2" to TaskDto(id = "a2", title = "A2", project = "first"),
                "inbox" to TaskDto(id = "inbox", title = "Inbox"),
                "childOther" to TaskDto(
                    id = "childOther",
                    title = "Child other",
                    parent = "parent",
                    project = "second",
                ),
                "childSecond" to TaskDto(
                    id = "childSecond",
                    title = "Child second",
                    parent = "parent",
                    project = "first",
                ),
                "parent" to TaskDto(id = "parent", title = "Parent", project = "first"),
            ),
            projects = mapOf(
                "first" to ProjectDto(
                    id = "first",
                    name = "First",
                    taskOrder = listOf("parent", "a2", "a1"),
                ),
                "second" to ProjectDto(id = "second", name = "Second", taskOrder = listOf("b1")),
            ),
            root = listOf(
                buildJsonObject { put("kind", "project"); put("id", "first") },
                buildJsonObject { put("kind", "project"); put("id", "second") },
            ).let { list ->
                kotlinx.serialization.json.buildJsonArray { list.forEach { add(it) } }.toList()
            },
            inboxOrder = listOf("inbox"),
        )
        val fixed = db.copy(
            tasks = db.tasks + mapOf(
                "parent" to db.tasks.getValue("parent").copy(
                    childOrder = listOf("childSecond", "childOther"),
                ),
            ),
        )
        val rank = fixed.manualRank()
        assertTrue(rank.getValue("parent") < rank.getValue("childSecond"))
        assertTrue(rank.getValue("childSecond") < rank.getValue("childOther"))
        assertTrue(rank.getValue("childOther") < rank.getValue("a2"))
        assertTrue(rank.getValue("a2") < rank.getValue("b1"))
        assertTrue(rank.getValue("b1") < rank.getValue("inbox"))
        // A child's parent project wins over its own project field.
        assertEquals("first", fixed.effectiveProject(fixed.tasks.getValue("childOther"))?.id)
        val children = fixed.childrenByParent()
        assertEquals(
            listOf("Child second", "Child other"),
            children.getValue("parent").map { it.title },
        )
        assertEquals(
            setOf("parent", "childSecond", "childOther"),
            fixed.taskSubtreeIds("parent"),
        )
    }

    @Test
    fun availability_blocks_on_dependencies_and_sequential_trash() {
        val db = Db(
            projects = mapOf(
                "seq" to ProjectDto(
                    id = "seq",
                    name = "Sequence",
                    sequential = true,
                    taskOrder = listOf("first", "second"),
                ),
            ),
            tasks = mapOf(
                "first" to TaskDto(id = "first", title = "First", project = "seq"),
                "second" to TaskDto(id = "second", title = "Second", project = "seq"),
                "dependent" to TaskDto(
                    id = "dependent",
                    title = "Dependent",
                    depends = listOf("first"),
                ),
            ),
        )
        val views = db.taskViews().associateBy { it.id }
        assertFalse(db.isAvailableNow(views.getValue("dependent")))
        val doneFirst = db.copy(
            tasks = db.tasks + ("first" to db.tasks.getValue("first").copy(completed = true)),
        )
        assertTrue(doneFirst.isAvailableNow(doneFirst.viewOf(doneFirst.tasks.getValue("dependent"))))
        val trashedFirst = db.copy(
            tasks = db.tasks + ("first" to db.tasks.getValue("first").copy(trashedAt = "2026-12-26T00:00:00Z")),
        )
        val trashedViews = trashedFirst.taskViews(includeTrashed = true).associateBy { it.id }
        assertFalse(trashedFirst.isAvailableNow(trashedViews.getValue("second")))
    }

    @Test
    fun fullscreen_notifications_are_preserved_and_use_effective_due() {
        val due = LocalDate.now().plusDays(2)
        val first = due.atStartOfDay(java.time.ZoneId.systemDefault()).plusHours(9).toInstant().epochSecond
        val second = first + 3600
        val db = Db(
            projects = mapOf(
                "p" to ProjectDto(id = "p", name = "P", due = stamp(due, LocalTime.of(17, 0))),
            ),
            tasks = mapOf(
                "selected" to TaskDto(
                    id = "selected",
                    title = "Selected",
                    fullscreenNotifications = setOf(second, first),
                ),
                "inherited" to TaskDto(
                    id = "inherited",
                    title = "Inherited",
                    project = "p",
                    fullscreenReminder = true,
                ),
            ),
        )
        val stamps = db.fullscreenReminderStamps(db.tasks.getValue("selected"))
        assertEquals(2, stamps.size)
        assertEquals(first * 1000L, stamps.first().instantMillis())
        val inherited = db.fullscreenReminderStamps(db.tasks.getValue("inherited"))
        assertEquals(1, inherited.size)
        assertEquals(db.effectiveDue(db.tasks.getValue("inherited")), inherited.single())
    }

    @Test
    fun trash_lists_only_trashed_roots_and_keeps_archived_project_tasks() {
        val trashed = "2026-12-26T00:00:00Z"
        val db = Db(
            projects = mapOf(
                "archived" to ProjectDto(id = "archived", name = "Archived", archived = true),
            ),
            tasks = mapOf(
                "root" to TaskDto(id = "root", title = "Root", trashedAt = trashed),
                "child" to TaskDto(
                    id = "child",
                    title = "Child",
                    parent = "root",
                    trashedAt = trashed,
                ),
                "archivedTrash" to TaskDto(
                    id = "archivedTrash",
                    title = "Archived trash",
                    project = "archived",
                    trashedAt = trashed,
                ),
            ),
        )
        assertEquals(
            setOf("Root", "Archived trash"),
            db.trashedTasks().map { it.title }.toSet(),
        )
    }

    @Test
    fun saved_perspective_matching_subtasks_can_be_rendered_as_orphan_rows() {
        val db = Db(
            tags = mapOf("focus" to TagDto(id = "focus", name = "Focus")),
            tasks = mapOf(
                "parent" to TaskDto(id = "parent", title = "Parent"),
                "child" to TaskDto(
                    id = "child",
                    title = "Child",
                    parent = "parent",
                    tags = listOf("focus"),
                ),
            ),
        )
        val perspective = PerspectiveDto(
            filter = PerspectiveDraft(tags = setOf("focus")).toFilter(),
        )
        val matched = matchingPerspectiveTasks(db, perspective)
        assertEquals(listOf("Child"), matched.map { it.title })
        assertEquals(listOf("Child"), matched.rootOrOrphans().map { it.title })
        assertEquals(1, countPerspectiveTasks(db, perspective))
    }

    @Test
    fun search_text_includes_checklists_annotations_inherited_tags_and_parent_titles() {
        val db = Db(
            projects = mapOf(
                "p" to ProjectDto(
                    id = "p",
                    name = "Launch",
                    notes = "Project notes",
                    tags = listOf("work"),
                ),
            ),
            tags = mapOf("work" to TagDto(id = "work", name = "Work")),
            tasks = mapOf(
                "parent" to TaskDto(id = "parent", title = "Parent brief"),
                "child" to TaskDto(
                    id = "child",
                    title = "Child",
                    notes = "notes",
                    project = "p",
                    parent = "parent",
                    checklist = listOf(dev.flowlist.android.data.ChecklistDto(id = "c", title = "Proofread copy")),
                    annotations = listOf(dev.flowlist.android.data.AnnotationDto(text = "Follow up friday")),
                ),
            ),
        )
        val haystack = db.searchText(db.tasks.getValue("child"))
        assertTrue(haystack.contains("proofread copy"))
        assertTrue(haystack.contains("follow up friday"))
        assertTrue(haystack.contains("launch"))
        assertTrue(haystack.contains("project notes"))
        assertTrue(haystack.contains("work"))
        assertTrue(haystack.contains("parent brief"))
    }

    @Test
    fun offline_queue_chunks_stay_under_server_limits() {
        val ops = (0 until 450).map { PendingOp(id = "op-$it", text = "Task $it") }
        val chunks = chunkPendingOps(ops)
        assertEquals(listOf(200, 200, 50), chunks.map { it.size })
        val sized = listOf(
            PendingOp(id = "small", text = "a".repeat(100)),
            PendingOp(id = "large", text = "b".repeat(1_600_000)),
            PendingOp(id = "tail", text = "c"),
        )
        val byteChunks = chunkPendingOps(sized, maxChars = 1_500_000)
        assertEquals(listOf(1, 1, 1), byteChunks.map { it.size })
        assertEquals(listOf("small", "large", "tail"), byteChunks.flatten().map { it.id })
    }

    @Test
    fun malformed_date_range_filter_does_not_throw() {
        val db = Db(
            tasks = mapOf(
                "a" to TaskDto(
                    id = "a",
                    title = "A",
                    due = stamp(LocalDate.now(), LocalTime.NOON),
                ),
            ),
        )
        val filter = buildJsonObject {
            put("type", "all")
            put(
                "nodes",
                buildJsonArray {
                    add(
                        buildJsonObject {
                            put("type", "condition")
                            put(
                                "condition",
                                buildJsonObject {
                                    put("type", "date_range")
                                    put("field", "due")
                                    put(
                                        "range",
                                        buildJsonObject {
                                            put("type", "between")
                                            put("from", "not-a-date")
                                            put("to", "also-bad")
                                        },
                                    )
                                },
                            )
                        },
                    )
                },
            )
        }
        assertEquals(1, countPerspectiveTasks(db, PerspectiveDto(filter = filter)))
    }

    @Test
    fun create_project_command_carries_the_archive_flag() {
        val command = createProjectCommand("Archived", null, archived = true)
        assertTrue(command.toString().contains("\"archived\":true"))
    }

    @Test
    fun nearby_counts_assign_each_task_to_its_nearest_located_tag() {
        val db = Db(
            tags = mapOf(
                "home" to TagDto(id = "home", name = "Home", location = GeoDto(0.0, 0.0)),
                "work" to TagDto(id = "work", name = "Work", location = GeoDto(0.0, 1.0)),
                "quiet" to TagDto(id = "quiet", name = "Quiet"),
            ),
            tasks = mapOf(
                "nearHome" to TaskDto(id = "nearHome", title = "Near home", tags = listOf("home", "work")),
                "nearWork" to TaskDto(id = "nearWork", title = "Near work", tags = listOf("work")),
                "inherited" to TaskDto(
                    id = "inherited",
                    title = "Inherited",
                    project = "project",
                ),
            ),
            projects = mapOf(
                "project" to ProjectDto(id = "project", name = "Project", tags = listOf("home")),
            ),
        )
        val counts = db.nearbyPlaceCounts(GeoDto(0.0, 0.0))
        assertEquals(2, counts["home"])
        assertEquals(1, counts["work"])
        assertTrue("quiet" !in counts)
        // Each task counted once even though nearHome carries two located tags.
        assertEquals(3, db.nearbyPlaceCounts(null).values.sum())
    }

    @Test
    fun project_membership_and_tag_counts_include_inherited_subtasks() {
        val db = Db(
            tags = mapOf(
                "parent" to TagDto(id = "parent", name = "Parent"),
                "child" to TagDto(id = "child", name = "Child", parent = "parent"),
                "other" to TagDto(id = "other", name = "Other"),
            ),
            projects = mapOf(
                "one" to ProjectDto(id = "one", name = "One"),
                "two" to ProjectDto(id = "two", name = "Two"),
            ),
            tasks = mapOf(
                "root" to TaskDto(id = "root", title = "Root", project = "one", tags = listOf("child")),
                "childTask" to TaskDto(
                    id = "childTask",
                    title = "Child task",
                    parent = "root",
                    project = "two",
                ),
                "ownTag" to TaskDto(id = "ownTag", title = "Own tag", tags = listOf("other")),
            ),
        )
        assertEquals(setOf("root", "childTask"), db.projectTaskIds("one"))
        assertEquals(emptySet<String>(), db.projectTaskIds("two"))
        val counts = db.tagUsageCounts()
        assertEquals(2, counts["parent"])
        assertEquals(2, counts["child"])
        assertEquals(1, counts["other"])
        assertEquals(db.tagUsageCount("parent"), counts["parent"])
    }

    @Test
    fun update_version_comparison_handles_tags_and_padding() {
        assertTrue(isNewerVersion("v0.19.0", "0.18.0"))
        assertTrue(isNewerVersion("1.0", "0.99.99"))
        assertFalse(isNewerVersion("v0.18.0", "0.18.0"))
        assertFalse(isNewerVersion("0.17.9", "0.18.0"))
        assertFalse(isNewerVersion("v0.18.0", "0.18.0-sideload"))
    }

    @Test
    fun swipe_starts_elastic_then_breaks_past_the_threshold() {
        val breakPx = 72f
        val early = elasticSwipeOffset(24f, breakPx)
        assertTrue(early > 0f)
        assertTrue(early < 24f)
        val atBreak = elasticSwipeOffset(breakPx, breakPx)
        assertTrue(atBreak < breakPx)
        val past = elasticSwipeOffset(breakPx + 40f, breakPx)
        assertEquals(atBreak + 40f * 0.95f, past, 0.01f)
        assertTrue(elasticSwipeOffset(-30f, breakPx) < 0f)
        assertEquals(0f, elasticSwipeOffset(0f, breakPx), 0.0001f)
    }

}
