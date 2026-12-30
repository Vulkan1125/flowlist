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
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import dev.flowlist.android.notify.TaskReminders
import java.io.File
import java.util.UUID

data class SyncChoice(
    val localItems: Int,
    val macItems: Int,
)

enum class SyncChoiceAction { Merge, UseMac, UsePhone }

data class AppState(
    val paired: Boolean = false,
    /// True when this phone owns a standalone local library.
    val local: Boolean = false,
    /// True when the local library optionally syncs with a Mac.
    val macPaired: Boolean = false,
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
    /// When the Mac last answered. Used for the offline notice.
    val lastSyncAt: Long? = null,
    /// When the Mac connection was lost.
    val offlineSince: Long? = null,
    /// Both libraries have data and the user must pick how to combine them.
    val syncChoice: SyncChoice? = null,
    /// Attachment paths with a durable copy on this phone.
    val savedAttachments: Set<String> = emptySet(),
    val savingAttachments: Boolean = false,
    /// Multi-replica sync (file store or HTTPS) local status and target fields.
    val multiSyncEnabled: Boolean = false,
    val multiSyncReplica: String? = null,
    val multiSyncLocalOps: Int = 0,
    val multiSyncPrunedThrough: Long = 0,
    val multiSyncStore: String? = null,
    val multiSyncMessage: String? = null,
    val multiSyncBusy: Boolean = false,
    val syncTarget: String = "",
    val syncToken: String = "",
    val syncCaCert: String = "",
    val syncFingerprint: String = "",
)

private fun JsonElement.countItems(): Int {
    val objectValue = this as? JsonObject ?: return 0
    val tasks = (objectValue["tasks"] as? JsonObject)?.size ?: 0
    val projects = (objectValue["projects"] as? JsonObject)?.size ?: 0
    return tasks + projects
}

private fun JsonElement.isEmptyLibrary(): Boolean {
    val objectValue = this as? JsonObject ?: return true
    // A fresh library already carries the shipped default perspective, so
    // perspectives are not part of the emptiness check.
    val maps = listOf("tasks", "projects", "folders", "tags")
    if (maps.any { (objectValue[it] as? JsonObject)?.isNotEmpty() == true }) return false
    return (objectValue["locked"] as? JsonArray)?.isNotEmpty() != true
}

class Repository(context: Context) {
    private val appContext = context.applicationContext
    private val session = SessionStore(appContext)
    private val localLibrary = File(appContext.filesDir, "flowlist-local")
    private val localApi = LocalApi(localLibrary.absolutePath)
    private val api = Api()
    private val files = FileStore(appContext)
    private val mutex = Mutex()
    // Snapshot JSON can be large; keep its encode and file write off the main
    // thread so a checkbox tap repaints immediately.
    private val persistMutex = Mutex()

    /// Operations not yet applied to the local Rust core.
    private var outbox: MutableList<PendingOp> = files.loadOutbox().toMutableList()
    /// Operations already applied locally but not yet accepted by the Mac.
    private var macOutbox: MutableList<PendingOp> = files.loadMacOutbox().toMutableList()
    private var lastMacRevision: Long = session.macRevision
    private var macDiscoveryAt: Long = 0L
    private var migratedSnapshot: Snapshot? = null

    private val savedDir = File(appContext.filesDir, "attachments").apply { mkdirs() }
    private val savedIndex = File(savedDir, "index.txt")
    private val savedPaths: MutableSet<String> = savedIndex
        .takeIf { it.exists() }
        ?.readLines()
        ?.filter { it.isNotBlank() && (savedFile(it).exists() || File(it).exists()) }
        ?.toMutableSet()
        ?: mutableSetOf()

    init {
        if (!session.paired) {
            // A token without an address (or the reverse) is unusable; start
            // pairing again rather than showing a half-configured app.
            session.clear()
        }
        if (session.legacyRemote) {
            migrateLegacySession()
        }
    }

    /// Convert an old remote-only companion install into a local mirror with
    /// the same Mac, keeping the cached library and any queued operations.
    private fun migrateLegacySession() {
        val base = session.baseUrl ?: return
        val token = session.token ?: return
        val device = session.deviceName.orEmpty()
        val cached = files.loadSnapshot()
        val legacyOutbox = outbox.toList()
        fun restore(): Snapshot = if (cached != null) {
            localApi.replaceNow(Json.encodeToJsonElement(Db.serializer(), cached.db))
        } else {
            localApi.replaceNow(kotlinx.serialization.json.buildJsonObject {})
        }
        try {
            migratedSnapshot = restore()
        } catch (error: Exception) {
            // A leftover local library (for example one with a vault) can block
            // the restore. Move it aside so the cached Mac library can land.
            runCatching {
                val backup = File(appContext.filesDir, "flowlist-local-old-${System.currentTimeMillis()}")
                if (localLibrary.exists()) localLibrary.renameTo(backup)
                localLibrary.mkdirs()
                LocalApi(localLibrary.absolutePath)
            }
            migratedSnapshot = runCatching { restore() }.getOrNull()
        }
        macOutbox = legacyOutbox.toMutableList()
        files.saveMacOutbox(macOutbox)
        outbox.clear()
        files.saveOutbox(outbox)
        session.migrateLegacyToLocal()
        lastMacRevision = 0L
        session.macRevision = 0L
        session.macChoicePending = false
    }

    private fun AppState.withMultiSyncStatus(status: JsonObject): AppState {
        val enabled = status["enabled"]?.jsonPrimitive?.booleanOrNull == true
        val replica = status["replica"]?.let {
            if (it is JsonNull) null else it.jsonPrimitive.contentOrNull
        }
        val localOps = status["local_ops"]?.jsonPrimitive?.intOrNull ?: 0
        val pruned = status["pruned_through"]?.jsonPrimitive?.longOrNull ?: 0L
        val store = status["store"] as? JsonObject
        val storeLine = store?.let {
            val ops = it["ops"]?.jsonPrimitive?.intOrNull ?: 0
            val order = it["latest_order"]?.jsonPrimitive?.longOrNull ?: 0L
            "Store $ops ops · order $order"
        }
        return copy(
            multiSyncEnabled = enabled,
            multiSyncReplica = replica,
            multiSyncLocalOps = localOps,
            multiSyncPrunedThrough = pruned,
            multiSyncStore = storeLine,
        )
    }

    private fun initialState(): AppState {
        val localReady = session.local
        val snapshot = if (localReady) {
            migratedSnapshot
                ?: runCatching { localApi.snapshotNow() }.getOrNull()
                ?: files.loadSnapshot()
        } else {
            files.loadSnapshot()
        }
        val base = AppState(
            paired = session.paired,
            local = localReady,
            macPaired = session.macPaired,
            snapshot = snapshot,
            pending = outbox.mapNotNull { it.taskId }.toSet(),
            pendingCount = outbox.size,
            server = session.macBaseUrl ?: session.baseUrl.orEmpty(),
            offlineSince = if (session.macPaired) System.currentTimeMillis() else null,
            savedAttachments = savedPaths.toSet(),
            canUndo = snapshot?.history?.canUndo == true,
            canRedo = snapshot?.history?.canRedo == true,
            undoLabel = snapshot?.history?.undoLabel,
            redoLabel = snapshot?.history?.redoLabel,
            syncTarget = session.syncTarget,
            syncToken = session.syncToken,
            syncCaCert = session.syncCaCert,
            syncFingerprint = session.syncFingerprint,
        )
        if (!localReady) return base
        val status = runCatching { localApi.localSyncStatusNow() }.getOrNull() ?: return base
        return base.withMultiSyncStatus(status)
    }

    private val _state = MutableStateFlow(initialState())
    val state: StateFlow<AppState> = _state.asStateFlow()

    /// Export the phone library as Flowlist JSON or TaskPaper.
    suspend fun exportLibrary(format: String = "json"): String? {
        return try {
            localApi.exportLibrary(format)
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            null
        }
    }

    /// Import Flowlist JSON or TaskPaper, replacing or merging with the phone
    /// library. When a Mac is paired the imported library is pushed on the
    /// next sync.
    suspend fun importLibrary(
        text: String,
        format: String = "auto",
        merge: Boolean = false,
    ): Boolean = applyImported {
        localApi.importLibrary(text, format, merge)
    }

    /// Add an .eml message as one task with its attachments. The message is
    /// parsed and its attachments copied by the shared Rust core.
    suspend fun importEmail(bytes: ByteArray): Boolean = importEmailTask(bytes) != null

    /// Import an .eml message and return the task it created, so a share can
    /// open the new task for review.
    suspend fun importEmailTask(bytes: ByteArray): TaskDto? {
        val before = _state.value.snapshot?.db?.tasks?.keys.orEmpty()
        if (!applyImported { localApi.importEmail(bytes) }) return null
        val tasks = _state.value.snapshot?.db?.tasks.orEmpty()
        val created = tasks.keys.firstOrNull { it !in before } ?: return null
        return tasks[created]
    }

    private suspend fun applyImported(import: suspend () -> Snapshot): Boolean {
        val imported = mutex.withLock {
            _state.update { it.copy(syncing = true, error = null) }
            try {
                val snapshot = import()
                persist(snapshot)
                if (session.macPaired) {
                    session.macFullPush = true
                }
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
        if (imported && session.macPaired) sync()
        return imported
    }

    /// Create or reopen the standalone library stored on this phone.
    suspend fun startLocal(): Boolean = mutex.withLock {
        _state.update { it.copy(syncing = true, error = null) }
        try {
            session.startLocal()
            var failure: String? = null
            val pendingBeforeStart = outbox.toList()
            if (pendingBeforeStart.isNotEmpty()) {
                val initial = localApi.snapshot()
                val response = localApi.ops(pendingBeforeStart, initial.revision)
                failure = response.results.firstOrNull { !it.ok && it.error != null }?.error
                outbox.removeAll(pendingBeforeStart.toSet())
                files.saveOutbox(outbox)
            }
            macOutbox.clear()
            files.saveMacOutbox(macOutbox)
            val snapshot = localApi.snapshot()
            persist(snapshot)
            _state.update { current ->
                current.copy(
                    paired = true,
                    local = true,
                    macPaired = session.macPaired,
                    snapshot = snapshot,
                    pending = emptySet(),
                    pendingCount = 0,
                    syncing = false,
                    online = true,
                    error = failure,
                    server = session.macBaseUrl.orEmpty(),
                    canUndo = snapshot.history?.canUndo == true,
                    canRedo = snapshot.history?.canRedo == true,
                    undoLabel = snapshot.history?.undoLabel,
                    redoLabel = snapshot.history?.redoLabel,
                    lastSyncAt = System.currentTimeMillis(),
                    offlineSince = null,
                    syncChoice = null,
                )
            }
            true
        } catch (error: Exception) {
            session.clear()
            _state.update { it.copy(syncing = false, error = friendly(error)) }
            false
        }
    }

    /// Pair with a Mac. The phone always keeps its own library; pairing adds
    /// an optional sync target, and the first sync decides whether to adopt,
    /// merge or keep the phone copy.
    suspend fun pair(input: String, code: String): Boolean = pairWithFallbacks(listOf(input), code)

    /// Tries each address from a pairing QR in order, so a LAN address that
    /// is unreachable can fall through to Tailscale without another scan.
    suspend fun pairAny(addresses: List<String>, code: String): Boolean {
        if (addresses.isEmpty()) {
            _state.update { it.copy(error = "That QR code didn't include a Mac address.") }
            return false
        }
        return pairWithFallbacks(addresses, code)
    }

    private suspend fun pairWithFallbacks(addresses: List<String>, code: String): Boolean {
        val candidates = addresses.mapNotNull { normalizeBase(it) }.distinct()
        if (candidates.isEmpty()) {
            _state.update {
                it.copy(error = "Enter the address shown on your Mac, including the port.")
            }
            return false
        }
        if (!session.local || !_state.value.paired) {
            if (!startLocal()) return false
        }
        val name = android.os.Build.MANUFACTURER
            .replaceFirstChar { it.uppercase() }
            .plus(" ")
            .plus(android.os.Build.MODEL)
            .trim()
        _state.update { it.copy(syncing = true, error = null) }
        var last: Exception? = null
        for (base in candidates) {
            try {
                val result = api.pair(base, code, name)
                val device = result.deviceName.ifEmpty { name }
                session.setMac(base, result.token, device, bases = candidates)
                session.macChoicePending = true
                lastMacRevision = 0L
                macOutbox.clear()
                files.saveMacOutbox(macOutbox)
                _state.update {
                    it.copy(
                        paired = true,
                        macPaired = true,
                        server = base,
                        syncing = false,
                        error = null,
                    )
                }
                sync()
                return true
            } catch (error: Exception) {
                if (!isConnectivity(error)) {
                    _state.update { it.copy(syncing = false, error = friendly(error)) }
                    return false
                }
                last = error
            }
        }
        _state.update {
            it.copy(
                syncing = false,
                error = friendly(last ?: ApiException("Not paired with a Mac.")),
            )
        }
        return false
    }

    suspend fun undo(): String = history(undo = true)

    suspend fun redo(): String = history(undo = false)

    private suspend fun history(undo: Boolean): String {
        var shouldSync = false
        val label = mutex.withLock {
            try {
                flushLocalLocked()
                val result = localApi.history(undo)
                if (!result.ok) {
                    return@withLock result.error ?: if (undo) "Nothing to undo" else "Nothing to redo"
                }
                val snapshot = localApi.snapshot()
                persist(snapshot)
                if (session.macPaired) {
                    session.macFullPush = true
                    shouldSync = true
                }
                _state.update {
                    it.copy(
                        snapshot = snapshot,
                        canUndo = snapshot.history?.canUndo == true,
                        canRedo = snapshot.history?.canRedo == true,
                        undoLabel = snapshot.history?.undoLabel,
                        redoLabel = snapshot.history?.redoLabel,
                    )
                }
                result.label ?: if (undo) "Undone" else "Redone"
            } catch (error: Exception) {
                _state.update { it.copy(error = friendly(error)) }
                friendly(error)
            }
        }
        if (shouldSync) sync()
        return label
    }

    private suspend fun persist(snapshot: Snapshot) = persistMutex.withLock {
        withContext(Dispatchers.IO) { files.saveSnapshot(snapshot) }
    }

    private fun isConnectivity(error: Exception): Boolean = when (error) {
        is ApiException -> false
        is java.net.SocketTimeoutException,
        is java.net.ConnectException,
        is java.net.UnknownHostException,
        is java.io.IOException,
        -> true
        else -> false
    }

    private fun macSyncPaused(): Boolean =
        _state.value.snapshot?.vault.blocksMacSync() == true

    /**
     * Runs one request against the Mac, trying every paired address (usually
     * LAN first, Tailscale next) and remembering the one that answered. A
     * network switch therefore retries immediately instead of reporting the
     * Mac offline until the next scheduled sync.
     */
    private suspend fun <T> onMac(block: suspend (base: String, token: String) -> T): T {
        val token = session.macToken ?: throw ApiException("Not paired with a Mac.")
        val active = session.macBaseUrl
        val bases = session.macBases
        if (bases.isEmpty()) throw ApiException("Not paired with a Mac.")
        var last: Exception? = null
        for (base in bases) {
            try {
                val value = block(base, token)
                if (base != active) {
                    session.setMacBase(base)
                    _state.update { it.copy(server = base) }
                }
                if (System.currentTimeMillis() - macDiscoveryAt > 5 * 60_000L) {
                    macDiscoveryAt = System.currentTimeMillis()
                    runCatching {
                        val found = api.infoBases(base)
                        if (found.isNotEmpty()) session.addMacBases(found)
                    }
                }
                return value
            } catch (error: Exception) {
                if (!isConnectivity(error)) throw error
                last = error
            }
        }
        throw last ?: ApiException("Not paired with a Mac.")
    }

    private fun applySyncError(error: Exception) {
        val offline = isConnectivity(error)
        val answered = error is ApiException
        _state.update {
            it.copy(
                syncing = false,
                online = when {
                    offline -> false
                    answered -> true
                    else -> it.online
                },
                offlineSince = when {
                    offline -> it.offlineSince ?: System.currentTimeMillis()
                    answered -> null
                    else -> it.offlineSince
                },
                error = if (offline) it.error else friendly(error),
            )
        }
    }

    private fun saveMultiSyncConfig(target: String, token: String, caCert: String, fingerprint: String) {
        session.syncTarget = target.trim()
        session.syncToken = token.trim()
        session.syncCaCert = caCert.trim()
        session.syncFingerprint = fingerprint.trim()
        _state.update {
            it.copy(
                syncTarget = session.syncTarget,
                syncToken = session.syncToken,
                syncCaCert = session.syncCaCert,
                syncFingerprint = session.syncFingerprint,
            )
        }
    }

    private suspend fun refreshMultiSyncLocked(target: String, token: String, caCert: String, fingerprint: String): JsonObject? =
        runCatching {
            localApi.syncStatus(target, token, caCert, fingerprint)
        }.onSuccess { status ->
            _state.update { it.withMultiSyncStatus(status) }
        }.getOrNull()

    suspend fun refreshMultiSync() {
        if (!session.local) return
        mutex.withLock {
            val status = runCatching { localApi.localSyncStatusNow() }.getOrNull() ?: return
            _state.update { it.withMultiSyncStatus(status) }
        }
    }

    suspend fun enableMultiSync() = mutex.withLock {
        _state.update { it.copy(multiSyncBusy = true, multiSyncMessage = null) }
        try {
            val outcome = localApi.syncInit()
            val already = outcome["already_enabled"]?.jsonPrimitive?.booleanOrNull == true
            val replica = outcome["replica"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val status = localApi.localSyncStatusNow()
            _state.update {
                it.withMultiSyncStatus(status).copy(
                    multiSyncBusy = false,
                    multiSyncMessage = if (already) {
                        "Sync already enabled on this phone"
                    } else {
                        "Sync enabled · replica ${replica.takeLast(8)}"
                    },
                )
            }
        } catch (error: Exception) {
            _state.update {
                it.copy(multiSyncBusy = false, multiSyncMessage = friendly(error))
            }
        }
    }

    private suspend fun applyMultiSyncSnapshot(snapshot: Snapshot?) {
        if (snapshot == null) return
        persist(snapshot)
        _state.update {
            it.copy(
                snapshot = snapshot,
                canUndo = snapshot.history?.canUndo == true,
                canRedo = snapshot.history?.canRedo == true,
                undoLabel = snapshot.history?.undoLabel,
                redoLabel = snapshot.history?.redoLabel,
            )
        }
    }

    suspend fun runMultiSync(target: String, token: String, caCert: String, fingerprint: String) {
        if (!session.local) return
        saveMultiSyncConfig(target, token, caCert, fingerprint)
        mutex.withLock {
            _state.update { it.copy(multiSyncBusy = true, multiSyncMessage = null) }
            try {
                flushLocalLocked()
                val (outcome, snapshot) = localApi.syncRun(
                    session.syncTarget,
                    session.syncToken,
                    session.syncCaCert,
                    session.syncFingerprint,
                )
                applyMultiSyncSnapshot(snapshot)
                val pull = outcome["pull"] as? JsonObject
                val push = outcome["push"] as? JsonObject
                val applied = pull?.get("applied")?.jsonPrimitive?.intOrNull ?: 0
                val conflicts = (pull?.get("conflicts") as? JsonArray)?.size ?: 0
                val accepted = push?.get("accepted")?.jsonPrimitive?.intOrNull ?: 0
                val status = refreshMultiSyncLocked(
                    session.syncTarget,
                    session.syncToken,
                    session.syncCaCert,
                    session.syncFingerprint,
                )
                _state.update {
                    val withStatus = if (status != null) it.withMultiSyncStatus(status) else it
                    withStatus.copy(
                        multiSyncBusy = false,
                        multiSyncMessage = "Synced: pulled $applied, pushed $accepted" +
                            if (conflicts > 0) " · $conflicts conflict${if (conflicts == 1) "" else "s"}" else "",
                    )
                }
            } catch (error: Exception) {
                _state.update {
                    it.copy(multiSyncBusy = false, multiSyncMessage = friendly(error))
                }
            }
        }
    }

    suspend fun compactMultiSyncLog() {
        if (!session.local) return
        mutex.withLock {
            _state.update { it.copy(multiSyncBusy = true, multiSyncMessage = null) }
            try {
                val outcome = localApi.syncCompact()
                val removed = outcome["removed"]?.jsonPrimitive?.intOrNull ?: 0
                val status = localApi.localSyncStatusNow()
                _state.update {
                    it.withMultiSyncStatus(status).copy(
                        multiSyncBusy = false,
                        multiSyncMessage = if (removed == 0) {
                            "Nothing to compact locally"
                        } else {
                            "Compacted $removed local sync operation${if (removed == 1) "" else "s"}"
                        },
                    )
                }
            } catch (error: Exception) {
                _state.update {
                    it.copy(multiSyncBusy = false, multiSyncMessage = friendly(error))
                }
            }
        }
    }

    suspend fun compactMultiSyncStore(target: String, token: String, caCert: String, fingerprint: String) {
        if (!session.local) return
        saveMultiSyncConfig(target, token, caCert, fingerprint)
        mutex.withLock {
            _state.update { it.copy(multiSyncBusy = true, multiSyncMessage = null) }
            try {
                val (outcome, snapshot) = localApi.syncCompactStore(
                    session.syncTarget,
                    session.syncToken,
                    session.syncCaCert,
                    session.syncFingerprint,
                )
                applyMultiSyncSnapshot(snapshot)
                val ops = outcome["compacted_ops"]?.jsonPrimitive?.intOrNull ?: 0
                val order = outcome["snapshot_order"]?.jsonPrimitive?.longOrNull ?: 0L
                val status = refreshMultiSyncLocked(
                    session.syncTarget,
                    session.syncToken,
                    session.syncCaCert,
                    session.syncFingerprint,
                )
                _state.update {
                    val withStatus = if (status != null) it.withMultiSyncStatus(status) else it
                    withStatus.copy(
                        multiSyncBusy = false,
                        multiSyncMessage = "Compacted $ops store operation${if (ops == 1) "" else "s"} → snapshot at order $order",
                    )
                }
            } catch (error: Exception) {
                _state.update {
                    it.copy(multiSyncBusy = false, multiSyncMessage = friendly(error))
                }
            }
        }
    }

    suspend fun sync() {
        if (!session.paired) return
        mutex.withLock {
            if (!session.local) return
            _state.update { it.copy(syncing = true) }
            try {
                flushLocalLocked()
                if (!session.macPaired) {
                    _state.update {
                        it.copy(
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            macPaired = false,
                            lastSyncAt = System.currentTimeMillis(),
                        )
                    }
                    return
                }
                if (macSyncPaused()) {
                    // Locked items stay only in this phone's encrypted vault;
                    // pause Mac sync instead of pushing or pulling around them.
                    _state.update {
                        it.copy(syncing = false, online = true, offlineSince = null)
                    }
                    return
                }
                if (session.macChoicePending) {
                    if (_state.value.syncChoice != null) {
                        // The choice dialog already holds the latest counts;
                        // avoid refetching the whole library every 20 seconds.
                        _state.update {
                            it.copy(syncing = false, online = true, offlineSince = null)
                        }
                        return
                    }
                    ensureSyncChoiceLocked()
                    return
                }
                syncMacLocked()
            } catch (error: Exception) {
                _state.update {
                    it.copy(syncing = false, error = friendly(error))
                }
            }
        }
    }

    /// Applies queued phone operations to the local Rust core and refreshes
    /// the UI snapshot from it. Never touches the network.
    private suspend fun flushLocalLocked() {
        val batch = outbox.toList()
        if (batch.isEmpty()) return
        val current = _state.value.snapshot ?: localApi.snapshot()
        val response = localApi.ops(batch, current.revision)
        outbox.removeAll(batch.toSet())
        files.saveOutbox(outbox)
        val failedIds = response.results.filter { !it.ok }.map { it.id }.toSet()
        if (failedIds.isNotEmpty()) {
            macOutbox.removeAll { it.id in failedIds }
            files.saveMacOutbox(macOutbox)
        }
        val failure = response.results.firstOrNull { !it.ok && it.error != null }?.error
        val snapshot = localApi.snapshot()
        persist(snapshot)
        _state.update {
            it.copy(
                snapshot = snapshot,
                pending = outbox.mapNotNull { op -> op.taskId }.toSet(),
                pendingCount = outbox.size,
                canUndo = snapshot.history?.canUndo == true,
                canRedo = snapshot.history?.canRedo == true,
                undoLabel = snapshot.history?.undoLabel,
                redoLabel = snapshot.history?.redoLabel,
                error = failure ?: it.error,
            )
        }
    }

    /// First sync after pairing: adopt an empty side automatically, skip the
    /// prompt when both already match, and otherwise ask the user.
    private suspend fun ensureSyncChoiceLocked() {
        val base = session.macBaseUrl ?: return
        if (macSyncPaused()) {
            _state.update {
                it.copy(syncing = false, online = true, offlineSince = null)
            }
            return
        }
        try {
            val localDb = localApi.dbJson()
            val remote = onMac { address, token -> api.snapshotPayload(address, token) }
            when {
                localDb == remote.db -> {
                    lastMacRevision = remote.revision
                    session.macRevision = lastMacRevision
                    session.macChoicePending = false
                    _state.update {
                        it.copy(
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            lastSyncAt = System.currentTimeMillis(),
                            server = session.macBaseUrl ?: base,
                            macPaired = true,
                            syncChoice = null,
                            error = null,
                        )
                    }
                }
                localDb.isEmptyLibrary() -> {
                    val replaced = localApi.replace(remote.db)
                    persist(replaced)
                    lastMacRevision = remote.revision
                    session.macRevision = lastMacRevision
                    session.macChoicePending = false
                    _state.update {
                        it.copy(
                            snapshot = replaced,
                            canUndo = replaced.history?.canUndo == true,
                            canRedo = replaced.history?.canRedo == true,
                            undoLabel = replaced.history?.undoLabel,
                            redoLabel = replaced.history?.redoLabel,
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            lastSyncAt = System.currentTimeMillis(),
                            server = session.macBaseUrl ?: base,
                            macPaired = true,
                            syncChoice = null,
                            error = null,
                        )
                    }
                }
                remote.db.isEmptyLibrary() -> {
                    val pushed = onMac { address, token ->
                        api.syncLibrary(address, token, localDb, mode = "replace")
                    }
                    lastMacRevision = pushed.revision
                    session.macRevision = lastMacRevision
                    session.macChoicePending = false
                    _state.update {
                        it.copy(
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            lastSyncAt = System.currentTimeMillis(),
                            server = session.macBaseUrl ?: base,
                            macPaired = true,
                            syncChoice = null,
                            error = null,
                        )
                    }
                }
                else -> {
                    _state.update {
                        it.copy(
                            syncChoice = SyncChoice(localDb.countItems(), remote.db.countItems()),
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            server = session.macBaseUrl ?: base,
                            macPaired = true,
                            error = null,
                        )
                    }
                }
            }
        } catch (error: Exception) {
            applySyncError(error)
        }
    }

    suspend fun resolveSyncChoice(action: SyncChoiceAction) {
        mutex.withLock {
            if (!session.macPaired) return
            val base = session.macBaseUrl ?: return
            _state.update { it.copy(syncing = true, error = null) }
            try {
                if (macSyncPaused()) {
                    _state.update {
                        it.copy(
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            syncChoice = null,
                        )
                    }
                    return
                }
                flushLocalLocked()
                val localDb = localApi.dbJson()
                when (action) {
                    SyncChoiceAction.Merge -> {
                        val payload = onMac { address, token ->
                            api.syncLibrary(address, token, localDb, mode = "merge")
                        }
                        val replaced = localApi.replace(payload.db)
                        persist(replaced)
                        lastMacRevision = payload.revision
                        session.macRevision = lastMacRevision
                        session.macChoicePending = false
                        session.macFullPush = false
                        macOutbox.clear()
                        files.saveMacOutbox(macOutbox)
                        _state.update {
                            it.copy(
                                snapshot = replaced,
                                canUndo = replaced.history?.canUndo == true,
                                canRedo = replaced.history?.canRedo == true,
                                undoLabel = replaced.history?.undoLabel,
                                redoLabel = replaced.history?.redoLabel,
                                syncChoice = null,
                                syncing = false,
                                online = true,
                                offlineSince = null,
                                lastSyncAt = System.currentTimeMillis(),
                                server = session.macBaseUrl ?: base,
                                macPaired = true,
                                error = null,
                            )
                        }
                    }
                    SyncChoiceAction.UseMac -> {
                        val payload = onMac { address, token ->
                            api.snapshotPayload(address, token)
                        }
                        val replaced = localApi.replace(payload.db)
                        persist(replaced)
                        lastMacRevision = payload.revision
                        session.macRevision = lastMacRevision
                        session.macChoicePending = false
                        session.macFullPush = false
                        macOutbox.clear()
                        files.saveMacOutbox(macOutbox)
                        _state.update {
                            it.copy(
                                snapshot = replaced,
                                canUndo = replaced.history?.canUndo == true,
                                canRedo = replaced.history?.canRedo == true,
                                undoLabel = replaced.history?.undoLabel,
                                redoLabel = replaced.history?.redoLabel,
                                syncChoice = null,
                                syncing = false,
                                online = true,
                                offlineSince = null,
                                lastSyncAt = System.currentTimeMillis(),
                                server = session.macBaseUrl ?: base,
                                macPaired = true,
                                error = null,
                            )
                        }
                    }
                    SyncChoiceAction.UsePhone -> {
                        val remote = onMac { address, token ->
                            api.snapshotPayload(address, token)
                        }
                        val payload = onMac { address, token ->
                            api.syncLibrary(
                                address,
                                token,
                                localDb,
                                mode = "replace",
                                baseRevision = remote.revision,
                            )
                        }
                        lastMacRevision = payload.revision
                        session.macRevision = lastMacRevision
                        session.macChoicePending = false
                        session.macFullPush = false
                        macOutbox.clear()
                        files.saveMacOutbox(macOutbox)
                        _state.update {
                            it.copy(
                                syncChoice = null,
                                syncing = false,
                                online = true,
                                offlineSince = null,
                                lastSyncAt = System.currentTimeMillis(),
                                server = session.macBaseUrl ?: base,
                                macPaired = true,
                                error = null,
                            )
                        }
                    }
                }
            } catch (error: Exception) {
                applySyncError(error)
            }
        }
    }

    private suspend fun syncMacLocked() {
        val base = session.macBaseUrl ?: return
        try {
            if (session.macFullPush) {
                val localDb = localApi.dbJson()
                val payload = onMac { address, token ->
                    api.syncLibrary(
                        address,
                        token,
                        localDb,
                        mode = "replace",
                        baseRevision = lastMacRevision.takeIf { it > 0 },
                    )
                }
                lastMacRevision = payload.revision
                session.macRevision = lastMacRevision
                session.macFullPush = false
                macOutbox.clear()
                files.saveMacOutbox(macOutbox)
                _state.update {
                    it.copy(
                        syncing = false,
                        online = true,
                        offlineSince = null,
                        lastSyncAt = System.currentTimeMillis(),
                        server = session.macBaseUrl ?: base,
                        macPaired = true,
                        error = null,
                    )
                }
                return
            }
            if (macOutbox.isNotEmpty()) {
                var failure: String? = null
                var replacedSnapshot: Snapshot? = null
                while (macOutbox.isNotEmpty()) {
                    val batch = chunkPendingOps(macOutbox.toList()).first()
                    val payload = onMac { address, token ->
                        api.sendOps(address, token, batch, baseRevision = lastMacRevision)
                    }
                    macOutbox.removeAll(batch.toSet())
                    files.saveMacOutbox(macOutbox)
                    failure = payload.results.firstOrNull { !it.ok && it.error != null }?.error
                        ?: failure
                    lastMacRevision = payload.revision
                    session.macRevision = lastMacRevision
                    if (payload.stale && payload.db != null) {
                        val replaced = localApi.replace(payload.db)
                        persist(replaced)
                        replacedSnapshot = replaced
                    }
                }
                _state.update {
                    val snapshot = replacedSnapshot ?: it.snapshot
                    it.copy(
                        snapshot = snapshot,
                        canUndo = snapshot?.history?.canUndo == true,
                        canRedo = snapshot?.history?.canRedo == true,
                        undoLabel = snapshot?.history?.undoLabel,
                        redoLabel = snapshot?.history?.redoLabel,
                        syncing = false,
                        online = true,
                        offlineSince = null,
                        lastSyncAt = System.currentTimeMillis(),
                        server = session.macBaseUrl ?: base,
                        macPaired = true,
                        error = failure ?: it.error,
                    )
                }
                return
            }
            // Nothing queued: pull the Mac snapshot when its revision moved.
            val payload = onMac { address, token ->
                api.snapshotPayload(address, token)
            }
            if (lastMacRevision == 0L || payload.revision != lastMacRevision) {
                val replaced = localApi.replace(payload.db)
                persist(replaced)
                _state.update {
                    it.copy(
                        snapshot = replaced,
                        canUndo = replaced.history?.canUndo == true,
                        canRedo = replaced.history?.canRedo == true,
                        undoLabel = replaced.history?.undoLabel,
                        redoLabel = replaced.history?.redoLabel,
                    )
                }
            }
            lastMacRevision = payload.revision
            session.macRevision = lastMacRevision
            _state.update {
                it.copy(
                    syncing = false,
                    online = true,
                    offlineSince = null,
                    lastSyncAt = System.currentTimeMillis(),
                    server = session.macBaseUrl ?: base,
                    macPaired = true,
                )
            }
        } catch (error: Exception) {
            if (error is ApiException && error.code == 409 && session.macFullPush) {
                // The Mac moved on before this whole-library push. Take the Mac
                // copy so both sides agree, and tell the user why.
                session.macFullPush = false
                macOutbox.clear()
                files.saveMacOutbox(macOutbox)
                try {
                    val payload = onMac { address, token ->
                        api.snapshotPayload(address, token)
                    }
                    val replaced = localApi.replace(payload.db)
                    persist(replaced)
                    lastMacRevision = payload.revision
                    session.macRevision = lastMacRevision
                    _state.update {
                        it.copy(
                            snapshot = replaced,
                            canUndo = replaced.history?.canUndo == true,
                            canRedo = replaced.history?.canRedo == true,
                            undoLabel = replaced.history?.undoLabel,
                            redoLabel = replaced.history?.redoLabel,
                            syncing = false,
                            online = true,
                            offlineSince = null,
                            lastSyncAt = System.currentTimeMillis(),
                            server = session.macBaseUrl ?: base,
                            macPaired = true,
                            error = "The Mac library changed before this change could sync. The newer Mac copy is now on this phone.",
                        )
                    }
                } catch (inner: Exception) {
                    applySyncError(inner)
                }
            } else {
                applySyncError(error)
            }
        }
    }

    suspend fun capture(text: String, project: String? = null, notes: String = ""): TaskDto? {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return null
        val id = Ulid.next()
        val title = displayTitle(trimmed)
        val cleanNotes = notes.trim()
        val now = java.time.Instant.now().toString()
        val task = TaskDto(
            id = id,
            title = title,
            notes = cleanNotes,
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
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                text = trimmed,
                notes = cleanNotes.takeIf { it.isNotEmpty() },
                taskId = id,
                projectId = project,
                label = title,
            ),
            id,
        )
        sync()
        return _state.value.snapshot?.db?.tasks?.get(id) ?: task
    }

    /// Creates a task with an exact title and attachments, no quick-entry
    /// parsing, so a shared file name or page title keeps every character.
    suspend fun captureShared(
        title: String,
        attachments: List<String> = emptyList(),
        notes: String = "",
    ): TaskDto? {
        val clean = title.trim().ifEmpty { "Shared item" }
        val cleanNotes = notes.trim()
        val id = Ulid.next()
        val now = java.time.Instant.now().toString()
        val task = TaskDto(
            id = id,
            title = clean,
            notes = cleanNotes,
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
                taskId = id,
                command = addTaskCommand(clean, attachments, cleanNotes, id),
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

    /// Append several uploaded paths to a task with one update and sync.
    suspend fun addAttachments(taskId: String, paths: List<String>) {
        val snapshot = _state.value.snapshot ?: return
        val task = snapshot.db.tasks[taskId] ?: return
        val fresh = paths.filter { it !in task.attachments }
        if (fresh.isEmpty()) return
        updateAttachments(taskId, task.attachments + fresh)
    }

    /// Saves a shared file on this phone (or uploads it to the Mac when one
    /// is paired) and returns the attachment path for the new task.
    suspend fun uploadSharedFile(uri: Uri): String? {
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
            if (session.macPaired) {
                onMac { base, token -> api.uploadFile(base, token, name, bytes) }
            } else {
                localApi.saveAttachment(name, bytes)
            }
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            null
        }
    }

    /// Tell the Mac that this reminder was dismissed so its window can close.
    suspend fun dismissReminder(taskId: String) {
        runCatching {
            onMac { base, token -> api.dismissReminder(base, token, taskId) }
        }
    }

    /// Reminder ids dismissed by the Mac (or this phone) in the last few
    /// minutes. Used by the full-screen reminder to stand down.
    suspend fun dismissedReminders(): Set<String> {
        return runCatching {
            onMac { base, token ->
                api.reminderDismissals(base, token).dismissals.map { it.taskId }
            }.toSet()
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
        val selected = taskIds.filter { db.tasks[it] != null }
        if (selected.isEmpty()) return false
        val rank = db.manualRank()
        val ids = selected.sortedBy { rank[it] ?: Int.MAX_VALUE }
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
            val selectedSet = ids.toSet()
            val blocker = ids.firstNotNullOfOrNull { id ->
                db.sequenceBlocker(id)?.takeIf { it.id !in selectedSet }
            }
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
        val roots = taskIds.filter { db.tasks[it] != null }
        val removedIds = roots.flatMap { db.taskSubtreeIds(it) }.toSet()
        val removed = removedIds.mapNotNull { db.tasks[it] }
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
        val subtree = tasks.flatMap { db.taskSubtreeIds(it.id) }.toSet()
        val untrashed = db.tasks.mapValues { (id, task) ->
            if (id in subtree && task.trashedAt != null) task.copy(trashedAt = null) else task
        }
        val roots = tasks
            .filter { it.project == null && it.parent == null }
            .map { it.id }
        val updated = snapshot.copy(
            db = db.copy(
                tasks = untrashed + restored,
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
            .flatMap { db.taskSubtreeIds(it) }
            .distinct()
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
            heading = edit.heading,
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
            alerts = edit.alerts,
            removedNotifications = edit.removedNotifications,
            customNotifications = edit.customNotifications,
            contact = edit.contact,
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
            if (edit.fullscreenReminder != task.fullscreenReminder) {
                put("fullscreen_reminder", edit.fullscreenReminder)
            }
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
            if (edit.alerts != task.alerts) put("alerts", alertsJson(edit.alerts))
            if (edit.removedNotifications != task.removedNotifications) {
                put("removed_notifications", stringsJson(edit.removedNotifications))
            }
            if (edit.customNotifications != task.customNotifications) {
                put("custom_notifications", stampsJson(edit.customNotifications))
            }
            put(
                "contact",
                edit.contact?.takeIf { it.phone.isNotBlank() }?.let { contact ->
                    buildJsonObject {
                        put("name", contact.name)
                        put("phone", contact.phone)
                    }
                } ?: JsonNull,
            )
        }
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateCommand(task.id, patch),
                label = edit.title,
            ),
        )
        if (edit.heading != task.heading || edit.project != task.project) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = setTaskHeadingCommand(task.id, edit.heading),
                    label = "Move “${edit.title}” to a heading",
                ),
            )
        }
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
        val original = task.due
        val hadTime = original?.hasTime == true
        val time = if (hadTime) {
            original?.local()?.toLocalTime() ?: java.time.LocalTime.MIDNIGHT
        } else {
            java.time.LocalTime.MIDNIGHT
        }
        val stamp = if (original == null || original.isFloating) {
            StampDto.floating(date, time, hadTime)
        } else {
            StampDto.fixed(date, time, hadTime)
        }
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

    /// Move one or more tasks to Inbox/a project and optionally a project
    /// heading in one command. Used by the selection Move sheet.
    suspend fun moveTasks(
        taskIds: List<String>,
        placement: JsonObject,
        headingId: String? = null,
    ) {
        if (taskIds.isEmpty()) return
        val title = if (taskIds.size == 1) {
            _state.value.snapshot?.db?.tasks?.get(taskIds.first())?.title.orEmpty()
        } else {
            "${taskIds.size} tasks"
        }
        val command = if (headingId != null) {
            moveTasksToHeadingCommand(taskIds, placement, headingId)
        } else {
            moveTasksToHeadingCommand(taskIds, placement, null)
        }
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = command,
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
            if (updated.currentLocationName != current.currentLocationName) {
                put(
                    "current_location_name",
                    updated.currentLocationName?.let { JsonPrimitive(it) } ?: JsonNull,
                )
            }
            if (updated.homeTag != current.homeTag) {
                put("home_tag", updated.homeTag?.let { JsonPrimitive(it) } ?: JsonNull)
            }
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
            if (updated.defaultDeferNotification != current.defaultDeferNotification) {
                put("default_defer_notification", updated.defaultDeferNotification)
            }
            if (updated.defaultPlannedNotification != current.defaultPlannedNotification) {
                put("default_planned_notification", updated.defaultPlannedNotification)
            }
            if (updated.defaultLatestStartNotification != current.defaultLatestStartNotification) {
                put("default_latest_start_notification", updated.defaultLatestStartNotification)
            }
            if (updated.defaultDueNotification != current.defaultDueNotification) {
                put("default_due_notification", updated.defaultDueNotification)
            }
            if (updated.defaultCustomNotificationTime != current.defaultCustomNotificationTime) {
                put(
                    "default_custom_notification_time",
                    updated.defaultCustomNotificationTime?.let { JsonPrimitive(it) } ?: JsonNull,
                )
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
                        put("show_reports", sidebar.showReports)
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

    suspend fun setHomeTag(tagId: String?) {
        val snapshot = _state.value.snapshot ?: return
        val current = snapshot.db.settings
        if (current.homeTag == tagId) return
        val updated = current.copy(homeTag = tagId)
        val patch = buildJsonObject {
            put("home_tag", tagId?.let { JsonPrimitive(it) } ?: JsonNull)
        }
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
        val roots = db.tasks.filterValues { it.repeatSeries == series || it.id == task.id }.keys
        val removed = roots.flatMap { db.taskSubtreeIds(it) }.toSet()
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

    suspend fun createHeading(projectId: String, title: String) {
        val trimmed = title.trim()
        if (trimmed.isEmpty()) return
        send(createHeadingCommand(projectId, trimmed), "Add heading “$trimmed”")
    }

    suspend fun renameHeading(projectId: String, headingId: String, title: String) {
        val trimmed = title.trim()
        if (trimmed.isEmpty()) return
        send(renameHeadingCommand(projectId, headingId, trimmed), "Rename heading “$trimmed”")
    }

    suspend fun deleteHeading(projectId: String, headingId: String) {
        send(deleteHeadingCommand(projectId, headingId), "Delete heading")
    }

    suspend fun moveHeading(projectId: String, headingId: String, before: String?) {
        send(moveHeadingCommand(projectId, headingId, before), "Reorder heading")
    }

    suspend fun setTaskHeading(taskId: String, heading: String?) {
        send(setTaskHeadingCommand(taskId, heading), "Move task to heading")
    }

    /// Create a vault from Settings before any item is locked. The session
    /// starts unlocked so the first Lock action is immediate.
    suspend fun prepareVaultSetup(passphrase: String): VaultResult = mutex.withLock {
        if (!session.local) return@withLock VaultResult(false, error = "This phone library is not active.")
        try {
            flushLocalLocked()
            VaultResult(true, recoveryKey = localApi.prepareVault(passphrase))
        } catch (error: Exception) {
            VaultResult(false, error = friendly(error))
        }
    }

    suspend fun commitVaultSetup(): String? = applyVaultChange { localApi.commitVault() }

    suspend fun cancelVaultSetup() {
        mutex.withLock { runCatching { localApi.cancelVault() } }
    }

    /// Start locking a folder or project for the first time. Returns the
    /// one-time recovery key; the lock is only persisted by commitVaultLock.
    suspend fun prepareVaultLock(
        kind: String,
        id: String,
        passphrase: String,
        showNames: Boolean = false,
    ): VaultResult = mutex.withLock {
        if (!session.local) return@withLock VaultResult(false, error = "This phone library is not active.")
        try {
            flushLocalLocked()
            VaultResult(true, recoveryKey = localApi.prepareLock(kind, id, passphrase, showNames))
        } catch (error: Exception) {
            VaultResult(false, error = friendly(error))
        }
    }

    suspend fun commitVaultLock(): String? = applyVaultChange { localApi.commitLock() }

    suspend fun cancelVaultLock() {
        mutex.withLock { runCatching { localApi.cancelLock() } }
    }

    suspend fun lockVaultItem(
        kind: String,
        id: String,
        passphrase: String?,
        showNames: Boolean = false,
    ): String? = applyVaultChange { localApi.lockItem(kind, id, passphrase, showNames) }

    suspend fun unlockVault(passphrase: String): String? =
        applyVaultChange { localApi.unlock(passphrase) }

    suspend fun unlockVaultRecovery(code: String): String? =
        applyVaultChange { localApi.unlockRecovery(code) }

    suspend fun unlockVaultWithKey(key: String): String? =
        applyVaultChange { localApi.unlockWithKey(key) }

    /// The active vault key while this session is unlocked, for wrapping with
    /// the Android Keystore biometric key. Never persisted in plain text.
    suspend fun vaultKeyForBiometric(): String? = mutex.withLock {
        runCatching { localApi.vaultKey() }.getOrNull()
    }

    suspend fun lockVaultNow(): String? = applyVaultChange { localApi.lockNow() }

    suspend fun removeVaultLock(): String? {
        val hadLocked = _state.value.snapshot?.vault?.locked?.isNotEmpty() == true
        val error = applyVaultChange { localApi.removeLock() }
        if (error == null && hadLocked && session.macPaired) {
            // The formerly locked records are back in the clear library and
            // must be pushed to the Mac, not replaced by an older Mac pull.
            session.macFullPush = true
            sync()
        }
        return error
    }

    private suspend fun applyVaultChange(change: suspend () -> Snapshot): String? =
        mutex.withLock {
            if (!session.local) return@withLock "This phone library is not active."
            try {
                flushLocalLocked()
                val snapshot = change()
                persist(snapshot)
                _state.update {
                    it.copy(
                        snapshot = snapshot,
                        syncing = false,
                        error = null,
                        canUndo = snapshot.history?.canUndo == true,
                        canRedo = snapshot.history?.canRedo == true,
                        undoLabel = snapshot.history?.undoLabel,
                        redoLabel = snapshot.history?.redoLabel,
                    )
                }
                null
            } catch (error: Exception) {
                friendly(error)
            }
        }

    /// Move old archived projects and completed tasks to Trash according to
    /// the per-device cleanup rules. Returns how many items were moved.
    suspend fun runArchiveCleanup(projectDays: Int?, taskDays: Int?): Int {
        if (projectDays == null && taskDays == null) return 0
        val plan = try {
            localApi.cleanupPlan(projectDays, taskDays)
        } catch (error: Exception) {
            _state.update { it.copy(error = friendly(error)) }
            return 0
        }
        var moved = 0
        if (plan.tasks.isNotEmpty()) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = deleteCommand(plan.tasks),
                    label = "Clean up completed tasks",
                ),
            )
            moved += plan.tasks.size
        }
        if (plan.projects.isNotEmpty()) {
            enqueue(
                PendingOp(
                    id = "op_${UUID.randomUUID()}",
                    command = deleteContainersCommand(plan.projects),
                    label = "Clean up archived projects",
                ),
            )
            moved += plan.projects.size
        }
        if (moved > 0) sync()
        return moved
    }

    /// Run the cleanup rules at most once per calendar day. Called at launch
    /// and while the app stays open across midnight.
    suspend fun runScheduledCleanup(projectDays: Int?, taskDays: Int?): Int {
        if (projectDays == null && taskDays == null) return 0
        val prefs = appContext.getSharedPreferences("flowlist.prefs", Context.MODE_PRIVATE)
        val today = java.time.LocalDate.now().toString()
        if (prefs.getString("cleanup_last_day", null) == today) return 0
        val moved = runArchiveCleanup(projectDays, taskDays)
        prefs.edit().putString("cleanup_last_day", today).apply()
        return moved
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

    /// Move a project's next review to a chosen date. One undoable command.
    suspend fun rescheduleReview(project: ProjectDto, date: java.time.LocalDate) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val updated = snapshot.copy(
            db = db.copy(
                projects = db.projects + (project.id to project.copy(nextReview = date.toString())),
            ),
        )
        _state.update { it.copy(snapshot = updated) }
        persist(updated)
        enqueue(
            PendingOp(
                id = "op_${UUID.randomUUID()}",
                command = updateProjectCommand(
                    project.id,
                    buildJsonObject { put("next_review", date.toString()) },
                ),
                label = "Reschedule review of “${project.name}”",
            ),
        )
        sync()
    }

    suspend fun purge(taskId: String) {
        val snapshot = _state.value.snapshot ?: return
        val db = snapshot.db
        val ids = db.taskSubtreeIds(taskId)
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - ids))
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
        val ids = db.taskSubtreeIds(taskId)
        val updated = snapshot.copy(db = db.copy(tasks = db.tasks - ids))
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
        val subtree = db.taskSubtreeIds(task.id)
        val tasks = db.tasks.mapValues { (id, existing) ->
            when {
                id == task.id -> task.copy(trashedAt = null)
                id in subtree && existing.trashedAt != null -> existing.copy(trashedAt = null)
                else -> existing
            }
        } + (task.id to task.copy(trashedAt = null))
        val updated = snapshot.copy(
            db = db.copy(
                tasks = tasks,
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
            val path = if (session.macPaired) {
                onMac { base, token -> api.uploadFile(base, token, name, bytes) }
            } else {
                localApi.saveAttachment(name, bytes)
            }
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
        if (path.startsWith("/") && File(path).exists()) {
            if (path !in savedPaths) {
                savedPaths.add(path)
                persistSaved()
            }
            return true
        }
        return try {
            val file = savedFile(path)
            if (!file.exists()) {
                val bytes = onMac { base, token -> api.downloadFile(base, token, path) }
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
        val snapshot = _state.value.snapshot
        val stillReferenced = snapshot?.db?.let { db ->
            db.tasks.values.any { path in it.attachments } ||
                db.projects.values.any { path in it.attachments }
        } == true
        if (stillReferenced) return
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

    private fun cachedFile(directory: File, path: String): File {
        val digest = java.security.MessageDigest.getInstance("SHA-256")
            .digest(path.toByteArray())
            .joinToString("") { "%02x".format(it) }
        val extension = path.substringAfterLast('/', "")
            .substringAfterLast('.', "")
            .take(10)
            .lowercase()
            .filter { it.isLetterOrDigit() }
        val name = if (extension.isBlank()) digest else "$digest.$extension"
        return File(directory, name)
    }

    private fun writeCache(file: File, bytes: ByteArray) {
        file.parentFile?.mkdirs()
        val temp = File(file.parentFile, "${file.name}.part")
        temp.writeBytes(bytes)
        if (!temp.renameTo(file)) {
            file.writeBytes(bytes)
            temp.delete()
        }
    }

    /// A local file for an attachment: the saved copy when present, otherwise
    /// a cache download from the Mac.
    suspend fun attachmentFile(path: String): File? {
        if (canPreviewAttachment(path).not()) return null
        if (path.startsWith("/")) {
            val local = File(path)
            if (local.exists()) return local
        }
        val saved = savedFile(path).takeIf { path in savedPaths && it.exists() }
        if (saved != null) return saved
        val directory = File(appContext.cacheDir, "previews").apply { mkdirs() }
        val file = cachedFile(directory, path)
        if (file.exists()) return file
        return try {
            val bytes = onMac { base, token -> api.downloadFile(base, token, path) }
            writeCache(file, bytes)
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
        return try {
            val direct = if (path.startsWith("/")) File(path).takeIf { it.exists() } else null
            val saved = savedFile(path).takeIf { path in savedPaths && it.exists() }
            val file = direct ?: saved ?: run {
                val bytes = onMac { base, token -> api.downloadFile(base, token, path) }
                val dir = File(appContext.cacheDir, "attachments").apply { mkdirs() }
                val target = cachedFile(dir, path)
                writeCache(target, bytes)
                target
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
        alerts: List<TaskAlertDto> = emptyList(),
        removedNotifications: Set<String> = emptySet(),
        customNotifications: List<StampDto> = emptyList(),
        archived: Boolean = false,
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
                alerts,
                removedNotifications,
                customNotifications,
                archived,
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
        archived: Boolean = project.isArchived,
        due: StampDto? = project.due,
        defer: StampDto? = project.defer,
        planned: StampDto? = project.planned,
        tags: Set<String> = project.tags.toSet(),
        attachments: List<String> = project.attachments,
        alerts: List<TaskAlertDto> = project.alerts,
        removedNotifications: Set<String> = project.removedNotifications,
        customNotifications: List<StampDto> = project.customNotifications,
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
            if (archived != project.isArchived) put("archived", archived)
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
            if (alerts != project.alerts) put("alerts", alertsJson(alerts))
            if (removedNotifications != project.removedNotifications) {
                put("removed_notifications", stringsJson(removedNotifications))
            }
            if (customNotifications != project.customNotifications) {
                put("custom_notifications", stampsJson(customNotifications))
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

    suspend fun createBoard(
        name: String,
        description: String,
        filter: JsonElement,
        columns: List<BoardColumnDto>? = null,
        swimlaneBy: String? = null,
        cardFields: List<String> = listOf("project", "tags", "due", "priority"),
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        val defaults = columns ?: listOf(
            BoardColumnDto(id = Ulid.next(), name = "Backlog"),
            BoardColumnDto(id = Ulid.next(), name = "Doing"),
            BoardColumnDto(id = Ulid.next(), name = "Done", kind = "done"),
        )
        send(
            createBoardCommand(trimmed, description.trim(), filter, defaults, swimlaneBy, cardFields),
            "New board “$trimmed”",
        )
    }

    suspend fun updateBoard(
        board: BoardDto,
        name: String,
        description: String,
        filter: JsonElement,
        swimlaneBy: String? = null,
        cardFields: List<String> = listOf("project", "tags", "due", "priority"),
    ) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        send(
            updateBoardCommand(board.id, trimmed, description.trim(), filter, swimlaneBy, cardFields),
            "Edit board “$trimmed”",
        )
    }

    suspend fun deleteBoard(board: BoardDto) {
        send(deleteBoardCommand(board.id), "Delete board “${board.name}”")
    }

    suspend fun addBoardColumn(boardId: String, column: BoardColumnDto) {
        val trimmed = column.name.trim()
        if (trimmed.isEmpty()) return
        val saved = column.copy(id = column.id.ifBlank { Ulid.next() }, name = trimmed)
        send(addBoardColumnCommand(boardId, saved), "Add column “$trimmed”")
    }

    suspend fun updateBoardColumn(boardId: String, column: BoardColumnDto) {
        val trimmed = column.name.trim()
        if (trimmed.isEmpty()) return
        send(
            updateBoardColumnCommand(boardId, column.id, column.copy(name = trimmed)),
            "Edit column “$trimmed”",
        )
    }

    suspend fun removeBoardColumn(boardId: String, column: BoardColumnDto, moveTo: String? = null) {
        send(
            removeBoardColumnCommand(boardId, column.id, moveTo),
            "Remove column “${column.name}”",
        )
    }

    suspend fun moveCard(
        board: BoardDto,
        task: TaskView,
        column: BoardColumnDto,
        position: JsonElement = JsonPrimitive("bottom"),
        force: Boolean = false,
    ) {
        send(
            moveCardCommand(board.id, task.id, column.id, position, force),
            "Move “${task.title}” to “${column.name}”",
        )
    }

    suspend fun addTasksToBoard(
        board: BoardDto,
        tasks: List<TaskView>,
        column: BoardColumnDto,
        force: Boolean = false,
    ) {
        if (tasks.isEmpty()) return
        send(
            addTasksToBoardCommand(board.id, tasks.map { it.id }, column.id, force),
            if (tasks.size == 1) {
                "Add “${tasks.first().title}” to “${column.name}”"
            } else {
                "Add ${tasks.size} tasks to “${column.name}”"
            },
        )
    }

    suspend fun addTaskToBoard(board: BoardDto, task: TaskDto, column: BoardColumnDto) {
        val view = _state.value.snapshot?.db?.let { db ->
            db.tasks[task.id]?.let { db.viewOf(it) }
        } ?: return
        addTasksToBoard(board, listOf(view), column)
    }

    suspend fun removeCardFromBoard(board: BoardDto, task: TaskView) {
        send(
            removeCardPlacementCommand(board.id, task.id),
            "Remove “${task.title}” from “${board.name}”",
        )
    }

    suspend fun setCardColor(board: BoardDto, task: TaskView, color: String?) {
        send(
            setCardColorCommand(board.id, task.id, color),
            if (color == null) {
                "Clear card colour on “${board.name}”"
            } else {
                "Colour card on “${board.name}”"
            },
        )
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

    /// Disconnect this phone from the Mac. The phone library stays intact and
    /// keeps working offline; the Mac's own library is untouched.
    suspend fun disconnectMac() {
        val bases = session.macBases
        val token = session.macToken
        mutex.withLock {
            session.clearMac()
            macOutbox.clear()
            files.saveMacOutbox(macOutbox)
            lastMacRevision = 0L
            _state.update {
                it.copy(
                    macPaired = false,
                    server = "",
                    online = true,
                    offlineSince = null,
                    lastSyncAt = null,
                    syncChoice = null,
                    syncing = false,
                    error = null,
                )
            }
        }
        // Revoke on the Mac after the phone has already switched to local-only,
        // so an unreachable server never leaves the screen waiting.
        if (token != null) {
            for (base in bases) {
                try {
                    api.unpair(base, token)
                    break
                } catch (error: Exception) {
                    if (!isConnectivity(error)) break
                }
            }
        }
    }

    suspend fun signOut() = disconnectMac()

    fun clearError() {
        _state.update { it.copy(error = null) }
    }

    private fun enqueue(op: PendingOp, optimisticId: String? = null) {
        outbox.add(op)
        files.saveOutbox(outbox)
        if (session.macPaired && !session.macChoicePending) {
            macOutbox.add(op)
            files.saveMacOutbox(macOutbox)
        }
        _state.update {
            it.copy(
                pending = it.pending + listOfNotNull(optimisticId),
                pendingCount = outbox.size,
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
