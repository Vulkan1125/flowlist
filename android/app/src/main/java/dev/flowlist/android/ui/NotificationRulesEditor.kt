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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.data.StampDto
import dev.flowlist.android.data.TaskAlertDto
import dev.flowlist.android.data.label
import dev.flowlist.android.notify.alertTimingLabel
import dev.flowlist.android.notify.customNotificationAt
import dev.flowlist.android.notify.formatNotificationTime
import dev.flowlist.android.notify.notificationAt
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

private val defaultKinds = listOf("defer", "planned", "latest_start", "due")
private val alertEvents = listOf("due", "defer", "planned")
private val alertOffsets = listOf(0, -5, -10, -15, -30, -60, 60)

private fun kindLabel(kind: String): String = when (kind) {
    "defer" -> "Available"
    "planned" -> "Planned"
    "latest_start" -> "Latest Start"
    else -> "Due"
}

private fun eventLabel(event: String): String = when (event) {
    "defer" -> "Available"
    "planned" -> "Planned"
    else -> "Due"
}

private fun globalDefaultEnabled(settings: SettingsDto, kind: String): Boolean = when (kind) {
    "defer" -> settings.defaultDeferNotification
    "planned" -> settings.defaultPlannedNotification
    "latest_start" -> settings.defaultLatestStartNotification
    else -> settings.defaultDueNotification
}

private fun customStampLabel(stamp: StampDto, settings: SettingsDto): String {
    val at = customNotificationAt(stamp, settings) ?: return stamp.label()
    return formatNotificationTime(at)
}

/**
 * Per-item notification rules shared by the task and project editors: default
 * reminders that can be switched off for this item, relative alerts and
 * absolute custom notification times.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun NotificationRulesEditor(
    due: StampDto?,
    defer: StampDto?,
    planned: StampDto?,
    estimateMin: Int?,
    effectiveDue: StampDto? = due,
    effectiveDefer: StampDto? = defer,
    effectivePlanned: StampDto? = planned,
    settings: SettingsDto,
    alerts: List<TaskAlertDto>,
    removedNotifications: Set<String>,
    customNotifications: List<StampDto>,
    onAlertsChange: (List<TaskAlertDto>) -> Unit,
    onRemovedChange: (Set<String>) -> Unit,
    onCustomChange: (List<StampDto>) -> Unit,
    weekStartsMonday: Boolean = true,
    defaultTimeMinutes: Int = 9 * 60,
    label: String = "Notifications",
    modifier: Modifier = Modifier,
) {
    val colors = flow
    var addingAlert by remember { mutableStateOf(false) }
    var alertEvent by remember { mutableStateOf("due") }
    var showCustomSheet by remember { mutableStateOf(false) }

    fun defaultTime(kind: String): Long? = when (kind) {
        "defer" -> notificationAt(effectiveDefer)
        "planned" -> notificationAt(effectivePlanned)
        "latest_start" -> {
            val dueAt = notificationAt(effectiveDue)
            if (dueAt != null && estimateMin != null) dueAt - estimateMin * 60_000L else null
        }
        "due" -> notificationAt(effectiveDue)
        else -> null
    }

    fun alertBase(event: String): StampDto? = when (event) {
        "defer" -> effectiveDefer
        "planned" -> effectivePlanned
        else -> effectiveDue
    }

    Column(modifier = modifier) {
        Text(
            text = label.uppercase(),
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.Bold,
            letterSpacing = 0.6.sp,
            color = colors.faint,
        )
        Spacer(modifier = Modifier.height(6.dp))

        var anyRow = false
        defaultKinds.forEach { kind ->
            val at = defaultTime(kind) ?: return@forEach
            val globallyEnabled = globalDefaultEnabled(settings, kind)
            val checked = globallyEnabled && kind !in removedNotifications
            anyRow = true
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = globallyEnabled) {
                        onRemovedChange(
                            if (kind in removedNotifications) {
                                removedNotifications - kind
                            } else {
                                removedNotifications + kind
                            },
                        )
                    }
                    .padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Checkbox(
                    checked = checked,
                    onCheckedChange = null,
                    enabled = globallyEnabled,
                    colors = CheckboxDefaults.colors(
                        checkedColor = colors.accent,
                        uncheckedColor = colors.hairline,
                    ),
                )
                Spacer(modifier = Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = kindLabel(kind),
                        style = MaterialTheme.typography.bodyMedium,
                        color = if (globallyEnabled) colors.ink else colors.faint,
                    )
                    Text(
                        text = if (globallyEnabled) {
                            formatNotificationTime(at)
                        } else {
                            "Off by default in Settings → Notifications"
                        },
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
            }
        }
        alerts.forEachIndexed { index, alert ->
            val base = alertBase(alert.event)
            val at = notificationAt(base)?.let { it + alert.offsetMinutes * 60_000L }
            anyRow = true
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f).padding(start = 6.dp)) {
                    Text(
                        text = "${eventLabel(alert.event)} · ${alertTimingLabel(alert.offsetMinutes)}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.ink,
                    )
                    Text(
                        text = if (at != null) formatNotificationTime(at) else "Needs a ${eventLabel(alert.event).lowercase()} date",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
                IconButton(
                    onClick = { onAlertsChange(alerts.filterIndexed { i, _ -> i != index }) },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(Icons.Rounded.Close, "Remove reminder", tint = colors.faint, modifier = Modifier.size(16.dp))
                }
            }
        }
        customNotifications.forEachIndexed { index, stamp ->
            anyRow = true
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f).padding(start = 6.dp)) {
                    Text(
                        text = "Custom",
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.ink,
                    )
                    Text(
                        text = customStampLabel(stamp, settings),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
                IconButton(
                    onClick = { onCustomChange(customNotifications.filterIndexed { i, _ -> i != index }) },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(Icons.Rounded.Close, "Remove custom reminder", tint = colors.faint, modifier = Modifier.size(16.dp))
                }
            }
        }
        if (!anyRow) {
            Text(
                text = "No notifications. Add a date above or create a custom time.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                modifier = Modifier.padding(vertical = 4.dp),
            )
        }

        FlowMenuRow(
            text = "Add reminder",
            options = listOf(
                FlowDropdownOption(label = "Relative alert") {
                    addingAlert = true
                },
                FlowDropdownOption(label = "Custom date & time") {
                    showCustomSheet = true
                },
            ),
            modifier = Modifier.padding(top = 6.dp),
        )
        if (addingAlert) {
            Spacer(modifier = Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "RELATIVE ALERT",
                    style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.7.sp),
                    fontWeight = FontWeight.Bold,
                    color = colors.faint,
                    modifier = Modifier.weight(1f),
                )
                IconButton(
                    onClick = { addingAlert = false },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = "Close alert picker",
                        tint = colors.faint,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
            FlowDropdownField(
                label = "Relative to",
                value = eventLabel(alertEvent),
                options = alertEvents.map { event ->
                    FlowDropdownOption(
                        label = eventLabel(event),
                        selected = alertEvent == event,
                    ) { alertEvent = event }
                },
            )
            if (alertBase(alertEvent) == null) {
                Text(
                    text = "Add a ${eventLabel(alertEvent).lowercase()} date to this item first.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.warning,
                    modifier = Modifier.padding(top = 6.dp, start = 4.dp),
                )
            } else {
                FlowDropdownField(
                    label = "When",
                    value = "Choose timing",
                    valueColor = colors.faint,
                    options = alertOffsets.map { offset ->
                        FlowDropdownOption(label = alertTimingLabel(offset)) {
                            val candidate = TaskAlertDto(alertEvent, offset)
                            if (candidate !in alerts) onAlertsChange(alerts + candidate)
                            addingAlert = false
                        }
                    },
                )
            }
        }
    }

    if (showCustomSheet) {
        DueDateSheet(
            title = "Custom notification",
            initial = null,
            weekStartsMonday = weekStartsMonday,
            defaultTime = LocalTime.of(defaultTimeMinutes / 60, defaultTimeMinutes % 60),
            onDismiss = { showCustomSheet = false },
            onSet = { value ->
                showCustomSheet = false
                if (value != null && value !in customNotifications) {
                    onCustomChange(customNotifications + value)
                }
            },
        )
    }
}
