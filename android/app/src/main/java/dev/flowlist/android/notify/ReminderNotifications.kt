package dev.flowlist.android.notify

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.RingtoneManager
import androidx.core.app.NotificationCompat
import dev.flowlist.android.MainActivity
import dev.flowlist.android.data.PreferencesStore

/** Notification id for the summary card when several reminders are due. */
const val BATCH_ID = 0x464C42

/** Stable positive notification/alarm id for a task across all reminder paths. */
fun reminderNotificationId(taskId: String): Int = taskId.hashCode() and 0x7FFFFFFF

/** The high-priority alarm notification, shared by the receiver and overlay. */
fun buildReminderNotification(
    context: Context,
    taskId: String,
    title: String,
    project: String?,
    dueAt: Long,
): android.app.Notification {
    val reminder = Intent(context, ReminderActivity::class.java).apply {
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK
        putExtra("task_id", taskId)
        putExtra("title", title)
        putExtra("project", project)
        putExtra("due_at", dueAt)
    }
    val fullScreen = PendingIntent.getActivity(
        context,
        reminderNotificationId(taskId),
        reminder,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
    val openApp = Intent(context, MainActivity::class.java).apply {
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        putExtra("tab", "today")
    }
    val content = PendingIntent.getActivity(
        context,
        (reminderNotificationId(taskId) + 1) and 0x7FFFFFFF,
        openApp,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
    val snoozeMinutes = PreferencesStore(context).load().snoozeMinutes
    fun action(action: String, code: Int): PendingIntent = PendingIntent.getBroadcast(
        context,
        code,
        Intent(context, ReminderActionReceiver::class.java).apply {
            this.action = action
            putExtra("task_id", taskId)
            putExtra("title", title)
            putExtra("project", project)
            putExtra("due_at", dueAt)
            putExtra("minutes", snoozeMinutes)
        },
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
    val dismiss = action(ReminderActionReceiver.ACTION_DISMISS, (reminderNotificationId(taskId) + 2) and 0x7FFFFFFF)
    val snooze = action(ReminderActionReceiver.ACTION_SNOOZE, (reminderNotificationId(taskId) + 3) and 0x7FFFFFFF)
    val snoozeLabel = if (snoozeMinutes == 60) "Snooze 1 hour" else "Snooze $snoozeMinutes mins"
    val text = if (project.isNullOrBlank()) "Reminder · Inbox" else "Reminder · $project"
    val smallIcon = NotificationIcons.small(context)
    return NotificationCompat.Builder(context, TaskReminders.CHANNEL)
        .flowlistIcons(context)
        .setContentTitle(title)
        .setContentText(text)
        .setCategory(NotificationCompat.CATEGORY_ALARM)
        .setPriority(NotificationCompat.PRIORITY_MAX)
        .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
        .setOnlyAlertOnce(true)
        .setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM))
        .setWhen(dueAt)
        .setShowWhen(true)
        .setAutoCancel(true)
        .setContentIntent(content)
        .setFullScreenIntent(fullScreen, true)
        .addAction(NotificationCompat.Action(smallIcon, "Dismiss", dismiss))
        .addAction(NotificationCompat.Action(smallIcon, snoozeLabel, snooze))
        .build()
}


/** One silent summary for a batch of reminders due together. */
fun buildBatchNotification(context: Context, count: Int): android.app.Notification {
    val openApp = Intent(context, MainActivity::class.java).apply {
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        putExtra("tab", "today")
    }
    val content = PendingIntent.getActivity(
        context,
        BATCH_ID,
        openApp,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
    val title = if (count == 1) "1 reminder due" else "$count reminders due"
    return NotificationCompat.Builder(context, TaskReminders.CHANNEL)
        .flowlistIcons(context)
        .setContentTitle(title)
        .setContentText("Open Flowlist to review them.")
        .setCategory(NotificationCompat.CATEGORY_ALARM)
        .setPriority(NotificationCompat.PRIORITY_MAX)
        .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
        .setOnlyAlertOnce(true)
        .setSilent(true)
        .setContentIntent(content)
        .setAutoCancel(false)
        .build()
}
