package dev.flowlist.android.data

import android.content.Context
import dev.flowlist.android.ui.AccentMode
import dev.flowlist.android.ui.AccentPreset
import dev.flowlist.android.ui.AppearanceMode
import dev.flowlist.android.ui.Family
import dev.flowlist.android.ui.ThemeSettings

data class AppPreferences(
    val weekStartsMonday: Boolean = true,
    val defaultTimeMinutes: Int = 9 * 60,
    val haptics: Boolean = true,
    val swipeActions: Boolean = true,
    val startTab: String = "inbox",
    val bottomBar: List<String> = listOf("inbox", "today", "forecast", "browse"),
    /// Show the text labels under the bottom bar icons.
    val bottomBarLabels: Boolean = true,
    val saveAllAttachments: Boolean = false,
    val forecastView: String = "agenda",
    /// Keep the Agenda compact month pinned open against scroll-collapse.
    val agendaCalendarPinned: Boolean = false,
    /// Show only due dates in Forecast. Per device, like the Mac.
    val forecastDueOnly: Boolean = false,
    /// Show planned dates in Forecast. Mac treats an absent choice as yes.
    val forecastPlanned: Boolean = true,
    /// Show each task's due time minus its estimate in Forecast.
    val forecastLatestStart: Boolean = false,
    val keepCompletedSubtasks: Boolean = false,
    val nearbyReminders: Boolean = true,
    /// Last Nearby map mode: "street" or "radar". Device-local.
    val nearbyMapKind: String = "street",
    /// Take over the screen when a task comes due, not just a banner.
    val fullScreenReminders: Boolean = false,
    /// Pause other media while a full-screen reminder is on screen.
    val pauseMediaOnReminder: Boolean = true,
    /// Show the user-picked image behind the app.
    val useWallpaper: Boolean = true,
    /// How strongly the wallpaper shows through the app and reminder.
    val wallpaperOpacity: Float = 0.35f,
    /// A user-picked image, shared when [wallpaperSeparate] is off.
    val customWallpaper: String? = null,
    /// Keep a different background for light and dark appearances.
    val wallpaperSeparate: Boolean = false,
    /// Background shown while the app is light when [wallpaperSeparate] is on.
    val wallpaperLight: String? = null,
    /// Background shown while the app is dark when [wallpaperSeparate] is on.
    val wallpaperDark: String? = null,
    /// Use the ambient gradient that belongs to the current theme on the
    /// full-screen reminder.
    val matchThemeBackground: Boolean = true,
    /// Reminder ambient gradient id when [matchThemeBackground] is off.
    val ambientBackground: String = "ember",
    /// Show the shared custom wallpaper on the full-screen reminder.
    val reminderUseWallpaper: Boolean = false,
    /// How strongly the wallpaper shows on the reminder.
    val reminderWallpaperOpacity: Float = 0.35f,
    /// Minutes a full-screen reminder sleeps for.
    val snoozeMinutes: Int = 15,
    /// Trash swipe layout: restore_right (left deletes, right restores),
    /// restore_left, or off.
    val trashSwipe: String = "restore_right",
    /// Legacy global sort used as the default until a view has its own choice:
    /// manual, due, defer, name, priority, flagged, estimate, created or
    /// completed_at.
    val sortBy: String = "manual",
    /// Per-view sort, keyed by tab or MoreView name. Each view keeps its own.
    val viewSorts: Map<String, String> = emptyMap(),
    /// Per-view grouping, keyed like [viewSorts].
    val viewGroups: Map<String, String> = emptyMap(),
    /// Per-view priority filter: all, high, medium or low.
    val viewPriorities: Map<String, String> = emptyMap(),
    /// Views that show completed tasks. A project is keyed `project:<id>`.
    val showCompletedViews: Set<String> = emptySet(),
    /// Views limited to tasks that are available now (not blocked).
    val availableViews: Set<String> = emptySet(),
    /// Drawer order, by perspective key. Empty means the built-in order.
    val perspectiveOrder: List<String> = emptyList(),
    /// Hide saved views that match nothing right now. Pinned views stay.
    val hideEmptyViews: Boolean = false,
    /// Hide the metadata line (project, dates, tags, counts) under task titles.
    val hideRowMetadata: Boolean = false,
    /// Show the phone's own calendar events in Forecast. Per device.
    val calendarEvents: Boolean = false,
    /// Calendars switched off in Settings; missing ids are shown.
    val calendarHidden: Set<String> = emptySet(),
    /// Device-local focus: `project:<id>` and `folder:<id>` targets.
    val focusTargets: List<String> = emptyList(),
    /// Last editor tab used per view (`simple` or `comprehensive`).
    val perspectiveTabs: Map<String, String> = emptyMap(),
    /// Per-device cleanup rules: move archived projects / old completed tasks to Trash.
    val cleanupProjectsDays: Int? = null,
    val cleanupTasksDays: Int? = null,
    /// Note editor text size in sp, and coloured Markdown headings/lists/code.
    val noteTextSize: Int = 15,
    val noteColors: Boolean = true,
    /// Allow unlocking the vault with fingerprint or face.
    val biometricUnlock: Boolean = false,
    /// Hide locked folders/projects instead of keeping placeholder rows.
    val hideLockedItems: Boolean = false,
    /// Phone-appropriate row layout: compact density and per-field metadata toggles.
    val compactRowDensity: Boolean = false,
    val showRowProject: Boolean = true,
    val showRowDates: Boolean = true,
    val showRowTags: Boolean = true,
    val showRowProgress: Boolean = true,
) {
    fun sortFor(view: String): String = viewSorts[view] ?: sortBy

    fun withSort(view: String, value: String): AppPreferences =
        copy(viewSorts = viewSorts + (view to value))

    fun groupFor(view: String): String = viewGroups[view] ?: "none"

    fun withGroup(view: String, value: String): AppPreferences =
        copy(viewGroups = viewGroups + (view to value))

    fun priorityFor(view: String): String = viewPriorities[view] ?: "all"

    fun withPriority(view: String, value: String): AppPreferences =
        copy(viewPriorities = viewPriorities + (view to value))

    fun showsCompleted(view: String): Boolean = view in showCompletedViews

    fun withShowCompleted(view: String, value: Boolean): AppPreferences =
        copy(
            showCompletedViews = if (value) {
                showCompletedViews + view
            } else {
                showCompletedViews - view
            },
        )

    fun onlyAvailable(view: String): Boolean = view in availableViews

    fun withAvailable(view: String, value: Boolean): AppPreferences =
        copy(
            availableViews = if (value) {
                availableViews + view
            } else {
                availableViews - view
            },
        )
}

class PreferencesStore(context: Context) {
    private val prefs = context.getSharedPreferences("flowlist.prefs", Context.MODE_PRIVATE)

    fun load(): AppPreferences {
        fun settingsMap(key: String): Map<String, String> =
            (prefs.getString(key, null) ?: "")
                .split('|')
                .mapNotNull { part ->
                    val split = part.indexOf('=')
                    if (split <= 0) {
                        null
                    } else {
                        part.substring(0, split) to part.substring(split + 1)
                    }
                }
                .toMap()
        val viewSorts = settingsMap("view_sorts")
        val viewGroups = settingsMap("view_groups")
        val viewPriorities = settingsMap("view_priorities")
        val showCompletedViews = (prefs.getString("show_completed_views", null) ?: "")
            .split('|')
            .filter { it.isNotBlank() }
            .toSet()
        val availableViews = (prefs.getString("available_views", null) ?: "")
            .split('|')
            .filter { it.isNotBlank() }
            .toSet()
        val perspectiveTabs = settingsMap("perspective_tabs")
        return AppPreferences(
            weekStartsMonday = prefs.getBoolean("week_monday", true),
            defaultTimeMinutes = prefs.getInt("default_time", 9 * 60),
            haptics = prefs.getBoolean("haptics", true),
            swipeActions = prefs.getBoolean("swipe_actions", true),
            startTab = prefs.getString("start_tab", "inbox") ?: "inbox",
            bottomBar = (prefs.getString("bottom_bar", null) ?: "inbox|today|forecast|browse")
                .split('|')
                .filter { it.isNotBlank() }
                .take(4)
                .ifEmpty { listOf("inbox", "today", "forecast", "browse") },
            bottomBarLabels = prefs.getBoolean("bottom_bar_labels", true),
            saveAllAttachments = prefs.getBoolean("save_all_attachments", false),
            forecastView = when (prefs.getString("forecast_view", "agenda")) {
                "agenda" -> "agenda"
                else -> "week"
            },
            forecastDueOnly = prefs.getBoolean("forecast_due_only", false),
            agendaCalendarPinned = prefs.getBoolean("agenda_calendar_pinned", false),
            forecastPlanned = prefs.getBoolean("forecast_planned", true),
            forecastLatestStart = prefs.getBoolean("forecast_latest_start", false),
            keepCompletedSubtasks = prefs.getBoolean("keep_completed_subtasks", false),
            nearbyReminders = prefs.getBoolean("nearby_reminders", true),
            nearbyMapKind = prefs.getString("nearby_map_kind", "street")
                ?.takeIf { it == "street" || it == "radar" } ?: "street",
            fullScreenReminders = prefs.getBoolean("full_screen_reminders", false),
            pauseMediaOnReminder = prefs.getBoolean("pause_media_on_reminder", true),
            useWallpaper = prefs.getBoolean("use_wallpaper", true),
            wallpaperOpacity = prefs.getFloat("wallpaper_opacity", 0.35f),
            customWallpaper = prefs.getString("custom_wallpaper", null),
            wallpaperSeparate = prefs.getBoolean("wallpaper_separate", false),
            wallpaperLight = prefs.getString("wallpaper_light", null),
            wallpaperDark = prefs.getString("wallpaper_dark", null),
            matchThemeBackground = prefs.getBoolean("match_theme_background", true),
            ambientBackground = prefs.getString("ambient_background", "ember") ?: "ember",
            reminderUseWallpaper = prefs.getBoolean("reminder_use_wallpaper", false),
            reminderWallpaperOpacity = prefs.getFloat("reminder_wallpaper_opacity", 0.35f),
            snoozeMinutes = prefs.getInt("snooze_minutes", 15),
            trashSwipe = prefs.getString("trash_swipe", "restore_right") ?: "restore_right",
            sortBy = prefs.getString("sort_by", "manual") ?: "manual",
            viewSorts = viewSorts,
            viewGroups = viewGroups,
            viewPriorities = viewPriorities,
            showCompletedViews = showCompletedViews,
            availableViews = availableViews,
            perspectiveOrder = (prefs.getString("perspective_order", null) ?: "")
                .split('|')
                .filter { it.isNotBlank() },
            hideEmptyViews = prefs.getBoolean("hide_empty_views", false),
            hideRowMetadata = prefs.getBoolean("hide_row_metadata", false),
            calendarEvents = prefs.getBoolean("calendar_events", false),
            calendarHidden = (prefs.getString("calendar_hidden", null) ?: "")
                .split('|')
                .filter { it.isNotBlank() }
                .toSet(),
            focusTargets = (prefs.getString("focus_targets", null) ?: "")
                .split('|')
                .filter { it.isNotBlank() },
            perspectiveTabs = perspectiveTabs,
            cleanupProjectsDays = prefs.getInt("cleanup_projects_days", 0).takeIf { it > 0 },
            cleanupTasksDays = prefs.getInt("cleanup_tasks_days", 0).takeIf { it > 0 },
            noteTextSize = prefs.getInt("note_text_size", 15).coerceIn(12, 22),
            noteColors = prefs.getBoolean("note_colors", true),
            biometricUnlock = prefs.getBoolean("biometric_unlock", false),
            hideLockedItems = prefs.getBoolean("hide_locked_items", false),
            compactRowDensity = prefs.getBoolean("compact_row_density", false),
            showRowProject = prefs.getBoolean("show_row_project", true),
            showRowDates = prefs.getBoolean("show_row_dates", true),
            showRowTags = prefs.getBoolean("show_row_tags", true),
            showRowProgress = prefs.getBoolean("show_row_progress", true),
        )
    }

    fun save(value: AppPreferences) {
        prefs.edit()
            .putBoolean("week_monday", value.weekStartsMonday)
            .putInt("default_time", value.defaultTimeMinutes)
            .putBoolean("haptics", value.haptics)
            .putBoolean("swipe_actions", value.swipeActions)
            .putString("start_tab", value.startTab)
            .putString("bottom_bar", value.bottomBar.take(4).joinToString("|"))
            .putBoolean("bottom_bar_labels", value.bottomBarLabels)
            .putBoolean("save_all_attachments", value.saveAllAttachments)
            .putString("forecast_view", value.forecastView)
            .putBoolean("forecast_due_only", value.forecastDueOnly)
            .putBoolean("agenda_calendar_pinned", value.agendaCalendarPinned)
            .putBoolean("forecast_planned", value.forecastPlanned)
            .putBoolean("forecast_latest_start", value.forecastLatestStart)
            .putBoolean("keep_completed_subtasks", value.keepCompletedSubtasks)
            .putBoolean("nearby_reminders", value.nearbyReminders)
            .putString("nearby_map_kind", if (value.nearbyMapKind == "radar") "radar" else "street")
            .putBoolean("full_screen_reminders", value.fullScreenReminders)
            .putBoolean("pause_media_on_reminder", value.pauseMediaOnReminder)
            .putBoolean("use_wallpaper", value.useWallpaper)
            .putFloat("wallpaper_opacity", value.wallpaperOpacity)
            .putString("custom_wallpaper", value.customWallpaper)
            .putBoolean("wallpaper_separate", value.wallpaperSeparate)
            .putString("wallpaper_light", value.wallpaperLight)
            .putString("wallpaper_dark", value.wallpaperDark)
            .putBoolean("match_theme_background", value.matchThemeBackground)
            .putString("ambient_background", value.ambientBackground)
            .putBoolean("reminder_use_wallpaper", value.reminderUseWallpaper)
            .putFloat("reminder_wallpaper_opacity", value.reminderWallpaperOpacity)
            .putInt("snooze_minutes", value.snoozeMinutes)
            .putString("trash_swipe", value.trashSwipe)
            .putString("sort_by", value.sortBy)
            .putString(
                "view_sorts",
                value.viewSorts.entries.joinToString("|") { "${it.key}=${it.value}" },
            )
            .putString(
                "view_groups",
                value.viewGroups.entries.joinToString("|") { "${it.key}=${it.value}" },
            )
            .putString(
                "view_priorities",
                value.viewPriorities.entries.joinToString("|") { "${it.key}=${it.value}" },
            )
            .putString("show_completed_views", value.showCompletedViews.joinToString("|"))
            .putString("available_views", value.availableViews.joinToString("|"))
            .putString("perspective_order", value.perspectiveOrder.joinToString("|"))
            .putBoolean("hide_empty_views", value.hideEmptyViews)
            .putBoolean("hide_row_metadata", value.hideRowMetadata)
            .putBoolean("calendar_events", value.calendarEvents)
            .putString("calendar_hidden", value.calendarHidden.joinToString("|"))
            .putString("focus_targets", value.focusTargets.joinToString("|"))
            .putString(
                "perspective_tabs",
                value.perspectiveTabs.entries.joinToString("|") { "${it.key}=${it.value}" },
            )
            .putInt("cleanup_projects_days", value.cleanupProjectsDays ?: 0)
            .putInt("cleanup_tasks_days", value.cleanupTasksDays ?: 0)
            .putInt("note_text_size", value.noteTextSize.coerceIn(12, 22))
            .putBoolean("note_colors", value.noteColors)
            .putBoolean("biometric_unlock", value.biometricUnlock)
            .putBoolean("hide_locked_items", value.hideLockedItems)
            .putBoolean("compact_row_density", value.compactRowDensity)
            .putBoolean("show_row_project", value.showRowProject)
            .putBoolean("show_row_dates", value.showRowDates)
            .putBoolean("show_row_tags", value.showRowTags)
            .putBoolean("show_row_progress", value.showRowProgress)
            .apply()
    }
}
