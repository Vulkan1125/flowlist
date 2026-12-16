package dev.flowlist.android.notify

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import dev.flowlist.android.FlowlistApplication
import dev.flowlist.android.MainActivity
import dev.flowlist.android.R
import dev.flowlist.android.data.FileStore
import dev.flowlist.android.data.effectiveProject
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** Posts a per-item notification alarm, standing down when the item was
 * completed, trashed, closed or dismissed on the other device. */
class ItemNotificationReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val intentAction = intent.action ?: return
        if (intentAction == ItemNotifications.ACTION_DISMISSED) {
            val itemId = intent.getStringExtra("item_id") ?: return
            val app = context.applicationContext as? FlowlistApplication ?: return
            val pending = goAsync()
            CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
                try {
                    app.repository.dismissReminder(itemId)
                } finally {
                    pending.finish()
                }
            }
            return
        }
        if (intentAction != ItemNotifications.ACTION) return
        val itemId = intent.getStringExtra("item_id") ?: return
        val code = intent.getIntExtra("code", itemId.hashCode() and 0x7FFFFFFF)
        val title = intent.getStringExtra("title") ?: "Reminder"
        val body = intent.getStringExtra("body").orEmpty()
        val isProject = intent.getBooleanExtra("is_project", false)
        ItemNotifications.markFired(context, code)

        val pending = goAsync()
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try {
                val app = context.applicationContext as? FlowlistApplication
                val repository = app?.repository
                val db = repository?.state?.value?.snapshot?.db
                    ?: FileStore(context).loadSnapshot()?.db
                var handled = false
                if (db != null) {
                    handled = if (isProject) {
                        val project = db.projects[itemId]
                        project == null || project.archived ||
                            (project.status != "active" && project.status != "on_hold")
                    } else {
                        val task = db.tasks[itemId]
                        task == null || task.completed || task.trashedAt != null ||
                            db.effectiveProject(task)?.let {
                                it.archived || (it.status != "active" && it.status != "on_hold")
                            } == true
                    }
                }
                if (!handled && repository != null) {
                    val dismissed = withTimeoutOrNull(1_500) {
                        runCatching { repository.dismissedReminders() }.getOrDefault(emptySet())
                    }.orEmpty()
                    if (itemId in dismissed) handled = true
                }
                if (handled || !DueNotifications.canPost(context)) return@launch
                ItemNotifications.ensureChannel(context)
                val open = Intent(context, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
                }
                val contentIntent = PendingIntent.getActivity(
                    context,
                    code,
                    open,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                )
                val deleteIntent = PendingIntent.getBroadcast(
                    context,
                    code,
                    Intent(context, ItemNotificationReceiver::class.java).apply {
                        setAction(ItemNotifications.ACTION_DISMISSED)
                        putExtra("item_id", itemId)
                        putExtra("is_project", isProject)
                    },
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                )
                val notification = NotificationCompat.Builder(context, ItemNotifications.CHANNEL)
                    .setSmallIcon(R.drawable.ic_stat_flowlist)
                    .setContentTitle(title)
                    .setContentText(body)
                    .setStyle(NotificationCompat.BigTextStyle().bigText(body))
                    .setContentIntent(contentIntent)
                    .setDeleteIntent(deleteIntent)
                    .setAutoCancel(true)
                    .setCategory(NotificationCompat.CATEGORY_REMINDER)
                    .build()
                NotificationManagerCompat.from(context).notify(code, notification)
            } finally {
                pending.finish()
            }
        }
    }
}
