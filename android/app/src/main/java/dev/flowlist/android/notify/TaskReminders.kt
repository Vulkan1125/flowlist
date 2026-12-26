package dev.flowlist.android.notify

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.FileStore
import androidx.core.app.NotificationManagerCompat
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.effectiveProject
import dev.flowlist.android.data.fullscreenReminderStamps
import dev.flowlist.android.data.taskProjectIsOpen
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/**
 * Exact, per-task reminders. When full-screen reminders are enabled the alarm
 * fires a [ReminderReceiver], which posts a high-importance notification with a
 * full-screen intent. The system shows it over the lock screen and, on most
 * phones, takes over the screen.
 */
object TaskReminders {
    const val CHANNEL = "full_screen"
    const val ACTION = "dev.flowlist.android.REMIND"
    private const val PREFS = "flowlist.notifications"
    private const val SCHEDULED = "scheduled_reminders"
    private const val SNOOZED = "snoozed_reminders"
    private const val HORIZON_DAYS = 30L

    fun enabled(context: Context): Boolean =
        context.getSharedPreferences("flowlist.prefs", Context.MODE_PRIVATE)
            .getBoolean("full_screen_reminders", false)

    fun setEnabled(context: Context, enabled: Boolean) {
        if (enabled) {
            ensureChannel(context)
            scheduleFromDisk(context)
        } else {
            cancelAll(context)
        }
    }

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val channel = NotificationChannel(
            CHANNEL,
            "Full-screen reminders",
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = "Takes over the screen when a task comes due."
            lockscreenVisibility = android.app.Notification.VISIBILITY_PUBLIC
            setSound(
                RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build(),
            )
            enableVibration(true)
            vibrationPattern = longArrayOf(0, 500, 300, 500)
        }
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }

    fun scheduleFromDisk(context: Context) {
        if (!enabled(context)) return
        val snapshot = FileStore(context).loadSnapshot() ?: return
        sync(context, snapshot.db)
    }

    fun sync(context: Context, db: Db) {
        cancelScheduled(context)
        if (!enabled(context)) {
            clearSnoozes(context)
            return
        }
        ensureChannel(context)
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        val horizon = now + HORIZON_DAYS * 24L * 60L * 60L * 1000L
        val entries = linkedMapOf<Int, String>()
        val snoozed = prefs.getStringSet(SNOOZED, emptySet()).orEmpty().toMutableSet()
        val keptSnoozes = mutableSetOf<String>()
        for (task in db.tasks.values) {
            if (task.completed || task.trashedAt != null) continue
            if (!db.taskProjectIsOpen(task)) continue
            val stamps = db.fullscreenReminderStamps(task)
            if (stamps.isEmpty()) continue
            val project = db.effectiveProject(task)?.name
            stamps.forEachIndexed { index, stamp ->
                val at = reminderAt(stamp) ?: return@forEachIndexed
                if (at <= now || at > horizon) return@forEachIndexed
                val slotKey = if (stamps.size == 1) task.id else "${task.id}#$index"
                val code = requestCode(slotKey)
                schedule(context, task.id, task.title, project, at, slotKey, code)
                entries[code] = task.id
            }
        }
        // Snoozed alarms override the task's main slot and survive later syncs.
        for (taskId in snoozed) {
            val at = prefs.getLong(snoozeAtKey(taskId), 0L)
            if (at <= now) continue
            val task = db.tasks[taskId] ?: continue
            if (task.completed || task.trashedAt != null) continue
            if (!db.taskProjectIsOpen(task)) continue
            val title = prefs.getString(snoozeTitleKey(taskId), null) ?: task.title
            val project = prefs.getString(snoozeProjectKey(taskId), null)
                ?: db.effectiveProject(task)?.name
            val code = requestCode(taskId)
            entries.entries.removeAll { it.value == taskId }
            schedule(context, taskId, title, project, at, taskId, code)
            entries[code] = taskId
            keptSnoozes += taskId
        }
        if (keptSnoozes != snoozed) {
            prefs.edit().putStringSet(SNOOZED, keptSnoozes).apply()
        }
        saveScheduled(context, entries)
    }

    fun snooze(context: Context, taskId: String, title: String, project: String?, minutes: Int) {
        val at = System.currentTimeMillis() + minutes * 60_000L
        if (at <= System.currentTimeMillis()) return
        val code = requestCode(taskId)
        val previous = scheduledEntries(context)
        previous.entries
            .filter { it.value == taskId && it.key != code }
            .forEach { cancelCode(context, it.key) }
        schedule(context, taskId, title, project, at, taskId, code)
        val entries = previous.toMutableMap()
        entries.entries.removeAll { it.value == taskId }
        entries[code] = taskId
        saveScheduled(context, entries)
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val snoozed = prefs.getStringSet(SNOOZED, emptySet()).orEmpty().toMutableSet()
        snoozed += taskId
        prefs.edit()
            .putStringSet(SNOOZED, snoozed)
            .putLong(snoozeAtKey(taskId), at)
            .putString(snoozeTitleKey(taskId), title)
            .putString(snoozeProjectKey(taskId), project)
            .apply()
    }

    fun sendTest(context: Context) {
        ensureChannel(context)
        val intent = intentFor(context, "test-reminder", "Flowlist test reminder", null, System.currentTimeMillis())
        Handler(Looper.getMainLooper()).postDelayed({
            ReminderReceiver().onReceive(context, intent)
        }, 2_000)
    }

    /** Open the alarm screen directly, so the background can be previewed. */
    fun preview(context: Context) {
        context.startActivity(
            Intent(context, ReminderActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK
                putExtra("task_id", "test-reminder")
                putExtra("title", "Full-screen reminder test")
                putExtra("project", "Flowlist")
                putExtra("due_at", System.currentTimeMillis())
            },
        )
    }

    /// Mark one alarm as fired (or every alarm for the task when no code is
    /// supplied, as a Dismiss/Snooze action does).
    fun markFired(context: Context, taskId: String, alarmCode: Int? = null) {
        val entries = scheduledEntries(context).toMutableMap()
        if (alarmCode != null) {
            entries.remove(alarmCode)
        } else {
            val removed = entries.entries.filter { it.value == taskId }.map { it.key }
            entries.entries.removeAll { it.value == taskId }
            removed.forEach { cancelCode(context, it) }
            NotificationManagerCompat.from(context).cancel(reminderNotificationId(taskId))
        }
        saveScheduled(context, entries)
        if (alarmCode == null || alarmCode == requestCode(taskId)) {
            clearSnooze(context, taskId)
        }
    }

    private fun schedule(
        context: Context,
        taskId: String,
        title: String,
        project: String?,
        at: Long,
        slotKey: String,
        code: Int,
    ) {
        if (at <= System.currentTimeMillis()) return
        val manager = context.getSystemService(AlarmManager::class.java)
        val reminder = Intent(context, ReminderActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK
            putExtra("task_id", taskId)
            putExtra("title", title)
            putExtra("project", project)
            putExtra("due_at", at)
        }
        val broadcast = PendingIntent.getBroadcast(
            context,
            code,
            intentFor(context, taskId, title, project, at, code),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val show = PendingIntent.getActivity(
            context,
            (code + 1) and 0x7FFFFFFF,
            reminder,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val exact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            manager.canScheduleExactAlarms()
        if (exact) {
            // Alarm clocks get the system's strongest delivery path and are
            // exempt from Doze. The broadcast then raises the overlay (phone
            // unlocked) or the full-screen intent (phone locked).
            manager.setAlarmClock(AlarmManager.AlarmClockInfo(at, show), broadcast)
        } else {
            manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, broadcast)
        }
    }

    private fun cancelScheduled(context: Context) {
        for (code in scheduledEntries(context).keys) {
            cancelCode(context, code)
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(SCHEDULED, "")
            .apply()
    }

    private fun cancelCode(context: Context, code: Int) {
        val manager = context.getSystemService(AlarmManager::class.java)
        val broadcast = PendingIntent.getBroadcast(
            context,
            code,
            Intent(context, ReminderReceiver::class.java).apply { action = ACTION },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        manager.cancel(broadcast)
        broadcast.cancel()
        val show = PendingIntent.getActivity(
            context,
            (code + 1) and 0x7FFFFFFF,
            Intent(context, ReminderActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        manager.cancel(show)
        show.cancel()
        NotificationManagerCompat.from(context).cancel(code)
    }

    fun cancelAll(context: Context) {
        cancelScheduled(context)
        clearSnoozes(context)
    }

    private fun clearSnoozes(context: Context) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val edit = prefs.edit().putStringSet(SNOOZED, emptySet())
        prefs.all.keys
            .filter { it.startsWith("snooze_") }
            .forEach { edit.remove(it) }
        edit.apply()
    }

    private fun clearSnooze(context: Context, taskId: String) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val snoozed = prefs.getStringSet(SNOOZED, emptySet()).orEmpty().toMutableSet()
        snoozed -= taskId
        prefs.edit()
            .putStringSet(SNOOZED, snoozed)
            .remove(snoozeAtKey(taskId))
            .remove(snoozeTitleKey(taskId))
            .remove(snoozeProjectKey(taskId))
            .apply()
    }

    private fun scheduledEntries(context: Context): Map<Int, String> =
        (context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(SCHEDULED, null) ?: "")
            .split('|')
            .mapNotNull { part ->
                if (part.isBlank()) return@mapNotNull null
                val split = part.split(':', limit = 2)
                val code = split[0].toIntOrNull() ?: return@mapNotNull null
                code to (split.getOrNull(1) ?: "")
            }
            .toMap()

    private fun saveScheduled(context: Context, entries: Map<Int, String>) {
        val text = entries.entries
            .sortedBy { it.key }
            .joinToString("|") { "${it.key}:${it.value}" }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(SCHEDULED, text)
            .apply()
    }

    private fun snoozeAtKey(taskId: String) = "snooze_at_$taskId"
    private fun snoozeTitleKey(taskId: String) = "snooze_title_$taskId"
    private fun snoozeProjectKey(taskId: String) = "snooze_project_$taskId"

    private fun requestCode(key: String): Int = reminderNotificationId(key)

    private fun intentFor(
        context: Context,
        taskId: String,
        title: String,
        project: String?,
        dueAt: Long,
        alarmCode: Int = -1,
    ): Intent = Intent(context, ReminderReceiver::class.java).apply {
        action = ACTION
        putExtra("task_id", taskId)
        putExtra("title", title)
        putExtra("project", project)
        putExtra("due_at", dueAt)
        if (alarmCode >= 0) putExtra("alarm_code", alarmCode)
    }

    private fun reminderAt(stamp: StampDto?): Long? {
        val stamp = stamp ?: return null
        val zoned = stamp.local() ?: return null
        return if (stamp.hasTime) {
            zoned.toInstant().toEpochMilli()
        } else {
            LocalDate.from(zoned)
                .atTime(LocalTime.of(9, 0))
                .atZone(ZoneId.systemDefault())
                .toInstant()
                .toEpochMilli()
        }
    }
}
