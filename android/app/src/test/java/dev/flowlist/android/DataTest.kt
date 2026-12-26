package dev.flowlist.android

import dev.flowlist.android.data.AppPreferences
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.PhoneEvent
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.ProjectHeadingDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.TaskDto
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TaskAlertDto
import dev.flowlist.android.notify.itemReminders
import dev.flowlist.android.notify.isPreviewReminder
import dev.flowlist.android.data.Ulid
import dev.flowlist.android.data.tagBlocking
import dev.flowlist.android.data.tagPath
import dev.flowlist.android.data.taggedTaskCount
import dev.flowlist.android.data.geotaggedTaskCount
import dev.flowlist.android.data.GeoDto
import dev.flowlist.android.data.tagIsBlocked
import dev.flowlist.android.data.PerspectiveDto
import dev.flowlist.android.ui.Family
import dev.flowlist.android.ui.Perspective
import dev.flowlist.android.ui.drawerCount
import dev.flowlist.android.ui.filterViewTasks
import dev.flowlist.android.ui.groupSections
import dev.flowlist.android.ui.matchingProjects
import dev.flowlist.android.ui.projectGroupBlocks
import dev.flowlist.android.ui.sortProjects
import dev.flowlist.android.ui.perspectiveHasMatches
import dev.flowlist.android.ui.RichBlock
import dev.flowlist.android.ui.RuleNode
import dev.flowlist.android.ui.addChild
import dev.flowlist.android.ui.isAdvancedFilter
import dev.flowlist.android.ui.isRichNote
import dev.flowlist.android.ui.parseRichNotes
import dev.flowlist.android.ui.parseRuleTree
import dev.flowlist.android.ui.removeNode
import dev.flowlist.android.ui.replaceNode
import dev.flowlist.android.ui.toFilterJson
import dev.flowlist.android.ui.AccentMode
import dev.flowlist.android.ui.AppBackground
import dev.flowlist.android.ui.ThemeSettings
import dev.flowlist.android.data.parseAccentColor
import dev.flowlist.android.ui.backgroundFor
import dev.flowlist.android.ui.themeColors
import dev.flowlist.android.ui.formatEstimate
import dev.flowlist.android.ui.projectIcon
import dev.flowlist.android.ui.projectIconChoices
import dev.flowlist.android.ui.projectIconPaths
import dev.flowlist.android.ui.PerspectiveDraft
import dev.flowlist.android.ui.draftFrom
import dev.flowlist.android.ui.toFilter
import dev.flowlist.android.data.displayTitle
import dev.flowlist.android.data.normalizeBase
import dev.flowlist.android.data.projectTaskIds
import dev.flowlist.android.data.projectSections
import dev.flowlist.android.data.scopedToFocus
import dev.flowlist.android.data.focusAllowsFolder
import dev.flowlist.android.data.focusAllowsProject
import dev.flowlist.android.data.focusLabel
import dev.flowlist.android.data.taskViews
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.data.SidebarDto
import dev.flowlist.android.data.forecastProjectDays
import dev.flowlist.android.data.forecastTaskDays
import dev.flowlist.android.data.forecastUndated
import dev.flowlist.android.data.batchUpdateTasksCommand
import dev.flowlist.android.data.repeatClockMessage
import dev.flowlist.android.data.repeatNeedsClock
import dev.flowlist.android.data.repeatRowLabel
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import dev.flowlist.android.data.convertTaskToProjectCommand
import dev.flowlist.android.data.savePerspectiveCommand
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import androidx.compose.ui.graphics.luminance
import org.junit.Test

class DataTest {
    @Test
    fun each_view_keeps_its_own_sort() {
        val initial = AppPreferences(sortBy = "due")
        assertEquals("due", initial.sortFor("inbox"))
        val changed = initial.withSort("inbox", "name")
        assertEquals("name", changed.sortFor("inbox"))
        assertEquals("due", changed.sortFor("today"))
        assertEquals("manual", changed.withSort("today", "manual").sortFor("today"))
    }

    @Test
    fun trash_swipes_default_to_restore_right() {
        assertEquals("restore_right", AppPreferences().trashSwipe)
        assertEquals("restore_left", AppPreferences().copy(trashSwipe = "restore_left").trashSwipe)
        assertEquals("off", AppPreferences().copy(trashSwipe = "off").trashSwipe)
    }

    @Test
    fun bottom_bar_labels_default_on_and_can_be_hidden() {
        assertTrue(AppPreferences().bottomBarLabels)
        assertFalse(AppPreferences().copy(bottomBarLabels = false).bottomBarLabels)
    }

    @Test
    fun project_icon_picker_matches_the_mac_set() {
        assertEquals(63, projectIconChoices.size)
        assertEquals(63, projectIconChoices.map { it.first }.toSet().size)
        assertTrue(projectIconChoices.any { it.first == "basketball" })
        assertTrue(projectIconChoices.any { it.first == "stethoscope" })
        assertTrue(projectIconChoices.any { it.first == "telescope" })
    }

    @Test
    fun addresses_get_a_scheme_and_must_have_a_port() {
        assertEquals("http://192.168.1.33:7777", normalizeBase("192.168.1.33:7777"))
        assertEquals("http://mac:7777", normalizeBase("http://mac:7777/"))
        assertNull(normalizeBase("mac"))
        assertNull(normalizeBase(""))
    }

    @Test
    fun chips_are_hidden_until_the_mac_parses_them() {
        assertEquals(
            "Call the plumber",
            displayTitle("Call the plumber due:tomorrow #home est:30m"),
        )
        assertEquals("Buy stamps", displayTitle("Buy stamps!"))
    }

    @Test
    fun ulids_are_26_crockford_characters_and_sort_by_time() {
        val first = Ulid.next()
        Thread.sleep(2)
        val second = Ulid.next()
        assertEquals(26, first.length)
        assertTrue(first < second)
        assertTrue(first.all { it in "0123456789ABCDEFGHJKMNPQRSTVWXYZ" })
    }

    @Test
    fun blocked_tag_status_inherits_to_child_tags_and_tasks() {
        val db = Db(
            tags = mapOf(
                "parent" to TagDto("parent", "health", status = "on_hold"),
                "child" to TagDto("child", "gym", parent = "parent"),
                "free" to TagDto("free", "errand"),
            ),
            projects = mapOf(
                "project" to ProjectDto("project", "Move", tags = listOf("child")),
            ),
            tasks = mapOf(
                "task" to TaskDto("task", "Pack", tags = listOf("free")),
                "projectTask" to TaskDto("projectTask", "Book van", project = "project"),
            ),
        )
        assertTrue(db.tagIsBlocked("child"))
        assertTrue(!db.tagIsBlocked("free"))
        assertEquals("health", db.tagBlocking(db.tasks.getValue("projectTask"))?.name)
        assertNull(db.tagBlocking(db.tasks.getValue("task")))
    }

    @Test
    fun perspective_estimate_limit_becomes_a_filter() {
        val filter = PerspectiveDraft(
            name = "Quick wins",
            estimateMax = 15,
        ).toFilter().toString()
        assertTrue(filter.contains("\"type\":\"estimate\""))
        assertTrue(filter.contains("\"max_minutes\":15"))
        assertTrue(filter.contains("\"min_minutes\":null"))
    }

    @Test
    fun perspective_multi_select_round_trips() {
        val draft = PerspectiveDraft(
            name = "Multi",
            projects = setOf("p1", "p2"),
            tags = setOf("t1", "t2"),
            priorities = setOf("high", "low"),
            dues = setOf("today", "tomorrow"),
            defers = setOf("tomorrow", "no_date"),
            inboxOnly = true,
            flaggedOnly = true,
            status = "available",
            tagChildren = false,
        )
        val back = draftFrom(PerspectiveDto(id = "p", name = "Multi", filter = draft.toFilter()))
        assertEquals(setOf("p1", "p2"), back.projects)
        assertEquals(setOf("t1", "t2"), back.tags)
        assertEquals(setOf("high", "low"), back.priorities)
        assertEquals(setOf("today", "tomorrow"), back.dues)
        assertEquals(setOf("tomorrow", "no_date"), back.defers)
        assertTrue(back.inboxOnly)
        assertTrue(back.flaggedOnly)
        assertEquals("available", back.status)
        assertEquals(false, back.tagChildren)
    }

    @Test
    fun perspective_presentation_fields_round_trip() {
        val dto = PerspectiveDto(
            id = "p",
            name = "Pinned",
            pinned = true,
            icon = "🏃",
            description = "Today's focus",
            projectGroupBy = "folder",
            projectSort = "due",
        )
        val draft = draftFrom(dto)
        assertTrue(draft.pinned)
        assertEquals("🏃", draft.icon)
        assertEquals("Today's focus", draft.description)
        assertEquals("folder", draft.projectGroupBy)
        assertEquals("due", draft.projectSort)
    }

    @Test
    fun project_grouping_matches_folder_and_date_buckets() {
        val db = Db(
            folders = mapOf(
                "work" to FolderDto("work", "Work"),
                "client" to FolderDto("client", "Client", parent = "work"),
            ),
            root = listOf(
                buildJsonObject {
                    put("kind", "folder")
                    put("id", "work")
                    put(
                        "child_order",
                        buildJsonArray {
                            add(
                                buildJsonObject {
                                    put("kind", "folder")
                                    put("id", "client")
                                    put("child_order", buildJsonArray { })
                                },
                            )
                        },
                    )
                },
            ),
        )
        val alpha = ProjectDto(
            id = "alpha",
            name = "Alpha",
            folder = "work",
            due = StampDto.floating(java.time.LocalDate.of(2027, 1, 2), java.time.LocalTime.MIDNIGHT, false),
        )
        val beta = ProjectDto(
            id = "beta",
            name = "Beta",
            folder = "client",
            due = StampDto.floating(java.time.LocalDate.of(2027, 1, 3), java.time.LocalTime.MIDNIGHT, false),
        )
        val gamma = ProjectDto(id = "gamma", name = "Gamma")
        val folderBlocks = projectGroupBlocks(db, listOf(alpha, beta, gamma), "folder")
        assertEquals(listOf("Work", "Work / Client", "No Folder"), folderBlocks.map { it.title })
        assertEquals(listOf("alpha"), folderBlocks[0].projects.map { it.id })
        assertEquals(listOf("beta"), folderBlocks[1].projects.map { it.id })
        assertEquals(listOf("gamma"), folderBlocks[2].projects.map { it.id })
        val dueBlocks = projectGroupBlocks(
            db,
            listOf(alpha, beta, gamma),
            "due_date",
            java.time.LocalDate.of(2027, 1, 1),
        )
        assertEquals(listOf("Tomorrow", "Sunday", "No Due Date"), dueBlocks.map { it.title })
        assertEquals(listOf("alpha", "beta", "gamma"), dueBlocks.flatMap { block -> block.projects.map { it.id } })
    }

    @Test
    fun project_sorting_handles_missing_dates_and_newest_added() {
        val db = Db()
        val older = ProjectDto(
            id = "older",
            name = "Older",
            createdAt = "2027-01-01T10:00:00Z",
            modifiedAt = "2027-01-01T10:00:00Z",
            due = StampDto.floating(java.time.LocalDate.of(2027, 2, 1), java.time.LocalTime.MIDNIGHT, false),
            nextReview = "2027-01-05",
        )
        val newer = ProjectDto(
            id = "newer",
            name = "Newer",
            createdAt = "2027-01-03T10:00:00Z",
            modifiedAt = "2027-01-03T10:00:00Z",
            nextReview = "2027-01-04",
        )
        val projects = listOf(older, newer)
        assertEquals(listOf("newer", "older"), sortProjects(db, projects, "added_date").map { it.id })
        assertEquals(listOf("older", "newer"), sortProjects(db, projects, "created").map { it.id })
        assertEquals(listOf("older", "newer"), sortProjects(db, projects, "due").map { it.id })
        assertEquals(listOf("newer", "older"), sortProjects(db, projects, "next_review").map { it.id })
    }

    @Test
    fun the_batch_command_carries_every_selected_field() {
        val command = batchUpdateTasksCommand(
            ids = listOf("a", "b"),
            patch = kotlinx.serialization.json.buildJsonObject {
                put("priority", "high")
                put("estimate_min", 30)
            },
            addTags = listOf("Focus"),
            removeTags = listOf("Old"),
        ).toString()
        assertTrue(command.contains("\"batch_update_tasks\""))
        assertTrue(command.contains("\"ids\":[\"a\",\"b\"]"))
        assertTrue(command.contains("\"priority\":\"high\""))
        assertTrue(command.contains("\"estimate_min\":30"))
        assertTrue(command.contains("\"add_tags\":[\"Focus\"]"))
        assertTrue(command.contains("\"remove_tags\":[\"Old\"]"))
    }

    @Test
    fun the_convert_command_keeps_the_folder_optional() {
        val command = convertTaskToProjectCommand("task-1").toString()
        assertTrue(command.contains("\"convert_task_to_project\""))
        assertTrue(command.contains("\"id\":\"task-1\""))
        assertTrue(!command.contains("\"folder\""))
    }

    @Test
    fun the_save_command_carries_the_perspective_description() {
        val command = savePerspectiveCommand(
            id = "p",
            name = "Pinned",
            filter = PerspectiveDraft(name = "Pinned").toFilter(),
            groupBy = "none",
            sort = "manual",
            projectGroupBy = "planned_date",
            projectSort = "next_review",
            showCompleted = false,
            pinned = true,
            position = 3,
            icon = "star",
            description = "Today's focus",
        ).toString()
        assertTrue(command.contains("\"description\":\"Today's focus\""))
        assertTrue(command.contains("\"pinned\":true"))
        assertTrue(command.contains("\"icon\":\"star\""))
        assertTrue(command.contains("\"project_group_by\":\"planned_date\""))
        assertTrue(command.contains("\"project_sort\":\"next_review\""))
    }

    @Test
    fun legacy_todoist_theme_loads_as_tomato_and_dark_defaults_follow_light() {
        assertEquals(Family.Tomato, Family.fromSlug("todoist"))
        assertEquals(Family.Tomato, Family.fromSlug("tomato"))
        assertEquals(Family.Paper, Family.fromSlug("paper"))
        assertEquals(Family.Tomato, Family.fromSlug(null))
        assertEquals(Family.Tomato, Family.fromSlug("unknown-family"))
    }

    @Test
    fun header_filters_and_groups_apply_to_builtin_views() {
        val db = Db(
            projects = mapOf("p" to ProjectDto(id = "p", name = "Personal")),
            tags = mapOf("t" to TagDto(id = "t", name = "Focus")),
            tasks = mapOf(
                "a" to TaskDto(
                    id = "a",
                    title = "Call",
                    project = "p",
                    priority = "high",
                    tags = listOf("t"),
                ),
                "b" to TaskDto(id = "b", title = "Read", priority = "low"),
            ),
        )
        val views = db.taskViews()
        assertEquals(
            listOf("Call"),
            filterViewTasks(db, views, "high", availableOnly = false).map { it.title },
        )
        assertEquals(
            listOf("Personal", "No project"),
            groupSections(db, views, "project", "manual").map { it.label },
        )
        assertEquals(
            listOf("#Focus", "No tag"),
            groupSections(db, views, "tag", "manual").map { it.label },
        )
    }

    @Test
    fun nested_tag_paths_keep_their_parent() {
        val db = Db(
            tags = mapOf(
                "parent" to TagDto(id = "parent", name = "Work"),
                "child" to TagDto(id = "child", name = "Deep", parent = "parent"),
            ),
        )
        assertEquals("Work", db.tagPath("parent"))
        assertEquals("Work/Deep", db.tagPath("child"))
    }

    @Test
    fun sidebar_counts_keep_android_defaults_until_configured() {
        val untouched = SidebarDto()
        assertTrue(!untouched.isCountHidden("builtin:archive"))
        val configured = SidebarDto(
            countsConfigured = true,
            countsHidden = setOf("builtin:archive", "custom:p"),
        )
        assertTrue(configured.isCountHidden("builtin:archive"))
        assertTrue(configured.isCountHidden("custom:p"))
        assertTrue(!configured.isCountHidden("builtin:completed"))
    }

    @Test
    fun forecast_groups_due_defer_and_planned_dates() {
        val day = java.time.LocalDate.of(2026, 12, 1)
        val next = day.plusDays(1)
        fun stamp(date: java.time.LocalDate) = StampDto(
            java.time.ZonedDateTime.of(
                date,
                java.time.LocalTime.MIDNIGHT,
                java.time.ZoneId.systemDefault(),
            ).toInstant().toString(),
            false,
        )
        val db = Db(
            projects = mapOf(
                "p" to ProjectDto(id = "p", name = "Deadline", due = stamp(day)),
            ),
            tags = mapOf("t" to TagDto(id = "t", name = "Focus")),
            tasks = mapOf(
                "both" to TaskDto(
                    id = "both",
                    title = "Both",
                    due = stamp(day),
                    defer = stamp(day),
                    planned = stamp(day),
                ),
                "planned" to TaskDto(id = "planned", title = "Planned", planned = stamp(next)),
                "tagged" to TaskDto(id = "tagged", title = "Tagged", tags = listOf("t")),
            ),
            settings = SettingsDto(forecastTag = "t", forecastFlagged = true),
        )
        val all = db.forecastTaskDays(dueOnly = false, includePlanned = true)
        assertEquals(listOf("Both"), all[day]?.map { it.title })
        assertEquals(listOf("Planned"), all[next]?.map { it.title })
        val dueOnly = db.forecastTaskDays(dueOnly = true, includePlanned = true)
        assertEquals(listOf("Both"), dueOnly[day]?.map { it.title })
        assertNull(dueOnly[next])
        assertEquals(listOf("Deadline"), db.forecastProjectDays(true, true)[day]?.map { it.name })
        val (tagged, flagged) = db.forecastUndated()
        assertEquals(listOf("Tagged"), tagged.map { it.title })
        assertTrue(flagged.isEmpty())
    }

    @Test
    fun availability_filter_matches_defer_and_project_state() {
        val later = StampDto(java.time.Instant.now().plusSeconds(3600).toString())
        val db = Db(
            projects = mapOf(
                "paused" to ProjectDto(id = "paused", name = "Paused", status = "on_hold"),
            ),
            tasks = mapOf(
                "later" to TaskDto(id = "later", title = "Later", defer = later),
                "paused" to TaskDto(id = "paused", title = "Paused work", project = "paused"),
                "now" to TaskDto(id = "now", title = "Now"),
            ),
        )
        assertEquals(
            listOf("Now"),
            filterViewTasks(db, db.taskViews(), "all", availableOnly = true).map { it.title },
        )
    }

    @Test
    fun project_tasks_include_nested_subtasks() {
        val db = Db(
            projects = mapOf("p" to ProjectDto(id = "p", name = "Project")),
            tasks = mapOf(
                "root" to TaskDto(id = "root", title = "Root", project = "p"),
                "child" to TaskDto(id = "child", title = "Child", parent = "root"),
                "done" to TaskDto(id = "done", title = "Done", project = "p", completed = true),
            ),
        )
        assertEquals(setOf("root", "child"), db.projectTaskIds("p"))
        assertEquals(setOf("root", "child", "done"), db.projectTaskIds("p", includeCompleted = true))
    }

    @Test
    fun drawer_counts_match_the_destination_rows() {
        val db = Db(
            tasks = mapOf(
                "a" to TaskDto(id = "a", title = "Inbox note"),
                "b" to TaskDto(id = "b", title = "Flagged note", flagged = true),
            ),
        )
        assertEquals(2, drawerCount(db, Perspective.Inbox))
        assertEquals(1, drawerCount(db, Perspective.Flagged))
        assertEquals(0, drawerCount(db, Perspective.Today))
        assertEquals(0, drawerCount(db, Perspective.Trash))
    }

    @Test
    fun tag_and_nearby_counts_measure_tasks_not_tags() {
        val db = Db(
            tasks = mapOf(
                "a" to TaskDto(id = "a", title = "Tagged quietly", tags = listOf("t2")),
                "b" to TaskDto(id = "b", title = "Tagged near", tags = listOf("t1", "t2")),
                "c" to TaskDto(id = "c", title = "Plain"),
            ),
            tags = mapOf(
                "t1" to TagDto(id = "t1", name = "Focus", location = GeoDto(1.0, 2.0)),
                "t2" to TagDto(id = "t2", name = "Quiet"),
            ),
        )
        assertEquals(2, db.taggedTaskCount())
        assertEquals(1, db.geotaggedTaskCount())
    }

    @Test
    fun repeat_row_label_matches_the_mac_description() {
        fun rule(json: String) = Json.parseToJsonElement(json)
        assertEquals(
            "every 2 weeks",
            repeatRowLabel(
                rule("""{"mode":"due_again","schedule":"fixed","every":2,"unit":"weeks","end":{"kind":"never"}}"""),
            ),
        )
        assertEquals(
            "every Monday and Friday after completion (defer another) for 6 times",
            repeatRowLabel(
                rule(
                    """{"mode":"defer_another","schedule":"after_completion","every":1,"unit":"days","end":{"kind":"after_count","date":6},"weekdays":[1,5]}""",
                ),
            ),
        )
        assertEquals(
            "every month until 2026-12-01",
            repeatRowLabel(
                rule("""{"mode":"due_again","schedule":"fixed","every":1,"unit":"months","end":{"kind":"on_date","date":"2026-12-01"}}"""),
            ),
        )
        assertEquals(
            "every 2 hours",
            repeatRowLabel(
                rule("""{"mode":"due_again","schedule":"fixed","every":2,"unit":"hours","end":{"kind":"never"}}"""),
            ),
        )
        assertEquals(
            "every 30 minutes",
            repeatRowLabel(
                rule("""{"mode":"due_again","schedule":"fixed","every":30,"unit":"minutes","end":{"kind":"never"}}"""),
            ),
        )
        assertEquals(
            "the third Thursday of every month",
            repeatRowLabel(
                rule(
                    """{"mode":"due_again","schedule":"fixed","every":1,"unit":"months","end":{"kind":"never"},"pattern":{"kind":"nth_weekday","nth":3,"weekday":4}}""",
                ),
            ),
        )
        assertEquals(
            "the last weekend day of every 2 months",
            repeatRowLabel(
                rule(
                    """{"mode":"due_again","schedule":"fixed","every":2,"unit":"months","end":{"kind":"never"},"pattern":{"kind":"last_weekend_day"}}""",
                ),
            ),
        )
        assertNull(repeatRowLabel(null))
    }

    @Test
    fun sub_day_repeats_need_a_timed_anchor() {
        val dateOnly = StampDto(at = "2026-11-28T00:00:00Z", hasTime = false)
        val timed = StampDto(at = "2026-11-28T09:00:00Z", hasTime = true)
        assertTrue(repeatNeedsClock("hours", "due_again", dateOnly, null))
        assertTrue(repeatNeedsClock("minutes", "due_again", null, dateOnly))
        assertTrue(!repeatNeedsClock("hours", "due_again", timed, null))
        assertTrue(!repeatNeedsClock("days", "due_again", dateOnly, null))
        assertTrue(repeatNeedsClock("minutes", "defer_another", timed, dateOnly))
        assertTrue(!repeatNeedsClock("minutes", "defer_another", dateOnly, timed))
        assertEquals(
            "Add a time to the due date first",
            repeatClockMessage("hours", "due_again", dateOnly, null),
        )
        assertEquals(
            "Add a time to the defer date first",
            repeatClockMessage("minutes", "defer_another", timed, dateOnly),
        )
        assertNull(repeatClockMessage("hours", "due_again", timed, null))
    }

    @Test
    fun reminder_preview_is_not_a_real_task() {
        assertTrue(isPreviewReminder("test-reminder"))
        assertFalse(isPreviewReminder("01TASKID"))
    }

    @Test
    fun non_tomato_danger_stays_vivid_red() {
        val light = themeColors(ThemeSettings(family = Family.Gruvbox), dark = false)
        assertEquals(androidx.compose.ui.graphics.Color(0xFFDC4C3E), light.danger)
        val dark = themeColors(ThemeSettings(darkFamily = Family.Gruvbox), dark = true)
        assertEquals(androidx.compose.ui.graphics.Color(0xFFFF7066), dark.danger)
    }

    @Test
    fun non_tomato_warnings_stay_clearly_yellow() {
        val light = themeColors(ThemeSettings(family = Family.Plain), dark = false)
        assertEquals(androidx.compose.ui.graphics.Color(0xFFC69214), light.warning)
        val dark = themeColors(ThemeSettings(darkFamily = Family.Plain), dark = true)
        assertEquals(androidx.compose.ui.graphics.Color(0xFFFACC15), dark.warning)
        val tomato = themeColors(ThemeSettings(family = Family.Tomato), dark = false)
        assertEquals(androidx.compose.ui.graphics.Color(0xFFEB8909), tomato.warning)
    }

    @Test
    fun tonal_card_and_sheet_surfaces_follow_the_family_and_darkness() {
        val light = themeColors(ThemeSettings(family = Family.Tomato), dark = false)
        assertNotEquals(light.background, light.card)
        assertNotEquals(light.background, light.sheet)
        val dark = themeColors(ThemeSettings(darkFamily = Family.Tomato), dark = true)
        assertTrue(dark.card.luminance() > dark.background.luminance())
        assertTrue(dark.sheet.luminance() > dark.card.luminance())
        val amoled = themeColors(
            ThemeSettings(darkFamily = Family.Midnight, amoled = true),
            dark = true,
        )
        assertEquals(androidx.compose.ui.graphics.Color.Black, amoled.background)
        assertTrue(amoled.sheet.luminance() > amoled.background.luminance())
    }

    @Test
    fun custom_accent_from_stored_hex_stays_opaque() {
        assertEquals(0xFF1A8FA1.toInt(), parseAccentColor("#1A8FA1"))
        assertEquals(0xFFB45A14.toInt(), parseAccentColor("b45a14"))
        assertNull(parseAccentColor(""))
        assertNull(parseAccentColor(null))

        // Older builds read #RRGGBB as 0x00RRGGBB (alpha 0), which made every
        // custom-accent surface transparent. Theme colors must stay opaque.
        val light = themeColors(
            ThemeSettings(
                accentMode = AccentMode.Custom,
                customAccentLight = 0x1A8FA1,
            ),
            dark = false,
        )
        assertEquals(androidx.compose.ui.graphics.Color(0xFF1A8FA1), light.accent)
        assertEquals(1f, light.accent.alpha)
        val dark = themeColors(
            ThemeSettings(
                accentMode = AccentMode.Custom,
                customAccentDark = parseAccentColor("#FFA66A"),
            ),
            dark = true,
        )
        assertEquals(androidx.compose.ui.graphics.Color(0xFFFFA66A), dark.accent)
        assertEquals(1f, dark.accent.alpha)
    }

    @Test
    fun separate_light_and_dark_wallpapers_follow_the_appearance() {
        val light = java.io.File.createTempFile("flowlist-light", ".png").apply { deleteOnExit() }
        val dark = java.io.File.createTempFile("flowlist-dark", ".png").apply { deleteOnExit() }
        val theme = ThemeSettings()
        val shared = AppPreferences(customWallpaper = light.path)
        assertTrue(shared.backgroundFor(theme, false) is AppBackground.Custom)
        assertTrue(shared.backgroundFor(theme, true) is AppBackground.Custom)
        val separate = AppPreferences(
            customWallpaper = light.path,
            wallpaperSeparate = true,
            wallpaperLight = light.path,
            wallpaperDark = dark.path,
        )
        val lightBg = separate.backgroundFor(theme, false) as AppBackground.Custom
        val darkBg = separate.backgroundFor(theme, true) as AppBackground.Custom
        assertEquals(light.path, lightBg.path)
        assertEquals(dark.path, darkBg.path)
        assertEquals(AppBackground.None, separate.copy(useWallpaper = false).backgroundFor(theme, true))
        assertEquals(AppBackground.None, separate.copy(wallpaperDark = null).backgroundFor(theme, true))
    }


    @Test
    fun phone_calendar_events_keep_all_day_dates_and_show_time_ranges() {
        val utc = java.time.ZoneId.of("UTC")
        val timed = PhoneEvent(
            id = "1",
            title = "Standup",
            start = java.time.Instant.parse("2026-12-16T09:00:00Z").toEpochMilli(),
            end = java.time.Instant.parse("2026-12-16T09:30:00Z").toEpochMilli(),
            allDay = false,
            calendarId = "7",
            calendar = "Work",
            color = null,
            location = "Room",
        )
        assertEquals(java.time.LocalDate.of(2026, 12, 16), timed.localDate(utc))
        assertEquals("09:00 – 09:30", timed.timeLabel(utc))
        val allDay = timed.copy(
            id = "2",
            title = "Holiday",
            allDay = true,
            start = java.time.Instant.parse("2026-12-16T00:00:00Z").toEpochMilli(),
            end = java.time.Instant.parse("2026-12-17T00:00:00Z").toEpochMilli(),
        )
        assertEquals("All day", allDay.timeLabel(utc))
        assertEquals(
            java.time.LocalDate.of(2026, 12, 16),
            allDay.localDate(java.time.ZoneId.of("America/Los_Angeles")),
        )
    }


    @Test
    fun project_headings_split_roots_in_project_order() {
        val project = ProjectDto(
            id = "p1",
            name = "Launch",
            headings = listOf(
                ProjectHeadingDto("h1", "Design"),
                ProjectHeadingDto("h2", "Build"),
            ),
        )
        val db = Db(
            projects = mapOf(project.id to project),
            tasks = mapOf(
                "a" to TaskDto(id = "a", title = "Loose", project = project.id),
                "b" to TaskDto(id = "b", title = "Wireframes", project = project.id, heading = "h1"),
                "c" to TaskDto(id = "c", title = "Ship", project = project.id, heading = "h2"),
                "d" to TaskDto(id = "d", title = "Orphan", project = project.id, heading = "missing"),
                "e" to TaskDto(id = "e", title = "Sub", project = project.id, parent = "b"),
            ),
        )
        val roots = db.taskViews().filter { it.parent == null }
        val sections = db.projectSections(project, roots)
        assertEquals(3, sections.size)
        assertNull(sections[0].heading)
        assertEquals(listOf("a", "d"), sections[0].tasks.map { it.id })
        assertEquals("h1", sections[1].heading?.id)
        assertEquals(listOf("b"), sections[1].tasks.map { it.id })
        assertEquals("h2", sections[2].heading?.id)
        assertEquals(listOf("c"), sections[2].tasks.map { it.id })
        val plain = db.projectSections(project.copy(headings = emptyList()), roots)
        assertEquals(1, plain.size)
        assertNull(plain[0].heading)
        assertEquals(4, plain[0].tasks.size)
    }


    @Test
    fun focus_scopes_tasks_projects_folders_and_tags() {
        fun container(kind: String, id: String) = kotlinx.serialization.json.buildJsonObject {
            put("kind", kind)
            put("id", id)
        }
        val db = Db(
            folders = mapOf(
                "root-folder" to FolderDto(
                    id = "root-folder",
                    name = "Work",
                    childOrder = listOf(container("folder", "sub"), container("project", "other-project")),
                ),
                "sub" to FolderDto(
                    id = "sub",
                    name = "Client",
                    parent = "root-folder",
                    childOrder = listOf(container("project", "focused-project")),
                ),
                "sibling" to FolderDto(id = "sibling", name = "Home"),
            ),
            projects = mapOf(
                "focused-project" to ProjectDto(
                    id = "focused-project",
                    name = "Launch",
                    folder = "sub",
                    tags = listOf("child-tag"),
                    taskOrder = listOf("p1", "p1-sub", "other"),
                ),
                "other-project" to ProjectDto(
                    id = "other-project",
                    name = "Other",
                    folder = "root-folder",
                    taskOrder = listOf("o1"),
                ),
            ),
            tags = mapOf(
                "parent-tag" to TagDto(id = "parent-tag", name = "Area"),
                "child-tag" to TagDto(id = "child-tag", name = "Work", parent = "parent-tag"),
                "unused" to TagDto(id = "unused", name = "Unused"),
            ),
            tasks = mapOf(
                "inbox" to TaskDto(id = "inbox", title = "Inbox item", tags = listOf("unused")),
                "p1" to TaskDto(id = "p1", title = "Focused", project = "focused-project"),
                "p1-sub" to TaskDto(
                    id = "p1-sub",
                    title = "Subtask",
                    project = "focused-project",
                    parent = "p1",
                    tags = listOf("child-tag"),
                ),
                "other" to TaskDto(id = "other", title = "Sibling task", project = "focused-project"),
                "o1" to TaskDto(id = "o1", title = "Outside", project = "other-project"),
            ),
            root = listOf(
                container("folder", "root-folder"),
                container("folder", "sibling"),
            ),
            inboxOrder = listOf("inbox"),
        )
        val targets = listOf("folder:sub")
        assertTrue(db.focusAllowsProject("focused-project", targets))
        assertTrue(!db.focusAllowsProject("other-project", targets))
        assertTrue(db.focusAllowsFolder("root-folder", targets))
        assertTrue(db.focusAllowsFolder("sub", targets))
        assertTrue(!db.focusAllowsFolder("sibling", targets))
        assertEquals("Work / Client / Launch", db.focusLabel("project:focused-project"))
        assertEquals("Work / Client", db.focusLabel("folder:sub"))

        val scoped = db.scopedToFocus(targets)
        assertEquals(setOf("p1", "p1-sub", "other"), scoped.tasks.keys)
        assertEquals(setOf("focused-project"), scoped.projects.keys)
        assertEquals(setOf("root-folder", "sub"), scoped.folders.keys)
        assertEquals(setOf("parent-tag", "child-tag"), scoped.tags.keys)
        assertTrue(scoped.inboxOrder.isEmpty())
        assertEquals(1, scoped.root.size)
        assertEquals(
            "root-folder",
            (scoped.root.first() as kotlinx.serialization.json.JsonObject)["id"].toString().trim('"'),
        )
        val rootFolder = scoped.folders.getValue("root-folder")
        assertEquals(1, rootFolder.childOrder.size)
        assertEquals(
            "sub",
            (rootFolder.childOrder.first() as kotlinx.serialization.json.JsonObject)["id"].toString().trim('"'),
        )
        val sub = scoped.folders.getValue("sub")
        assertEquals(1, sub.childOrder.size)
        assertEquals(
            listOf("p1", "p1-sub", "other"),
            scoped.projects.getValue("focused-project").taskOrder,
        )
        // Project focus keeps only that project and its ancestor folders.
        val projectScoped = db.scopedToFocus(listOf("project:focused-project"))
        assertEquals(setOf("focused-project"), projectScoped.projects.keys)
        assertEquals(setOf("root-folder", "sub"), projectScoped.folders.keys)
        assertEquals(setOf("p1", "p1-sub", "other"), projectScoped.tasks.keys)
    }


    @Test
    fun saved_views_match_projects_with_the_same_rules_as_tasks() {
        val db = Db(
            folders = mapOf(
                "work" to FolderDto(id = "work", name = "Work"),
                "client" to FolderDto(id = "client", name = "Client", parent = "work"),
            ),
            projects = mapOf(
                "app" to ProjectDto(id = "app", name = "Client App", folder = "client"),
                "home" to ProjectDto(id = "home", name = "Home"),
                "archived" to ProjectDto(id = "archived", name = "Old App", archived = true),
                "done" to ProjectDto(id = "done", name = "Done App", status = "done", archived = false),
            ),
        )
        fun condition(value: kotlinx.serialization.json.JsonObject) = buildJsonObject {
            put("type", "all")
            put("nodes", buildJsonArray {
                add(buildJsonObject {
                    put("type", "condition")
                    put("condition", value)
                })
            })
        }
        fun ids(perspective: PerspectiveDto) = matchingProjects(db, perspective).map { it.id }

        val text = condition(buildJsonObject { put("type", "text"); put("value", "app") })
        assertEquals(listOf("app"), ids(PerspectiveDto(filter = text)))
        assertEquals(
            listOf("app", "done"),
            ids(PerspectiveDto(filter = text, showCompleted = true)),
        )
        val folder = condition(buildJsonObject {
            put("type", "folder")
            put("id", "work")
            put("include_children", true)
        })
        assertEquals(listOf("app"), ids(PerspectiveDto(filter = folder)))
        val projectsOnly = condition(buildJsonObject {
            put("type", "item_kind")
            put("value", "project")
        })
        assertEquals(setOf("app", "home"), ids(PerspectiveDto(filter = projectsOnly)).toSet())
        val any = PerspectiveDto(filter = Json.parseToJsonElement("""{"type":"all","nodes":[]}"""))
        assertTrue(perspectiveHasMatches(db, any))
        val onlyArchived = PerspectiveDto(
            filter = condition(buildJsonObject { put("type", "text"); put("value", "old") }),
        )
        assertTrue(!perspectiveHasMatches(db, onlyArchived))
    }


    @Test
    fun rich_notes_parse_the_mac_markdown_subset() {
        val blocks = parseRichNotes("# Today\n- one\n2. two\n> note\n---")
        assertTrue(blocks[0] is RichBlock.Heading && (blocks[0] as RichBlock.Heading).level == 1)
        assertTrue(blocks[1] is RichBlock.Bullet)
        assertTrue((blocks[2] as RichBlock.Numbered).number == 2)
        assertTrue(blocks[3] is RichBlock.Quote)
        assertEquals(RichBlock.Rule, blocks[4])

        val inline = parseRichNotes("plain **bold** *italic* ~~gone~~ ++under++ `code`")
        val spans = (inline.single() as RichBlock.Paragraph).inlines
        assertTrue(spans.any { it.text == "bold" && it.style.bold })
        assertTrue(spans.any { it.text == "italic" && it.style.italic })
        assertTrue(spans.any { it.text == "gone" && it.style.strike })
        assertTrue(spans.any { it.text == "under" && it.style.underline })
        assertTrue(spans.any { it.text == "code" && it.style.code })

        fun plain(notes: String) =
            parseRichNotes(notes).single().let { block ->
                when (block) {
                    is RichBlock.Paragraph -> block.inlines.joinToString("") { it.text }
                    is RichBlock.Numbered -> block.inlines.joinToString("") { it.text }
                    else -> ""
                }
            }
        assertEquals(
            "A paragraph wrapped at eighty characters keeps reflowing in the panel.",
            plain("A paragraph wrapped at eighty\ncharacters keeps reflowing\nin the panel."),
        )
        assertEquals("First line\nSecond line", plain("First line  \nSecond line"))
        assertEquals(
            "First line continues here and ends here.",
            plain("1. First line\ncontinues here\nand ends here."),
        )
        val split = parseRichNotes("Intro text wrapped\nover two lines\n- first item")
        assertEquals(2, split.size)
        assertTrue(split[1] is RichBlock.Bullet)
        val nested = parseRichNotes("1. one\n2. two\n3. three\n  4. nested")
            .filterIsInstance<RichBlock.Numbered>()
        assertEquals(listOf(1, 2, 3, 1), nested.map { it.number })
        assertEquals(listOf(0, 0, 0, 1), nested.map { it.level })
        val image = parseRichNotes("![Cover](/tmp/cover.png)").single() as RichBlock.Image
        assertEquals("Cover", image.alt)
        assertEquals("/tmp/cover.png", image.path)
        assertTrue(!isRichNote("Just a note\nwith two lines"))
        assertTrue(isRichNote("A **bold** note"))
        assertTrue(isRichNote("- a list"))
    }


    @Test
    fun rule_tree_round_trips_and_edits_rules() {
        val filter = Json.parseToJsonElement(
            """{"type":"all","nodes":[{"type":"comment","comment":"note"},{"type":"condition","condition":{"type":"text","value":"app"}},{"type":"any","nodes":[{"type":"condition","condition":{"type":"project","id":"p1"}},{"type":"condition","condition":{"type":"project","id":"p2"}}]},{"type":"condition","condition":{"type":"planned","window":"today"}}]}""",
        )
        val root = parseRuleTree(filter)
        assertEquals(filter, root.toFilterJson())
        assertTrue(isAdvancedFilter(filter))
        assertTrue(
            !isAdvancedFilter(
                Json.parseToJsonElement(
                    """{"type":"all","nodes":[{"type":"condition","condition":{"type":"text","value":"app"}}]}""",
                ),
            ),
        )
        val conditionId = (root.children[1] as RuleNode.Condition).id
        val updated = root.replaceNode(conditionId) {
            RuleNode.Condition(
                conditionId,
                buildJsonObject { put("type", "text"); put("value", "ship") },
            )
        }
        assertEquals(
            "ship",
            ((updated.children[1] as RuleNode.Condition).condition["value"] as JsonPrimitive).content,
        )
        val added = updated.addChild(
            updated.id,
            RuleNode.Condition("new-rule", buildJsonObject { put("type", "flagged"); put("value", true) }),
        )
        assertEquals(5, added.children.size)
        val removed = added.removeNode("new-rule")
        assertEquals(4, removed.children.size)
        val commentId = (removed.children[0] as RuleNode.Comment).id
        assertEquals(3, removed.removeNode(commentId).children.size)
        // A Not node can be represented as a None group and round-trips semantically.
        val negated = parseRuleTree(
            Json.parseToJsonElement(
                """{"type":"all","nodes":[{"type":"not","node":{"type":"condition","condition":{"type":"in_inbox"}}}]}""",
            ),
        )
        val group = negated.children.single() as RuleNode.Group
        assertEquals("none", group.op)
        assertEquals(1, group.children.size)
    }


    @Test
    fun per_item_notifications_follow_defaults_removals_alerts_and_custom_times() {
        fun stamp(hour: Int) = StampDto(
            at = java.time.Instant.parse("2026-12-16T${"%02d".format(hour)}:00:00Z").toString(),
            hasTime = true,
        )
        val now = java.time.Instant.parse("2026-12-16T10:00:00Z").toEpochMilli()
        val db = Db(
            settings = SettingsDto(
                defaultDeferNotification = true,
                defaultPlannedNotification = true,
                defaultLatestStartNotification = true,
                defaultDueNotification = true,
            ),
            projects = mapOf(
                "p1" to ProjectDto(
                    id = "p1",
                    name = "Project",
                    due = stamp(15),
                ),
                "skipped" to ProjectDto(id = "skipped", name = "Skipped", archived = true, due = stamp(16)),
            ),
            tasks = mapOf(
                "t1" to TaskDto(
                    id = "t1",
                    title = "Task",
                    project = "p1",
                    due = stamp(12),
                    defer = stamp(11),
                    planned = stamp(11),
                    estimateMin = 30,
                    alerts = listOf(TaskAlertDto("due", -15)),
                    removedNotifications = setOf("planned"),
                    customNotifications = listOf(stamp(13)),
                ),
                "done" to TaskDto(
                    id = "done",
                    title = "Done",
                    project = "p1",
                    completed = true,
                    due = stamp(12),
                ),
            ),
        )
        val reminders = itemReminders(db, now)
        assertEquals(
            listOf(
                "task.t1.default.defer",
                "task.t1.default.latest_start",
                "task.t1.alert.0",
                "task.t1.default.due",
                "task.t1.custom.0",
                "project.p1.default.due",
            ),
            reminders.map { it.key },
        )
        assertTrue(reminders.none { it.key.contains("planned") })
        assertTrue(reminders.none { it.itemId == "done" || it.itemId == "skipped" })
        val due = reminders.first { it.key == "task.t1.default.due" }
        assertEquals("Project · Due · now", due.body)
        val alert = reminders.first { it.key == "task.t1.alert.0" }
        assertEquals("Project · Due · in 15m", alert.body)
        // Nothing after the 30-day horizon is scheduled.
        val far = db.copy(
            projects = emptyMap(),
            tasks = mapOf(
                "far" to TaskDto(
                    id = "far",
                    title = "Far",
                    due = StampDto(java.time.Instant.parse("2027-03-01T12:00:00Z").toString(), true),
                ),
            ),
        )
        assertTrue(itemReminders(far, now).isEmpty())
    }


    @Test
    fun project_icons_match_the_mac_icon_set() {
        assertEquals(projectIconChoices.map { it.first }.toSet(), projectIconPaths.keys)
        assertTrue(projectIconPaths.values.all { paths -> paths.isNotEmpty() })
        assertEquals("apple", projectIcon("apple").name)
        // The Mac's Apple mark is the apple path, never Material's leaf fallback.
        assertTrue(projectIconPaths.getValue("apple").first().data.startsWith("M12 20.94"))
        // Legacy "running" projects use the same person glyph as the Mac.
        assertEquals("person", projectIcon("running").name)
        assertEquals("project", projectIcon("unknown").name)
    }


    @Test
    fun floating_and_fixed_stamps_keep_their_clock_and_moment() {
        val date = java.time.LocalDate.of(2026, 12, 20)
        val time = java.time.LocalTime.of(9, 0)
        val floating = StampDto.floating(date, time, true)
        assertEquals("floating", floating.zone)
        assertTrue(floating.isFloating)
        assertEquals("2026-12-20T09:00:00Z", floating.at)
        assertEquals(date, floating.local()!!.toLocalDate())
        assertEquals(time, floating.local()!!.toLocalTime())
        assertEquals(floating.local()!!.toInstant().toEpochMilli(), floating.instantMillis())

        val fixed = StampDto.fixed(date, time, true)
        assertFalse(fixed.isFloating)
        assertEquals(fixed.local()!!.toInstant(), floating.local()!!.toInstant())
        assertEquals(java.time.ZoneId.systemDefault().id, fixed.zone)

        // Date-only floating stamps store the calendar day, not an offset instant.
        val allDay = StampDto.floating(date, java.time.LocalTime.NOON, false)
        assertEquals("2026-12-20T00:00:00Z", allDay.at)
        assertEquals(date, allDay.local()!!.toLocalDate())
    }

    @Test
    fun estimates_format_as_hours_and_minutes() {
        assertEquals("", formatEstimate(null))
        assertEquals("", formatEstimate(0))
        assertEquals("45m", formatEstimate(45))
        assertEquals("1h", formatEstimate(60))
        assertEquals("1h 5m", formatEstimate(65))
        assertEquals("1h 30m", formatEstimate(90))
        assertEquals("5h", formatEstimate(300))
        assertEquals("10h 15m", formatEstimate(615))
    }

}
