package dev.flowlist.android.notify

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationManagerCompat
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.FileStore
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TaskAlertDto
import dev.flowlist.android.data.TaskDto
import dev.flowlist.android.data.effectiveDefer
import dev.flowlist.android.data.effectiveDue
import dev.flowlist.android.data.effectivePlanned
import dev.flowlist.android.data.effectiveProject
import dev.flowlist.android.data.folderPath
import dev.flowlist.android.data.tagPath
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** One upcoming per-item notification produced from the library rules. */
data class ItemReminder(
    val key: String,
    val itemId: String,
    val isProject: Boolean,
    val title: String,
    val body: String,
    val at: Long,
)

private const val DATE_ONLY_HOUR = 9
const val ITEM_HORIZON_DAYS = 30L

fun notificationAt(stamp: StampDto?, dateOnlyHour: Int = DATE_ONLY_HOUR): Long? {
    val stamp = stamp ?: return null
    val local = stamp.local() ?: return null
    return if (stamp.hasTime) {
        local.toInstant().toEpochMilli()
    } else {
        LocalDate.from(local)
            .atTime(LocalTime.of(dateOnlyHour, 0))
            .atZone(ZoneId.systemDefault())
            .toInstant()
            .toEpochMilli()
    }
}

fun customNotificationAt(stamp: StampDto, settings: SettingsDto): Long? {
    val local = stamp.local() ?: return null
    if (stamp.hasTime) return local.toInstant().toEpochMilli()
    val time = runCatching {
        LocalTime.parse(settings.defaultCustomNotificationTime ?: "09:00:00")
    }.getOrDefault(LocalTime.of(9, 0))
    return LocalDate.from(local).atTime(time).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
}

fun timingLabel(offsetMinutes: Int): String {
    if (offsetMinutes == 0) return "now"
    val minutes = kotlin.math.abs(offsetMinutes)
    val duration = when {
        minutes % 60 == 0 -> "${minutes / 60}h"
        minutes < 60 -> "${minutes}m"
        else -> "${minutes / 60}h ${minutes % 60}m"
    }
    return if (offsetMinutes < 0) "in $duration" else "$duration ago"
}

fun alertTimingLabel(offsetMinutes: Int): String {
    if (offsetMinutes == 0) return "At time"
    val minutes = kotlin.math.abs(offsetMinutes)
    val duration = when {
        minutes % 60 == 0 -> "${minutes / 60}h"
        minutes < 60 -> "${minutes}m"
        else -> "${minutes / 60}h ${minutes % 60}m"
    }
    return if (offsetMinutes < 0) "$duration before" else "$duration after"
}

fun formatNotificationTime(at: Long): String {
    val moment = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault())
    val date = moment.toLocalDate()
    val today = LocalDate.now()
    val day = when (date) {
        today -> "Today"
        today.plusDays(1) -> "Tomorrow"
        today.minusDays(1) -> "Yesterday"
        else -> if (date.year == today.year) {
            moment.format(DateTimeFormatter.ofPattern("EEE, d MMM", Locale.getDefault()))
        } else {
            moment.format(DateTimeFormatter.ofPattern("d MMM yyyy", Locale.getDefault()))
        }
    }
    return "$day · ${moment.format(DateTimeFormatter.ofPattern("HH:mm", Locale.getDefault()))}"
}

/** Build every pending per-item reminder from the shared library rules. */
fun itemReminders(db: Db, nowMillis: Long): List<ItemReminder> {
    val settings = db.settings
    val horizon = nowMillis + ITEM_HORIZON_DAYS * 24L * 60L * 60L * 1000L
    val pending = mutableListOf<ItemReminder>()

    fun itemTags(db: Db, tagIds: Collection<String>): List<String> =
        tagIds.mapNotNull { db.tagPath(it) }.take(2)

    fun projectLocation(db: Db, project: ProjectDto?): String {
        if (project == null) return "Inbox"
        val folder = db.folderPath(project.folder)
        return if (folder.isEmpty()) project.name else "$folder / ${project.name}"
    }

    fun addItem(
        itemKey: String,
        itemId: String,
        isProject: Boolean,
        title: String,
        location: String,
        tags: List<String>,
        due: StampDto?,
        defer: StampDto?,
        planned: StampDto?,
        estimateMin: Int?,
        alerts: List<TaskAlertDto>,
        removed: Set<String>,
        custom: List<StampDto>,
    ) {
        fun push(at: Long?, label: String, timing: String, slot: String) {
            if (at == null || at <= nowMillis || at > horizon) return
            val parts = mutableListOf(location, label)
            if (tags.isNotEmpty()) parts.add(tags.joinToString(", "))
            parts.add(timing)
            pending += ItemReminder(
                key = "$itemKey.$slot",
                itemId = itemId,
                isProject = isProject,
                title = title,
                body = parts.joinToString(" · "),
                at = at,
            )
        }
        fun defaultEnabled(kind: String): Boolean = when (kind) {
            "defer" -> settings.defaultDeferNotification
            "planned" -> settings.defaultPlannedNotification
            "latest_start" -> settings.defaultLatestStartNotification
            else -> settings.defaultDueNotification
        }
        for (kind in listOf("defer", "planned", "latest_start", "due")) {
            if (kind in removed || !defaultEnabled(kind)) continue
            when (kind) {
                "defer" -> push(notificationAt(defer), "Available", "now", "default.defer")
                "planned" -> push(notificationAt(planned), "Planned", "now", "default.planned")
                "latest_start" -> {
                    val dueAt = notificationAt(due)
                    val estimate = estimateMin
                    if (dueAt != null && estimate != null) {
                        push(dueAt - estimate * 60_000L, "Latest Start", "now", "default.latest_start")
                    }
                }
                "due" -> push(notificationAt(due), "Due", "now", "default.due")
            }
        }
        alerts.forEachIndexed { index, alert ->
            val base = when (alert.event) {
                "defer" -> notificationAt(defer)
                "planned" -> notificationAt(planned)
                else -> notificationAt(due)
            }
            if (base != null) {
                val label = when (alert.event) {
                    "defer" -> "Available"
                    "planned" -> "Planned"
                    else -> "Due"
                }
                push(
                    base + alert.offsetMinutes * 60_000L,
                    label,
                    timingLabel(alert.offsetMinutes),
                    "alert.$index",
                )
            }
        }
        custom.forEachIndexed { index, stamp ->
            push(customNotificationAt(stamp, settings), "Custom", "now", "custom.$index")
        }
    }

    for (task in db.tasks.values) {
        if (task.completed || task.trashedAt != null) continue
        val project = db.effectiveProject(task)
        if (project != null && (project.archived || (project.status != "active" && project.status != "on_hold"))) {
            continue
        }
        addItem(
            itemKey = "task.${task.id}",
            itemId = task.id,
            isProject = false,
            title = task.title,
            location = projectLocation(db, project),
            tags = itemTags(db, task.tags),
            due = db.effectiveDue(task),
            defer = db.effectiveDefer(task),
            planned = db.effectivePlanned(task),
            estimateMin = task.estimateMin,
            alerts = task.alerts,
            removed = task.removedNotifications,
            custom = task.customNotifications,
        )
    }
    for (project in db.projects.values) {
        if (project.archived || (project.status != "active" && project.status != "on_hold")) continue
        addItem(
            itemKey = "project.${project.id}",
            itemId = project.id,
            isProject = true,
            title = project.name,
            location = projectLocation(db, project),
            tags = itemTags(db, project.tags),
            due = project.due,
            defer = project.defer,
            planned = project.planned,
            estimateMin = null,
            alerts = project.alerts,
            removed = project.removedNotifications,
            custom = project.customNotifications,
        )
    }
    return pending.sortedWith(compareBy<ItemReminder> { it.at }.thenBy { it.key })
}

/**
 * Local notification alarms for per-item rules. Mirrors the Mac's scheduling:
 * defaults, per-item removals, relative alerts and absolute custom times are
 * rebuilt whenever the library changes.
 */
object ItemNotifications {
    const val CHANNEL = "item_reminders"
    const val ACTION = "dev.flowlist.android.ITEM_REMIND"
    const val ACTION_DISMISSED = "dev.flowlist.android.ITEM_DISMISSED"
    private const val PREFS = "flowlist.notifications"
    private const val ENABLED = "item_notifications"
    private const val SCHEDULED = "scheduled_item_alarms"

    fun enabled(context: Context): Boolean =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(ENABLED, false)

    fun setEnabled(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(ENABLED, enabled)
            .apply()
        if (enabled) {
            ensureChannel(context)
            scheduleFromDisk(context)
        } else {
            val codes = scheduled(context)
            cancelAlarms(context)
            val manager = NotificationManagerCompat.from(context)
            for (code in codes) manager.cancel(code)
        }
    }

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val channel = NotificationChannel(
            CHANNEL,
            "Task & project reminders",
            NotificationManager.IMPORTANCE_DEFAULT,
        ).apply {
            description = "Defer, planned, latest start, due and custom reminders for tasks and projects."
        }
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }

    fun scheduleFromDisk(context: Context) {
        if (!enabled(context)) return
        val snapshot = FileStore(context).loadSnapshot() ?: return
        sync(context, snapshot.db)
    }

    fun sync(context: Context, db: Db) {
        cancelAlarms(context)
        if (!enabled(context)) return
        ensureChannel(context)
        val reminders = itemReminders(db, System.currentTimeMillis())
        val codes = mutableSetOf<Int>()
        for (reminder in reminders) {
            val code = requestCode(reminder.key)
            schedule(context, code, reminder)
            codes += code
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(SCHEDULED, codes.joinToString("|"))
            .apply()
    }

    private fun schedule(context: Context, code: Int, reminder: ItemReminder) {
        if (reminder.at <= System.currentTimeMillis()) return
        val manager = context.getSystemService(AlarmManager::class.java)
        val intent = Intent(context, ItemNotificationReceiver::class.java).apply {
            action = ACTION
            putExtra("code", code)
            putExtra("key", reminder.key)
            putExtra("item_id", reminder.itemId)
            putExtra("is_project", reminder.isProject)
            putExtra("title", reminder.title)
            putExtra("body", reminder.body)
            putExtra("at", reminder.at)
        }
        val pending = PendingIntent.getBroadcast(
            context,
            code,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val exact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            manager.canScheduleExactAlarms()
        if (exact) {
            manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, reminder.at, pending)
        } else {
            manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, reminder.at, pending)
        }
    }

    fun cancelAlarms(context: Context) {
        val manager = context.getSystemService(AlarmManager::class.java)
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        for (code in scheduled(context)) {
            manager.cancel(
                PendingIntent.getBroadcast(
                    context,
                    code,
                    Intent(context, ItemNotificationReceiver::class.java).apply { action = ACTION },
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                ),
            )
        }
        prefs.edit().putString(SCHEDULED, "").apply()
    }

    fun markFired(context: Context, code: Int) {
        val saved = scheduled(context).toMutableSet()
        saved.remove(code)
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(SCHEDULED, saved.joinToString("|"))
            .apply()
    }

    private fun scheduled(context: Context): Set<Int> =
        (context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(SCHEDULED, null) ?: "")
            .split('|')
            .mapNotNull { it.toIntOrNull() }
            .toSet()

    private fun requestCode(key: String): Int = key.hashCode() and 0x7FFFFFFF
}
