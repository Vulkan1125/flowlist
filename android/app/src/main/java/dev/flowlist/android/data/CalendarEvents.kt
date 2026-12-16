package dev.flowlist.android.data

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.provider.CalendarContract
import androidx.core.content.ContextCompat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

/** One of the phone's calendars, shown with a keep switch in Settings. */
data class PhoneCalendar(
    val id: String,
    val title: String,
    val color: Int?,
    val account: String?,
)

/** A read-only calendar occurrence, placed on the day it starts. */
data class PhoneEvent(
    val id: String,
    val title: String,
    val start: Long,
    val end: Long,
    val allDay: Boolean,
    val calendarId: String,
    val calendar: String,
    val color: Int?,
    val location: String?,
) {
    /// All-day events are stored at UTC midnight, so they keep the UTC day.
    fun localDate(zone: ZoneId = ZoneId.systemDefault()): LocalDate =
        Instant.ofEpochMilli(start)
            .atZone(if (allDay) ZoneOffset.UTC else zone)
            .toLocalDate()

    fun timeLabel(zone: ZoneId = ZoneId.systemDefault()): String {
        if (allDay) return "All day"
        val formatter = DateTimeFormatter.ofPattern("HH:mm", Locale.getDefault())
        val from = Instant.ofEpochMilli(start).atZone(zone).format(formatter)
        val to = Instant.ofEpochMilli(end).atZone(zone).format(formatter)
        return "$from – $to"
    }
}

/** Read-only access to the phone's Calendar provider. */
object PhoneCalendarStore {
    fun hasPermission(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.READ_CALENDAR) ==
            PackageManager.PERMISSION_GRANTED

    /** Every calendar on the phone, sorted by name. */
    fun calendars(context: Context): List<PhoneCalendar> {
        if (!hasPermission(context)) return emptyList()
        val projection = arrayOf(
            CalendarContract.Calendars._ID,
            CalendarContract.Calendars.CALENDAR_DISPLAY_NAME,
            CalendarContract.Calendars.CALENDAR_COLOR,
            CalendarContract.Calendars.ACCOUNT_NAME,
        )
        return runCatching {
            val calendars = mutableListOf<PhoneCalendar>()
            context.contentResolver.query(
                CalendarContract.Calendars.CONTENT_URI,
                projection,
                null,
                null,
                null,
            )?.use { cursor ->
                val idColumn = cursor.getColumnIndexOrThrow(CalendarContract.Calendars._ID)
                val nameColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Calendars.CALENDAR_DISPLAY_NAME,
                )
                val colorColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Calendars.CALENDAR_COLOR,
                )
                val accountColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Calendars.ACCOUNT_NAME,
                )
                while (cursor.moveToNext()) {
                    calendars += PhoneCalendar(
                        id = cursor.getLong(idColumn).toString(),
                        title = cursor.getString(nameColumn)?.takeIf { it.isNotBlank() }
                            ?: "Calendar",
                        color = if (cursor.isNull(colorColumn)) null else cursor.getInt(colorColumn),
                        account = cursor.getString(accountColumn)?.takeIf { it.isNotBlank() },
                    )
                }
            }
            calendars.distinctBy { it.id }.sortedBy { it.title.lowercase() }
        }.getOrDefault(emptyList())
    }

    /**
     * Occurrences starting on a local day in `[from, to]`, skipping hidden
     * calendars. The query window is padded a day each side so all-day events
     * stored at UTC midnight are never lost at a timezone edge.
     */
    fun events(
        context: Context,
        from: LocalDate,
        to: LocalDate,
        hidden: Set<String> = emptySet(),
    ): List<PhoneEvent> {
        if (!hasPermission(context) || to.isBefore(from)) return emptyList()
        val zone = ZoneId.systemDefault()
        val queryStart = from.minusDays(1).atStartOfDay(zone).toInstant().toEpochMilli()
        val queryEnd = to.plusDays(1).atStartOfDay(zone).toInstant().toEpochMilli()
        val builder = CalendarContract.Instances.CONTENT_URI.buildUpon()
        ContentUris.appendId(builder, queryStart)
        ContentUris.appendId(builder, queryEnd)
        val uri = builder.build()
        val projection = arrayOf(
            CalendarContract.Instances.EVENT_ID,
            CalendarContract.Instances.TITLE,
            CalendarContract.Instances.BEGIN,
            CalendarContract.Instances.END,
            CalendarContract.Instances.ALL_DAY,
            CalendarContract.Instances.CALENDAR_ID,
            CalendarContract.Instances.CALENDAR_DISPLAY_NAME,
            CalendarContract.Instances.CALENDAR_COLOR,
            CalendarContract.Instances.EVENT_LOCATION,
        )
        return runCatching {
            val events = mutableListOf<PhoneEvent>()
            context.contentResolver.query(uri, projection, null, null, null)?.use { cursor ->
                val idColumn = cursor.getColumnIndexOrThrow(CalendarContract.Instances.EVENT_ID)
                val titleColumn = cursor.getColumnIndexOrThrow(CalendarContract.Instances.TITLE)
                val beginColumn = cursor.getColumnIndexOrThrow(CalendarContract.Instances.BEGIN)
                val endColumn = cursor.getColumnIndexOrThrow(CalendarContract.Instances.END)
                val allDayColumn = cursor.getColumnIndexOrThrow(CalendarContract.Instances.ALL_DAY)
                val calendarIdColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Instances.CALENDAR_ID,
                )
                val calendarNameColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Instances.CALENDAR_DISPLAY_NAME,
                )
                val colorColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Instances.CALENDAR_COLOR,
                )
                val locationColumn = cursor.getColumnIndexOrThrow(
                    CalendarContract.Instances.EVENT_LOCATION,
                )
                while (cursor.moveToNext()) {
                    val calendarId = cursor.getLong(calendarIdColumn).toString()
                    if (calendarId in hidden) continue
                    val start = cursor.getLong(beginColumn)
                    val end = cursor.getLong(endColumn).takeIf { it >= start } ?: start
                    val allDay = cursor.getInt(allDayColumn) != 0
                    val day = Instant.ofEpochMilli(start)
                        .atZone(if (allDay) ZoneOffset.UTC else zone)
                        .toLocalDate()
                    if (day.isBefore(from) || day.isAfter(to)) continue
                    val eventId = cursor.getLong(idColumn)
                    events += PhoneEvent(
                        id = "$calendarId:$eventId:$start",
                        title = cursor.getString(titleColumn)?.takeIf { it.isNotBlank() }
                            ?: "Untitled event",
                        start = start,
                        end = end,
                        allDay = allDay,
                        calendarId = calendarId,
                        calendar = cursor.getString(calendarNameColumn)
                            ?.takeIf { it.isNotBlank() } ?: "Calendar",
                        color = if (cursor.isNull(colorColumn)) null else cursor.getInt(colorColumn),
                        location = cursor.getString(locationColumn)?.takeIf { it.isNotBlank() },
                    )
                }
            }
            events.distinctBy { it.id }.sortedWith(
                compareBy<PhoneEvent> { it.localDate(zone).toEpochDay() }
                    .thenBy { !it.allDay }
                    .thenBy { it.start }
                    .thenBy { it.title.lowercase() },
            )
        }.getOrDefault(emptyList())
    }
}
