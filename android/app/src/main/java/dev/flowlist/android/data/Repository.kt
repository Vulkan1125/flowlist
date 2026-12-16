package dev.flowlist.android.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put
import dev.flowlist.android.notify.TaskReminders
import java.io.File
import java.util.UUID

data class AppState(
    val paired: Boolean = false,
    /// True when this phone owns a standalone local library.
    val local: Boolean = false,
    val snapshot: Snapshot? = null,
    val pending: Set<String> = emptySet(),
    val pendingCount: Int = 0,
    val syncing: Boolean = false,
    val online: Boolean = true,
    val error: String? = null,
    val server: String = "",
    val canUndo: Boolean = false,
    val canRedo: Boolean = false,
    val undoLabel: String? = null,
    val redoLabel: String? = null,
    /// When the Mac last answered. Used for the one-minute offline notice.
    val lastSyncAt: Long? = null,
    /// When the connection was lost, or when the app opened unpaired.
    val offlineSince: Long? = null,
    /// Attachment paths with a durable copy on this phone.
    val savedAttachments: Set<String> = emptySet(),
    val savingAttachments: Boolean = false,
)

class Repository(context: Context) {
    private val appContext = context.applicationContext
    private val session = SessionStore(context)
    private val localLibrary = File(appContext.filesDir, "flowlist-local")
    private val api = Api().apply {
        if (session.local) useLocal(localLibrary.absolutePath)
    }
    private val files = FileStore(context)
    private val mutex = Mutex()
    // Snapshot JSON can be large; keep its encode and file write off the main
    // thread so a checkbox tap repaints immediately.
    private val persistMutex = Mutex()

    private var outbox: MutableList<PendingOp> = files.loadOutbox().toMutableList()
    private val savedDir = File(appContext.filesDir, "attachments").apply { mkdirs() }
    private val savedIndex = File(savedDir, "index.txt")
    private val savedPaths: MutableSet<String> = savedIndex
        .takeIf { it.exists() }
        ?.readLines()
        ?.filter { it.isNotBlank() && savedFile(it).exists() }
        ?.toMutableSet()
        ?: mutableSetOf()
    private val _state = MutableStateFlow(
        AppState(
            paired = session.paired,
            local = session.local,
            snapshot = files.loadSnapshot(),
            pending = outbox.mapNotNull { it.taskId }.toSet(),
            pendingCount = outbox.size,
            server = session.baseUrl.orEmpty(),
            offlineSince = if (session.paired && !session.local) System.currentTimeMillis() else null,
            savedAttachments = savedPaths.toSet(),
        ),
    )
    val state: StateFlow<AppState> = _state.asStateFlow()

    init {
        if (!session.paired) {
            // A token without an address (or the reverse) is unusable; start
            // pairing again rather than showing a half-configured app.
            session.clear()
        }
    }

    /// Export the standalone phone library as full Flowlist JSON.
    suspend fun exportLibrary(): String? {
        if (!session.local) {
            _state.update { it.copy(error = "Export is available in the local phone library.") }
            return null
        }
        val base = session.baseUrl ?: return null
        val token = session.token ?: return null
        return try {
            api.exportLibrary(base, token)
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            null
        }
    }

    /// Replace the standalone phone library from exported Flowlist JSON.
    suspend fun importLibrary(text: String): Boolean = mutex.withLock {
        if (!session.local) return@withLock false
        _state.update { it.copy(syncing = true, error = null) }
        try {
            val snapshot = api.importLibrary(session.baseUrl!!, session.token!!, text)
            persist(snapshot)
            _state.update {
                it.copy(
                    snapshot = snapshot,
                    syncing = false,
                    online = true,
                    error = null,
                    canUndo = snapshot.history?.canUndo == true,
                    canRedo = snapshot.history?.canRedo == true,
                    undoLabel = snapshot.history?.undoLabel,
                    redoLabel = snapshot.history?.redoLabel,
                )
            }
            true
        } catch (error: Exception) {
            _state.update { it.copy(syncing = false, error = friendly(error)) }
            false
        }
    }

    /// Create or reopen the standalone library stored on this phone.
    suspend fun startLocal(): Boolean = mutex.withLock {
        _state.update { it.copy(syncing = true, error = null) }
        try {
            session.startLocal()
            api.useLocal(localLibrary.absolutePath)
            outbox.clear()
            files.saveOutbox(outbox)
            val snapshot = api.snapshot("local", "local")
            persist(snapshot)
            _state.value = AppState(
                paired = true,
                local = true,
                snapshot = snapshot,
                online = true,
                canUndo = snapshot.history?.canUndo == true,
                canRedo = snapshot.history?.canRedo == true,
                undoLabel = snapshot.history?.undoLabel,
                redoLabel = snapshot.history?.redoLabel,
                lastSyncAt = System.currentTimeMillis(),
            )
            true
        } catch (error: Exception) {
            session.clear()
            _state.update { it.copy(syncing = false, error = friendly(error)) }
            false
        }
    }

    suspend fun pair(input: String, code: String): Boolean {
        val base = normalizeBase(input) ?: run {
            _state.update { it.copy(error = "Enter the address shown on your Mac, including the port.") }
            return false
        }
        val name = android.os.Build.MANUFACTURER
            .replaceFirstChar { it.uppercase() }
            .plus(" ")
            .plus(android.os.Build.MODEL)
            .trim()
        _state.update { it.copy(syncing = true, error = null) }
        return try {
            val result = api.pair(base, code, name)
            session.local = false
            session.baseUrl = base
            session.token = result.token
            session.deviceName = result.deviceName.ifEmpty { name }
            _state.update {
                it.copy(paired = true, server = base, syncing = false)
            }
            sync()
            true
        } catch (error: Exception) {
            _state.update {
                it.copy(syncing = false, error = friendly(error))
            }
            false
        }
    }

    /// Tries each address from a pairing QR in order, so a LAN address that
    /// is unreachable can fall through to Tailscale without another scan.
    suspend fun pairAny(addresses: List<String>, code: String): Boolean {
        for (address in addresses) {
            if (pair(address, code)) return true
        }
        if (addresses.isEmpty()) {
            _state.update { it.copy(error = "That QR code didn't include a Mac address.") }
        }
        return false
    }

    suspend fun undo(): String = history(undo = true)

    suspend fun redo(): String = history(undo = false)

    private suspend fun history(undo: Boolean): String {
        if (!_state.value.online) {
            return if (undo) "Undo needs the Mac connection" else "Redo needs the Mac connection"
        }
        sync()
        val base = session.baseUrl ?: return "Not paired with a Mac"
        val token = session.token ?: return "Not paired with a Mac"
        return try {
            val result = api.history(base, token, undo)
            if (!result.ok) {
                return result.error ?: if (undo) "Nothing to undo" else "Nothing to redo"
            }
            val db = result.db
            if (db != null) {
                val snapshot = Snapshot(result.revision, db = db, history = result.history)
                _state.update {
                    it.copy(
                        snapshot = snapshot,
                        canUndo = result.history?.canUndo == true,
                        canRedo = result.history?.canRedo == true,
                        undoLabel = result.history?.undoLabel,
                        redoLabel = result.history?.redoLabel,
                    )
                }
                persist(snapshot)
            }
            result.label ?: if (undo) "Undone" else "Redone"
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            friendly(error)
        }
    }

    private suspend fun persist(snapshot: Snapshot) = persistMutex.withLock {
        withContext(Dispatchers.IO) { files.saveSnapshot(snapshot) }
    }

    suspend fun sync() {
        if (!session.paired) return
        mutex.withLock {
            _state.update { it.copy(syncing = true) }
            try {
                flushLocked()
                val snapshot = api.snapshot(session.baseUrl!!, session.token!!)
                persist(snapshot)
                _state.update {
                    it.copy(
                        snapshot = snapshot,
                        online = true,
                        syncing = false,
                        error = null,
                        lastSyncAt = System.currentTimeMillis(),
                        offlineSince = null,
                        canUndo = snapshot.history?.canUndo == true,
                        canRedo = snapshot.history?.canRedo == true,
                        undoLabel = snapshot.history?.undoLabel,
                        redoLabel = snapshot.history?.redoLabel,
                    )
                }
            } catch (error: Exception) {
                _state.update {
                    it.copy(
                        syncing = false,
                        online = it.local,
                        error = friendly(error),
                        offlineSince = if (it.local) null else it.offlineSince ?: System.currentTimeMillis(),
                    )
                }
            }
        }
    }

    suspend fun capture(text: String, project: String? = null): TaskDto? {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return null
        val id = Ulid.next()
        val title = displayTitle(trimmed)
        val now = java.time.Instant.now().toString()
        val task = TaskDto(
            id = id,
            title = title,
            project = project,
            createdAt = now,
            modifiedAt = now,
        )
        val snapshot = _state.value.snapshot ?: Snapshot()
        val db = snapshot.db
        val updated = snapshot.copy(
            db = db.copy(
                tasks = db.tasks + (id to task),
                inboxOrder = if (project == null) db.inboxOrder + id else db.inboxOrder,
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(PendingOp(id = "op_${UUID.randomUUID()}", text = trimmed, taskId = id, label = title), id)
        if (project != null) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = updateCommand(
                        id,
                        buildJsonObject { put("project", JsonPrimitive(project)) },
                    ),
                    label = title,
                ),
                id,
            )
        }
        sync()
        return _state.value.snapshot?.db?.tasks?.get(id) ?: task
    }

    /// Creates a task with an exact title and attachments, no quick-entry
    /// parsing, so a shared file name or page title keeps every character.
    suspend fun captureShared(title: String, attachments: List<String> = emptyList()): TaskDto? {
        val clean = title.trim().ifEmpty { "Shared item" }
        val id = Ulid.next()
        val now = java.time.Instant.now().toString()
        val task = TaskDto(
            id = id,
            title = clean,
            attachments = attachments,
            createdAt = now,
            modifiedAt = now,
        )
        val snapshot = _state.value.snapshot ?: Snapshot()
        val db = snapshot.db
        val updated = snapshot.copy(
            db = db.copy(
                tasks = db.tasks + (id to task),
                inboxOrder = db.inboxOrder + id,
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = addTaskCommand(clean, attachments),
                label = clean,
            ),
            id,
        )
        sync()
        return _state.value.snapshot?.db?.tasks?.get(id) ?: task
    }

    /// Attaches an already-uploaded file path to an existing task.
    suspend fun addAttachment(taskId: String, path: String) {
        val snapshot = _state.value.snapshot ?: return
        val task = snapshot.db.tasks[taskId] ?: return
        if (path in task.attachments) return
        updateAttachments(taskId, task.attachments + path)
    }

    /// Uploads a file to the Mac and returns its library path, ready to be
    /// stored on a task in the same command.
    suspend fun uploadSharedFile(uri: Uri): String? {
        val base = session.baseUrl ?: return null
        val token = session.token ?: return null
        return try {
            val resolver = appContext.contentResolver
            val name = resolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME),
                null,
                null,
                null,
            )?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            } ?: uri.lastPathSegment ?: "attachment"
            val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                ?: throw IllegalStateException("Could not read the file.")
            if (bytes.size > 40 * 1024 * 1024) {
                throw IllegalStateException("Files are limited to 40 MB.")
            }
            api.uploadFile(base, token, name, bytes)
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            null
        }
    }

    /// Tell the Mac that this reminder was dismissed so its window can close.
    suspend fun dismissReminder(taskId: String) {
        val base = session.baseUrl ?: return
        val token = session.token ?: return
        runCatching { api.dismissReminder(base, token, taskId) }
    }

    /// Reminder ids dismissed by the Mac (or this phone) in the last few
    /// minutes. Used by the full-screen reminder to stand down.
    suspend fun dismissedReminders(): Set<String> {
        val base = session.baseUrl ?: return emptySet()
        val token = session.token ?: return emptySet()
        return runCatching {
            api.reminderDismissals(base, token).dismissals.map { it.taskId }.toSet()
        }.getOrDefault(emptySet())
    }

    suspend fun complete(taskId: String, completed: Boolean): Boolean {
        val snapshot = _state.value.snapshot ?: return false
        val task = snapshot.db.tasks[taskId] ?: return false
        if (completed) {
            val hold = snapshot.db.onHoldProjectFor(taskId)
            if (hold != null) {
                _state.update {
                    it.copy(
                        error = "Project “${hold.name}” is on hold. Set it active before completing tasks.",
                    )
                }
                return false
            }
            val blocker = snapshot.db.sequenceBlocker(taskId)
            if (blocker != null) {
                _state.update {
                    it.copy(
                        error = "Finish “${blocker.title}” first — this is a sequential list.",
                    )
                }
                return false
            }
        }
        val db = snapshot.db
        val updatedTask = task.copy(
            completed = completed,
            completedAt = if (completed) java.time.Instant.now().toString() else null,
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (taskId to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = completeCommand(listOf(taskId), completed),
                label = task.title,
            ),
        )
        sync()
        return true
    }

    /// Completes or reopens a whole selection with one command and one sync.
    /// Opt a task into or out of full-screen reminders without opening the
    /// full editor. Used by the capture sheet and the reminder itself.
    suspend fun setFullscreenReminder(task: TaskDto, enabled: Boolean) {
        val snapshot = _state.value.snapshot ?: return
        val updatedTask = task.copy(fullscreenReminder = enabled)
        val updated = snapshot.copy(db = snapshot.db.copy(tasks = snapshot.db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        TaskReminders.sync(appContext, updated.db)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(
                    task.id,
                    buildJsonObject { put("fullscreen_reminder", enabled) },
                ),
                label = if (enabled) "Full-screen reminder" else "No full-screen reminder",
            ),
        )
        sync()
    }

    suspend fun completeMany(taskIds: List<String>, completed: Boolean): Boolean {
        if (taskIds.isEmpty()) return false
        val snapshot = _state.value.snapshot ?: return false
        val db = snapshot.db
        val ids = taskIds.filter { db.tasks[it] != null }
        if (ids.isEmpty()) return false
        if (completed) {
            val hold = ids.firstNotNullOfOrNull { db.onHoldProjectFor(it) }
            if (hold != null) {
                _state.update {
                    it.copy(
                        error = "Project “${hold.name}” is on hold. Set it active before completing tasks.",
                    )
                }
                return false
            }
            val blocker = ids.firstNotNullOfOrNull { db.sequenceBlocker(it) }
            if (blocker != null) {
                _state.update {
                    it.copy(
                        error = "Finish “${blocker.title}” first — this is a sequential list.",
                    )
                }
                return false
            }
        }
        val now = java.time.Instant.now().toString()
        val tasks = db.tasks.toMutableMap()
        for (id in ids) {
            val task = tasks[id] ?: continue
            tasks[id] = task.copy(
                completed = completed,
                completedAt = if (completed) now else null,
            )
        }
        val updated = snapshot.copy(db = db.copy(tasks = tasks))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = completeCommand(ids, completed),
                label = "${ids.size} tasks",
            ),
        )
        sync()
        return true
    }

    /// Applies only the filled-in fields to every selected task in one
    /// undoable `batch_update_tasks` command.
    suspend fun batchUpdate(taskIds: List<String>, edit: BatchEdit) {
        if (taskIds.isEmpty()) return
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val ids = taskIds.filter { db.tasks[it] != null }
        if (ids.isEmpty()) return
        val addNames = edit.addTagIds.mapNotNull { db.tagPath(it) }
        val removeNames = edit.removeTagIds.mapNotNull { db.tagPath(it) }
        val patch = buildJsonObject {
            when {
                edit.clearProject -> put("project", JsonNull)
                edit.projectId != null -> put("project", JsonPrimitive(edit.projectId))
            }
            fun date(key: String, value: BatchDate) {
                when (value) {
                    BatchDate.Keep -> Unit
                    BatchDate.Clear -> put(key, JsonNull)
                    is BatchDate.Set -> put(key, stampJson(value.stamp))
                }
            }
            date("due", edit.due)
            date("defer", edit.defer)
            date("planned", edit.planned)
            when {
                edit.clearPriority -> put("priority", JsonNull)
                edit.priority != null -> put("priority", JsonPrimitive(edit.priority))
            }
            edit.flagged?.let { put("flagged", it) }
            when {
                edit.clearEstimate -> put("estimate_min", JsonNull)
                edit.estimate != null -> put("estimate_min", edit.estimate)
            }
        }
        if (patch.isEmpty() && addNames.isEmpty() && removeNames.isEmpty()) return
        val tasks = db.tasks.toMutableMap()
        for (id in ids) {
            var task = tasks[id] ?: continue
            if (edit.clearProject) {
                task = task.copy(project = null)
            } else if (edit.projectId != null) {
                task = task.copy(project = edit.projectId)
            }
            task = when (val value = edit.due) {
                BatchDate.Keep -> task
                BatchDate.Clear -> task.copy(due = null)
                is BatchDate.Set -> task.copy(due = value.stamp)
            }
            task = when (val value = edit.defer) {
                BatchDate.Keep -> task
                BatchDate.Clear -> task.copy(defer = null)
                is BatchDate.Set -> task.copy(defer = value.stamp)
            }
            task = when (val value = edit.planned) {
                BatchDate.Keep -> task
                BatchDate.Clear -> task.copy(planned = null)
                is BatchDate.Set -> task.copy(planned = value.stamp)
            }
            task = when {
                edit.clearPriority -> task.copy(priority = null)
                edit.priority != null -> task.copy(priority = edit.priority)
                else -> task
            }
            if (edit.flagged != null) task = task.copy(flagged = edit.flagged)
            task = when {
                edit.clearEstimate -> task.copy(estimateMin = null)
                edit.estimate != null -> task.copy(estimateMin = edit.estimate)
                else -> task
            }
            if (edit.addTagIds.isNotEmpty() || edit.removeTagIds.isNotEmpty()) {
                task = task.copy(
                    tags = (task.tags - edit.removeTagIds + edit.addTagIds).distinct(),
                )
            }
            task = task.copy(modifiedAt = java.time.Instant.now().toString())
            tasks[id] = task
        }
        val updated = snapshot.copy(
            db = db.copy(
                tasks = tasks,
                inboxOrder = if (edit.clearProject) {
                    (db.inboxOrder + ids).distinct()
                } else {
                    db.inboxOrder
                },
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = batchUpdateTasksCommand(ids, patch, addNames, removeNames),
                label = "Edit ${ids.size} tasks",
            ),
        )
        sync()
    }

    /// Trashes a selection and returns the local copies so Undo can put them back.
    suspend fun deleteMany(taskIds: List<String>): List<TaskDto> {
        val snapshot = _state.value.snapshot ?: return emptyList()
        val db = snapshot.db
        val removed = taskIds.mapNotNull { db.tasks[it] }
        if (removed.isEmpty()) return emptyList()
        val ids = removed.map { it.id }
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - ids.toSet()))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = deleteCommand(ids),
                label = "${ids.size} tasks",
            ),
        )
        sync()
        return removed
    }

    suspend fun restoreMany(tasks: List<TaskDto>) {
        if (tasks.isEmpty()) return
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val restored = tasks.associateBy { it.id }
        val roots = tasks
            .filter { it.project == null && it.parent == null }
            .map { it.id }
        val updated = snapshot.copy(
            db = db.copy(
                tasks = db.tasks + restored,
                inboxOrder = (db.inboxOrder + roots).distinct(),
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = restoreCommand(tasks.map { it.id }),
                label = "Restore ${tasks.size} tasks",
            ),
        )
        sync()
    }

    suspend fun purgeMany(taskIds: List<String>) {
        if (taskIds.isEmpty()) return
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val ids = taskIds.filter { db.tasks[it] != null }
        if (ids.isEmpty()) return
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - ids.toSet()))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = purgeCommand(ids),
                label = "Delete ${ids.size} tasks",
            ),
        )
        sync()
    }

    suspend fun update(task: TaskDto, edit: TaskEdit) {
        val snapshot = _state.value.snapshot ?: return
        if (edit.title.isBlank()) return
        val db = snapshot.db
        val updatedTask = task.copy(
            title = edit.title,
            notes = edit.notes,
            project = edit.project,
            due = edit.due,
            defer = edit.defer,
            planned = edit.planned,
            priority = edit.priority,
            flagged = edit.flagged,
            fullscreenReminder = edit.fullscreenReminder,
            reminderAt = edit.reminderAt,
            reminderMatchDue = edit.reminderMatchDue,
            estimateMin = edit.estimateMin,
            tags = edit.tags.toList(),
            repeat = edit.repeat,
            sequential = edit.sequential,
            stepsOneOff = edit.stepsOneOff,
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        if (task.fullscreenReminder != edit.fullscreenReminder) {
            TaskReminders.sync(appContext, updated.db)
        }

        val projectJson: JsonElement = edit.project?.let { JsonPrimitive(it) } ?: JsonNull
        val priorityJson: JsonElement = edit.priority?.let { JsonPrimitive(it) } ?: JsonNull
        val estimateJson: JsonElement = edit.estimateMin?.let { JsonPrimitive(it) } ?: JsonNull
        val dueJson: JsonElement = if (edit.due != null) stampJson(edit.due) else JsonNull
        val deferJson: JsonElement = if (edit.defer != null) stampJson(edit.defer) else JsonNull
        val plannedJson: JsonElement = if (edit.planned != null) stampJson(edit.planned) else JsonNull
        val patch = kotlinx.serialization.json.buildJsonObject {
            put("title", edit.title)
            put("notes", edit.notes)
            put("project", projectJson)
            put("due", dueJson)
            put("defer", deferJson)
            put("planned", plannedJson)
            put("priority", priorityJson)
            put("flagged", edit.flagged)
            put("fullscreen_reminder", edit.fullscreenReminder)
            put(
                "reminder_at",
                if (edit.reminderAt != null) stampJson(edit.reminderAt) else JsonNull,
            )
            put("reminder_match_due", edit.reminderMatchDue)
            put("estimate_min", estimateJson)
            put("repeat", edit.repeat ?: JsonNull)
            if (task.stepsOneOff == edit.stepsOneOff) {
                put("sequential", edit.sequential)
                put("steps_one_off", edit.stepsOneOff)
            }
        }
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(task.id, patch),
                label = edit.title,
            ),
        )
        if (task.stepsOneOff != edit.stepsOneOff) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = setTaskStepModeCommand(task.id, edit.sequential, edit.stepsOneOff),
                    label = if (edit.stepsOneOff) "Convert to one-off steps" else "Restore subtasks",
                ),
            )
        }
        if (edit.priorityAll && task.repeat != null) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = priorityCommand(listOf(task.id), edit.priority, series = true),
                    label = edit.title,
                ),
            )
        }
        val before = task.tags.toSet()
        val add = (edit.tags - before).toList()
        val remove = (before - edit.tags).toList()
        if (add.isNotEmpty() || remove.isNotEmpty()) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = setTagsCommand(task.id, add, remove),
                    label = edit.title,
                ),
            )
        }
        sync()
    }

    suspend fun addSubtask(parent: TaskDto, title: String) {
        val trimmed = title.trim()
        if (trimmed.isEmpty()) return
        val snapshot = _state.value.snapshot ?: return
        val id = Ulid.next()
        val now = java.time.Instant.now().toString()
        val child = TaskDto(
            id = id,
            title = trimmed,
            parent = parent.id,
            project = parent.project,
            createdAt = now,
            modifiedAt = now,
        )
        val updated = snapshot.copy(db = snapshot.db.copy(tasks = snapshot.db.tasks + (id to child)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = createSubtaskCommand(id, trimmed, parent.id, parent.project),
                label = trimmed,
            ),
        )
        sync()
    }

    /// Move a task's due date to a Forecast day, keeping its clock time when
    /// it had one and using an all-day date otherwise.
    suspend fun rescheduleDue(taskId: String, date: java.time.LocalDate) {
        val snapshot = _state.value.snapshot ?: return
        val task = snapshot.db.tasks[taskId] ?: return
        val hadTime = task.due?.hasTime == true
        val time = if (hadTime) {
            task.due?.local()?.toLocalTime() ?: java.time.LocalTime.MIDNIGHT
        } else {
            java.time.LocalTime.MIDNIGHT
        }
        val stamp = StampDto(
            java.time.ZonedDateTime.of(date, time, java.time.ZoneId.systemDefault())
                .toInstant()
                .toString(),
            hadTime,
        )
        val updatedTask = task.copy(due = stamp)
        val updated = snapshot.copy(
            db = snapshot.db.copy(tasks = snapshot.db.tasks + (taskId to updatedTask)),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(task.id, buildJsonObject { put("due", stampJson(stamp)) }),
                label = task.title,
            ),
        )
        sync()
    }

    suspend fun addTagToTask(taskId: String, tagId: String) {
        val snapshot = _state.value.snapshot ?: return
        val task = snapshot.db.tasks[taskId] ?: return
        if (tagId in task.tags) return
        val updatedTask = task.copy(tags = task.tags + tagId)
        val updated = snapshot.copy(
            db = snapshot.db.copy(tasks = snapshot.db.tasks + (taskId to updatedTask)),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = setTagsCommand(taskId, listOf(tagId), emptyList()),
                label = task.title,
            ),
        )
        sync()
    }

    suspend fun moveTask(taskId: String, placement: JsonObject) {
        val title = _state.value.snapshot?.db?.tasks?.get(taskId)?.title.orEmpty()
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = moveTaskCommand(taskId, placement),
                label = title,
            ),
        )
        sync()
    }

    suspend fun reorderSubtasks(parentId: String, ordered: List<TaskDto>) {
        if (ordered.isEmpty()) return
        ordered.forEachIndexed { index, child ->
            val position: JsonElement = if (index == 0) {
                JsonPrimitive("start")
            } else {
                buildJsonObject { put("after", ordered[index - 1].id) }
            }
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = moveTaskCommand(child.id, parentPlacement(parentId, position)),
                    label = child.title,
                ),
            )
        }
        sync()
    }

    suspend fun addAttachmentLink(task: TaskDto, url: String, name: String) {
        val trimmed = url.trim()
        if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) return
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val current = db.tasks[task.id] ?: task
        val link = linkWithName(trimmed, name)
        if (current.attachments.any { attachmentUrl(it) == trimmed }) return
        val attachments = current.attachments + link
        val updatedTask = current.copy(
            attachments = attachments,
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(
                    task.id,
                    buildJsonObject {
                        put(
                            "attachments",
                            buildJsonArray { attachments.forEach { add(JsonPrimitive(it)) } },
                        )
                    },
                ),
                label = task.title,
            ),
        )
        sync()
    }

    suspend fun renameAttachmentLink(
        task: TaskDto,
        original: String,
        url: String,
        name: String,
    ) {
        val trimmed = url.trim()
        if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) return
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val current = db.tasks[task.id] ?: task
        if (current.attachments.none { it == original }) return
        val link = linkWithName(trimmed, name)
        val attachments = current.attachments.map { if (it == original) link else it }
        val updatedTask = current.copy(
            attachments = attachments,
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(
                    task.id,
                    buildJsonObject {
                        put(
                            "attachments",
                            buildJsonArray { attachments.forEach { add(JsonPrimitive(it)) } },
                        )
                    },
                ),
                label = task.title,
            ),
        )
        sync()
    }

    suspend fun toggleChecklist(task: TaskDto, itemId: String, completed: Boolean) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val current = db.tasks[task.id] ?: return
        val item = current.checklist.firstOrNull { it.id == itemId } ?: return
        val updatedTask = current.copy(
            checklist = current.checklist.map { if (it.id == itemId) it.copy(completed = completed) else it },
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = checklistCommand(task.id, itemId, item.title, completed),
                label = item.title,
            ),
        )
        sync()
    }

    suspend fun addChecklist(task: TaskDto, title: String) {
        val trimmed = title.trim()
        if (trimmed.isEmpty()) return
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val current = db.tasks[task.id] ?: return
        val item = ChecklistDto(id = Ulid.next(), title = trimmed, completed = false)
        val updatedTask = current.copy(
            checklist = current.checklist + item,
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = addChecklistCommand(task.id, trimmed),
                label = trimmed,
            ),
        )
        sync()
    }

    suspend fun deleteChecklist(task: TaskDto, item: ChecklistDto) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val current = db.tasks[task.id] ?: return
        val updatedTask = current.copy(
            checklist = current.checklist.filterNot { it.id == item.id },
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = deleteChecklistCommand(task.id, item.id),
                label = item.title,
            ),
        )
        sync()
    }

    suspend fun moveChecklist(task: TaskDto, item: ChecklistDto, to: Int) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val current = db.tasks[task.id] ?: return
        val from = current.checklist.indexOfFirst { it.id == item.id }
        if (from < 0) return
        val target = to.coerceIn(0, current.checklist.lastIndex)
        if (target == from) return
        val items = current.checklist.toMutableList()
        items.removeAt(from)
        items.add(target, item)
        val updatedTask = current.copy(
            checklist = items,
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (task.id to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = moveChecklistCommand(task.id, item.id, target),
                label = "Reorder ${item.title}",
            ),
        )
        sync()
    }

    suspend fun moveSubtask(child: TaskDto, parent: TaskDto) {
        if (child.id == parent.id) return
        send(moveSubtaskCommand(child.id, parent.id), "Move “${child.title}” under “${parent.title}”")
    }

    suspend fun setProjectArchived(project: ProjectDto, archived: Boolean) {
        send(
            archiveProjectsCommand(listOf(project.id), archived),
            if (archived) "Archive “${project.name}”" else "Unarchive “${project.name}”",
        )
    }

    suspend fun updateLibrarySettings(updated: SettingsDto) {
        val current = _state.value.snapshot?.db?.settings ?: SettingsDto()
        val patch = buildJsonObject {
            if (updated.defaultReviewDays != current.defaultReviewDays) {
                put("default_review_days", updated.defaultReviewDays)
            }
            if (updated.showCompletedDays != current.showCompletedDays) {
                put("show_completed_days", updated.showCompletedDays)
            }
            if (updated.changedDays != current.changedDays) {
                put("changed_days", updated.changedDays)
            }
            if (updated.trashRetentionDays != current.trashRetentionDays) {
                put("trash_retention_days", updated.trashRetentionDays)
            }
            if (updated.autoArchiveClosedProjects != current.autoArchiveClosedProjects) {
                put("auto_archive_closed_projects", updated.autoArchiveClosedProjects)
            }
            if (updated.forecastTag != current.forecastTag) {
                put(
                    "forecast_tag",
                    updated.forecastTag?.let { JsonPrimitive(it) } ?: JsonNull,
                )
            }
            if (updated.forecastFlagged != current.forecastFlagged) {
                put("forecast_flagged", updated.forecastFlagged)
            }
            if (updated.sidebar != current.sidebar) {
                val sidebar = updated.sidebar
                put(
                    "sidebar",
                    buildJsonObject {
                        put("show_perspectives", sidebar.showPerspectives)
                        put("show_priorities", sidebar.showPriorities)
                        put("show_library", sidebar.showLibrary)
                        put("show_saved", sidebar.showSaved)
                        put("show_tags", sidebar.showTags)
                        put("counts_perspectives", sidebar.countsPerspectives)
                        put("counts_priorities", sidebar.countsPriorities)
                        put("counts_library", sidebar.countsLibrary)
                        put("counts_tags", sidebar.countsTags)
                        put(
                            "hidden",
                            buildJsonArray { sidebar.hidden.sorted().forEach { add(JsonPrimitive(it)) } },
                        )
                        put(
                            "counts_hidden",
                            buildJsonArray {
                                sidebar.countsHidden.sorted().forEach { add(JsonPrimitive(it)) }
                            },
                        )
                        put("counts_configured", sidebar.countsConfigured)
                    },
                )
            }
        }
        if (patch.isEmpty()) return
        updateSettings(updated, patch)
    }

    suspend fun updateSettings(updated: dev.flowlist.android.data.SettingsDto, patch: kotlinx.serialization.json.JsonObject) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val next = snapshot.copy(db = db.copy(settings = updated))
        _state.update { it.copy(snapshot = next) }
        persist(next)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = settingsCommand(patch),
                label = "Settings",
            ),
        )
        sync()
    }

    suspend fun deleteSeries(task: TaskDto) {
        val snapshot = _state.value.snapshot ?: return
        val series = task.repeatSeries ?: task.id
        val db = snapshot.db
        val removed = db.tasks.filterValues { it.repeatSeries == series || it.id == task.id }.keys
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - removed))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = deleteSeriesCommand(removed.toList()),
                label = task.title,
            ),
        )
        sync()
    }

    suspend fun reviewProject(project: ProjectDto) {
        val snapshot = _state.value.snapshot ?: return
        val today = java.time.LocalDate.now()
        val next = today.plusDays(project.reviewIntervalDays.toLong())
        val db = snapshot.db
        val updated = snapshot.copy(
            db = db.copy(
                projects = db.projects + (project.id to project.copy(nextReview = next.toString())),
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = reviewCommand(project.id, today.toString()),
                label = project.name,
            ),
        )
        sync()
    }

    suspend fun purge(taskId: String) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - taskId))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = purgeCommand(listOf(taskId)),
                label = "Purge task",
            ),
        )
        sync()
    }

    suspend fun delete(taskId: String): TaskDto? {
        val snapshot = _state.value.snapshot ?: return null
        val task = snapshot.db.tasks[taskId] ?: return null
        val db = snapshot.db
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - taskId))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = deleteCommand(listOf(taskId)),
                label = task.title,
            ),
        )
        sync()
        return task
    }

    suspend fun restore(task: TaskDto) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val updated = snapshot.copy(
            db = db.copy(
                tasks = db.tasks + (task.id to task),
                inboxOrder = if (task.project == null && task.parent == null) {
                    (db.inboxOrder + task.id).distinct()
                } else {
                    db.inboxOrder
                },
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = restoreCommand(listOf(task.id)),
                label = task.title,
            ),
        )
        sync()
    }

    suspend fun uploadAttachment(taskId: String, uri: Uri): Boolean {
        val base = session.baseUrl ?: return false
        val token = session.token ?: return false
        return try {
            val resolver = appContext.contentResolver
            val name = resolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME),
                null,
                null,
                null,
            )?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            } ?: uri.lastPathSegment ?: "attachment"
            val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                ?: throw IllegalStateException("Could not read the file.")
            if (bytes.size > 40 * 1024 * 1024) {
                throw IllegalStateException("Files are limited to 40 MB.")
            }
            val path = api.uploadFile(base, token, name, bytes)
            updateAttachments(taskId, (currentAttachments(taskId) + path).distinct())
            true
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            false
        }
    }

    suspend fun saveAllAttachments(): Pair<Int, Int> {
        val snapshot = _state.value.snapshot ?: return 0 to 0
        val paths = (
            snapshot.db.tasks.values.flatMap { it.attachments } +
                snapshot.db.projects.values.flatMap { it.attachments }
            ).filter { it.startsWith("/") }.distinct()
        _state.update { it.copy(savingAttachments = true) }
        var saved = 0
        var failed = 0
        for (path in paths) {
            if (path in savedPaths) {
                saved++
            } else if (saveAttachmentForOffline(path)) {
                saved++
            } else {
                failed++
            }
        }
        _state.update { it.copy(savingAttachments = false) }
        return saved to failed
    }

    suspend fun removeAllSavedAttachments() {
        savedDir.listFiles()
            ?.filter { it.isFile && it.name != "index.txt" }
            ?.forEach { it.delete() }
        savedPaths.clear()
        persistSaved()
    }

    suspend fun removeAttachment(taskId: String, path: String) {
        val next = currentAttachments(taskId).filterNot { it == path }
        updateAttachments(taskId, next)
        if (path !in next) removeSavedAttachment(path)
    }

    suspend fun saveAttachmentForOffline(path: String): Boolean {
        val base = session.baseUrl ?: return false
        val token = session.token ?: return false
        return try {
            val file = savedFile(path)
            if (!file.exists()) {
                val bytes = api.downloadFile(base, token, path)
                val temp = File(file.parentFile, "${file.name}.part")
                temp.writeBytes(bytes)
                if (!temp.renameTo(file)) {
                    file.writeBytes(bytes)
                    temp.delete()
                }
            }
            savedPaths.add(path)
            persistSaved()
            true
        } catch (error: Exception) {
            android.util.Log.w("FlowlistAttachments", "Could not save $path", error)
            _state.update { it.copy(error = friendly(error)) }
            false
        }
    }

    suspend fun removeSavedAttachment(path: String) {
        savedFile(path).delete()
        savedPaths.remove(path)
        persistSaved()
    }

    private fun savedFile(path: String): File {
        val digest = java.security.MessageDigest.getInstance("SHA-256")
            .digest(path.toByteArray())
            .joinToString("") { "%02x".format(it) }
        val extension = path.substringAfterLast('/', "")
            .substringAfterLast('.', "")
            .take(10)
            .lowercase()
        val name = if (extension.isBlank()) digest else "$digest.$extension"
        return File(savedDir, name)
    }

    private fun persistSaved() {
        runCatching {
            savedIndex.writeText(savedPaths.sorted().joinToString("\n"))
        }
        _state.update { it.copy(savedAttachments = savedPaths.toSet()) }
    }

    /// A local file for an attachment: the saved copy when present, otherwise
    /// a cache download from the Mac.
    suspend fun attachmentFile(path: String): File? {
        if (canPreviewAttachment(path).not()) return null
        val saved = savedFile(path).takeIf { path in savedPaths && it.exists() }
        if (saved != null) return saved
        val directory = File(appContext.cacheDir, "previews").apply { mkdirs() }
        val name = path.substringAfterLast('/').ifBlank { "attachment" }
        val file = File(directory, name)
        if (file.exists()) return file
        val base = session.baseUrl ?: return null
        val token = session.token ?: return null
        return try {
            val bytes = api.downloadFile(base, token, path)
            file.writeBytes(bytes)
            file
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            null
        }
    }

    suspend fun openAttachment(path: String): Boolean {
        val url = attachmentUrl(path)
        if (url.startsWith("http://") || url.startsWith("https://")) {
            return try {
                appContext.startActivity(
                    Intent(Intent.ACTION_VIEW, Uri.parse(url))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
                true
            } catch (error: Exception) {
                _state.update { it.copy(error = friendly(error)) }
                false
            }
        }
        val base = session.baseUrl ?: return false
        val token = session.token ?: return false
        return try {
            val saved = savedFile(path).takeIf { path in savedPaths && it.exists() }
            val file = saved ?: run {
                val bytes = api.downloadFile(base, token, path)
                val dir = File(appContext.cacheDir, "attachments").apply { mkdirs() }
                val name = path.substringAfterLast('/').ifBlank { "attachment" }
                File(dir, name).apply { writeBytes(bytes) }
            }
            val uri = FileProvider.getUriForFile(
                appContext,
                "${appContext.packageName}.files",
                file,
            )
            val intent = Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, mimeFor(path.substringAfterLast('/')))
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            appContext.startActivity(
                Intent.createChooser(intent, "Open attachment")
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            true
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            false
        }
    }

    private fun currentAttachments(taskId: String): List<String> =
        _state.value.snapshot?.db?.tasks?.get(taskId)?.attachments.orEmpty()

    private suspend fun updateAttachments(taskId: String, attachments: List<String>) {
        val snapshot = _state.value.snapshot ?: return
        val task = snapshot.db.tasks[taskId] ?: return
        val db = snapshot.db
        val updatedTask = task.copy(
            attachments = attachments,
            modifiedAt = java.time.Instant.now().toString(),
        )
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks + (taskId to updatedTask)))
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        val patch = buildJsonObject {
            put(
                "attachments",
                kotlinx.serialization.json.buildJsonArray {
                    attachments.forEach { add(JsonPrimitive(it)) }
                },
            )
        }
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(taskId, patch),
                label = "Attachment",
            ),
        )
        sync()
    }

    private fun mimeFor(name: String): String = when (name.substringAfterLast('.', "").lowercase()) {
        "png" -> "image/png"
        "jpg", "jpeg" -> "image/jpeg"
        "gif" -> "image/gif"
        "webp" -> "image/webp"
        "pdf" -> "application/pdf"
        "txt", "md" -> "text/plain"
        "json" -> "application/json"
        "mp4" -> "video/mp4"
        "mp3" -> "audio/mpeg"
        else -> "*/*"
    }

    suspend fun savePerspective(
        id: String,
        name: String,
        filter: kotlinx.serialization.json.JsonElement,
        groupBy: String,
        sort: String,
        projectGroupBy: String,
        projectSort: String,
        showCompleted: Boolean,
        pinned: Boolean,
        position: Int,
        icon: String?,
        description: String,
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        send(
            savePerspectiveCommand(
                id,
                trimmed,
                filter,
                groupBy,
                sort,
                projectGroupBy,
                projectSort,
                showCompleted,
                pinned,
                position,
                icon,
                description,
            ),
            "Save perspective “$trimmed”",
        )
    }

    suspend fun deletePerspective(perspective: PerspectiveDto) {
        send(deletePerspectiveCommand(perspective.id), "Delete perspective “${perspective.name}”")
    }

    suspend fun createProject(
        name: String,
        folder: String?,
        kind: String = "parallel",
        notes: String = "",
        reviewDays: Int? = null,
        icon: String = "project",
        fullscreenReminder: Boolean = false,
        completeWithLastAction: Boolean = false,
        due: StampDto? = null,
        defer: StampDto? = null,
        planned: StampDto? = null,
        tags: Set<String> = emptySet(),
        attachments: List<String> = emptyList(),
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        send(
            createProjectCommand(
                trimmed,
                folder,
                kind,
                notes,
                reviewDays,
                icon,
                fullscreenReminder,
                completeWithLastAction,
                due,
                defer,
                planned,
                tags,
                attachments,
            ),
            "New project “$trimmed”",
        )
    }

    suspend fun updateProject(
        project: ProjectDto,
        name: String,
        folder: String?,
        status: String,
        kind: String = project.kind,
        notes: String = project.notes,
        reviewDays: Int = project.reviewIntervalDays,
        icon: String = project.icon,
        fullscreenReminder: Boolean = project.fullscreenReminder,
        completeWithLastAction: Boolean = project.completeWithLastAction,
        archived: Boolean = project.archived,
        due: StampDto? = project.due,
        defer: StampDto? = project.defer,
        planned: StampDto? = project.planned,
        tags: Set<String> = project.tags.toSet(),
        attachments: List<String> = project.attachments,
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        var queued = false
        val patch = buildJsonObject {
            if (trimmed != project.name) put("name", trimmed)
            if (folder != project.folder) put("folder", folder?.let { JsonPrimitive(it) } ?: JsonNull)
            if (kind != project.kind) {
                put("kind", kind)
                put("sequential", kind == "sequential")
            }
            if (notes != project.notes) put("notes", notes)
            if (reviewDays != project.reviewIntervalDays) {
                put("review_interval_days", reviewDays)
            }
            if (icon != project.icon) put("icon", icon)
            if (fullscreenReminder != project.fullscreenReminder) {
                put("fullscreen_reminder", fullscreenReminder)
            }
            if (completeWithLastAction != project.completeWithLastAction) {
                put("complete_with_last_action", completeWithLastAction)
            }
            if (archived != project.archived) put("archived", archived)
            if (due != project.due) put("due", due?.let { stampJson(it) } ?: JsonNull)
            if (defer != project.defer) put("defer", defer?.let { stampJson(it) } ?: JsonNull)
            if (planned != project.planned) {
                put("planned", planned?.let { stampJson(it) } ?: JsonNull)
            }
            if (tags != project.tags.toSet()) {
                put("tags", buildJsonArray { tags.sorted().forEach { add(JsonPrimitive(it)) } })
            }
            if (attachments != project.attachments) {
                put(
                    "attachments",
                    buildJsonArray { attachments.forEach { add(JsonPrimitive(it)) } },
                )
            }
        }
        if (patch.isNotEmpty()) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = updateProjectCommand(project.id, patch),
                    label = "Edit project “${project.name}”",
                ),
            )
            queued = true
        }
        if (status != project.status) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = setProjectStatusCommand(project.id, status),
                    label = "Set project “${project.name}” to $status",
                ),
            )
            queued = true
        }
        if (queued) sync()
    }

    suspend fun setProjectStatus(project: ProjectDto, status: String) {
        send(setProjectStatusCommand(project.id, status), "Set project “${project.name}” to $status")
    }

    suspend fun deleteProject(project: ProjectDto) {
        send(deleteProjectCommand(project.id), "Delete project “${project.name}”")
    }

    /// Turn a task and its subtasks into a project in one undoable step. The
    /// command layer keeps the task's folder, tags, dates, notes and
    /// attachments, and converts checklist items into project tasks.
    suspend fun convertToProject(task: TaskView) {
        send(
            convertTaskToProjectCommand(task.id),
            "Convert “${task.title}” to a project",
        )
    }

    suspend fun createFolder(name: String, parent: String?, fullscreenReminder: Boolean = false) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        send(createFolderCommand(trimmed, parent, fullscreenReminder), "New folder “$trimmed”")
    }

    suspend fun updateFolder(folder: FolderDto, name: String, parent: String?) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        var queued = false
        if (trimmed != folder.name) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = renameFolderCommand(folder.id, trimmed),
                    label = "Rename folder “${folder.name}”",
                ),
            )
            queued = true
        }
        if (parent != folder.parent) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = moveFolderCommand(folder.id, parent),
                    label = "Move folder “${folder.name}”",
                ),
            )
            queued = true
        }
        if (queued) sync()
    }

    suspend fun deleteFolder(folder: FolderDto) {
        send(deleteFolderCommand(folder.id), "Delete folder “${folder.name}”")
    }

    suspend fun createTag(
        name: String,
        parent: String?,
        location: GeoDto? = null,
        status: String = "available",
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        send(createTagCommand(trimmed, parent, location, status), "New tag “$trimmed”")
    }

    suspend fun updateTag(
        tag: TagDto,
        name: String,
        parent: String?,
        location: GeoDto? = tag.location,
        status: String = tag.status,
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        val locationChanged = location != tag.location
        if (trimmed == tag.name && parent == tag.parent && !locationChanged && status == tag.status) return
        send(
            updateTagCommand(
                tag.id,
                trimmed,
                parent,
                location,
                locationChanged,
                status.takeIf { it != tag.status },
            ),
            "Edit tag “${tag.name}”",
        )
    }

    suspend fun deleteTag(tag: TagDto) {
        send(deleteTagCommand(tag.id), "Delete tag “${tag.name}”")
    }

    private suspend fun send(command: kotlinx.serialization.json.JsonObject, label: String) {
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = command,
                label = label,
            ),
        )
        sync()
    }

    suspend fun signOut() {
        val base = session.baseUrl
        val token = session.token
        session.clear()
        files.clear()
        outbox.clear()
        _state.value = AppState(paired = false)
        // Revoke on the Mac after the app has already returned to pairing, so
        // an unreachable server never leaves the screen waiting.
        if (base != null && token != null) {
            runCatching { api.unpair(base, token) }
        }
    }

    fun clearError() {
        _state.update { it.copy(error = null) }
    }

    private fun enqueue(op: PendingOp, optimisticId: String? = null) {
        outbox.add(op)
        files.saveOutbox(outbox)
        _state.update {
            it.copy(
                pending = it.pending + listOfNotNull(optimisticId),
                pendingCount = outbox.size,
            )
        }
    }

    private suspend fun flushLocked() {
        if (outbox.isEmpty()) return
        val current = _state.value.snapshot ?: Snapshot()
        val batch = outbox.toList()
        val response = api.sendOps(
            session.baseUrl!!,
            session.token!!,
            batch,
            current.revision,
        )
        // The server applies a batch in order and answers every operation; a
        // failed one is not retried forever. Network errors keep the whole
        // batch above.
        outbox.removeAll(batch.toSet())
        files.saveOutbox(outbox)
        if (response.db != null) {
            val snapshot = Snapshot(response.revision, db = response.db)
            _state.update { it.copy(snapshot = snapshot) }
            persist(snapshot)
        }
        val failure = response.results.firstOrNull { !it.ok && it.error != null }
        _state.update {
            it.copy(
                pending = outbox.mapNotNull { op -> op.taskId }.toSet(),
                pendingCount = outbox.size,
                error = failure?.error ?: it.error,
            )
        }
    }

    private fun friendly(error: Exception): String = when (error) {
        is ApiException -> error.message ?: "Flowlist refused the request."
        is java.net.SocketTimeoutException -> "The Mac did not answer. Is Flowlist open and the server running?"
        is java.net.ConnectException -> "Cannot reach the Mac. Check Wi-Fi or Tailscale and the address."
        is java.net.UnknownHostException -> "That address could not be found."
        else -> error.message ?: "Sync failed."
    }
}

object Ulid {
    private const val ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    private val random = java.security.SecureRandom()

    fun next(): String {
        val chars = CharArray(26)
        var time = System.currentTimeMillis()
        for (index in 9 downTo 0) {
            chars[index] = ALPHABET[(time and 31L).toInt()]
            time = time shr 5
        }
        for (index in 10 until 26) {
            chars[index] = ALPHABET[random.nextInt(ALPHABET.length)]
        }
        return String(chars)
    }
}

/** The title a person sees before the Mac parses the chips. */
fun displayTitle(text: String): String {
    val stripped = text
        .replace(Regex("""(^|\s)(#[^\s]+|::[^\s]+|due:\S+|defer:\S+|est:\S+|repeat:\S+)"""), " ")
        .replace(Regex("""\s+"""), " ")
        .trim()
        .removeSuffix("!")
        .trim()
    return stripped.ifEmpty { text.trim() }
}
