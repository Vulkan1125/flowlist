package dev.flowlist.android.data

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/**
 * The Rust core loaded from `libflowlist_core.so`. One call handles a JSON
 * request; the core owns the local library, its validation and undo history.
 */
object NativeCore {
    init {
        System.loadLibrary("flowlist_core")
    }

    external fun call(request: String): String
}

/**
 * The standalone Android library, stored in app-private files. Every mutation
 * goes through the shared Rust Store, the same implementation the desktop app,
 * CLI and MCP server use.
 */
class LocalApi(val root: String) {
    private val json = Json {
        ignoreUnknownKeys = true
        explicitNulls = false
        encodeDefaults = true
    }
    private val attachments = File(root, "attachments").apply { mkdirs() }

    init {
        call(buildJsonObject {
            put("op", "open")
            put("path", root)
        })
    }

    fun snapshotNow(): Snapshot =
        json.decodeFromString(call(buildJsonObject { put("op", "snapshot") }))

    suspend fun snapshot(): Snapshot = withContext(Dispatchers.IO) { snapshotNow() }

    /// The full library database exactly as the Rust core serializes it. Used
    /// when pushing a whole library to the Mac so fields Android does not edit
    /// (alerts, locks, repeat details) survive.
    fun dbJsonNow(): JsonElement {
        val value = json.parseToJsonElement(call(buildJsonObject { put("op", "db") })).jsonObject
        return value["db"] ?: throw ApiException("The local library could not be read.")
    }

    suspend fun dbJson(): JsonElement = withContext(Dispatchers.IO) { dbJsonNow() }

    /// Replace the local library with a Mac snapshot. The undo history restarts
    /// at the synced state.
    fun replaceNow(db: JsonElement): Snapshot = json.decodeFromString(
        call(
            buildJsonObject {
                put("op", "replace")
                put("db", db)
            },
        ),
    )

    suspend fun replace(db: JsonElement): Snapshot = withContext(Dispatchers.IO) { replaceNow(db) }

    suspend fun ops(ops: List<PendingOp>, baseRevision: Long): OpsResponse = withContext(Dispatchers.IO) {
        val request = buildJsonObject {
            put("op", "ops")
            put("base_revision", baseRevision)
            put("snapshot", true)
            put(
                "ops",
                buildJsonArray {
                    ops.forEach { op ->
                        add(
                            buildJsonObject {
                                put("id", op.id)
                                op.text?.let { put("text", it) }
                                op.notes?.let { put("notes", it) }
                                op.taskId?.let { put("task_id", it) }
                                op.projectId?.let { put("project_id", it) }
                                op.command?.let { put("command", it) }
                            },
                        )
                    }
                },
            )
        }
        json.decodeFromString(call(request))
    }

    suspend fun cleanupPlan(projectDays: Int?, taskDays: Int?): CleanupPlanDto =
        withContext(Dispatchers.IO) {
            json.decodeFromString(call(buildJsonObject {
                put("op", "cleanup_plan")
                put("project_days", projectDays?.let { JsonPrimitive(it) } ?: JsonNull)
                put("task_days", taskDays?.let { JsonPrimitive(it) } ?: JsonNull)
            }))
        }

    suspend fun prepareVault(passphrase: String): String = withContext(Dispatchers.IO) {
        val value = json.parseToJsonElement(call(buildJsonObject {
            put("op", "prepare_vault")
            put("passphrase", passphrase)
        })).jsonObject
        value["recovery_key"]?.jsonPrimitive?.contentOrNull
            ?: throw ApiException("The recovery key could not be created.")
    }

    suspend fun commitVault(): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject { put("op", "commit_vault") }))
    }

    suspend fun cancelVault() = withContext(Dispatchers.IO) {
        call(buildJsonObject { put("op", "cancel_vault") })
    }

    suspend fun prepareLock(
        kind: String,
        id: String,
        passphrase: String,
        showNames: Boolean = false,
    ): String = withContext(Dispatchers.IO) {
        val value = json.parseToJsonElement(call(buildJsonObject {
            put("op", "prepare_lock")
            put("kind", kind)
            put("id", id)
            put("passphrase", passphrase)
            put("show_names", showNames)
        })).jsonObject
        value["recovery_key"]?.jsonPrimitive?.contentOrNull
            ?: throw ApiException("The recovery key could not be created.")
    }

    suspend fun commitLock(): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject { put("op", "commit_lock") }))
    }

    suspend fun cancelLock() = withContext(Dispatchers.IO) {
        call(buildJsonObject { put("op", "cancel_lock") })
    }

    suspend fun lockItem(
        kind: String,
        id: String,
        passphrase: String?,
        showNames: Boolean = false,
    ): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject {
            put("op", "lock_item")
            put("kind", kind)
            put("id", id)
            put("passphrase", passphrase?.let { JsonPrimitive(it) } ?: JsonNull)
            put("show_names", showNames)
        }))
    }

    suspend fun unlock(passphrase: String): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject {
            put("op", "unlock")
            put("passphrase", passphrase)
        }))
    }

    suspend fun unlockWithKey(key: String): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject {
            put("op", "unlock_with_key")
            put("key", key)
        }))
    }

    suspend fun vaultKey(): String = withContext(Dispatchers.IO) {
        val value = json.parseToJsonElement(call(buildJsonObject { put("op", "vault_key") })).jsonObject
        value["key"]?.jsonPrimitive?.contentOrNull
            ?: throw ApiException("Unlock the vault first.")
    }

    suspend fun unlockRecovery(recovery: String): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject {
            put("op", "unlock_recovery")
            put("recovery", recovery)
        }))
    }

    suspend fun lockNow(): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject { put("op", "lock_now") }))
    }

    suspend fun removeLock(): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject { put("op", "remove_lock") }))
    }

    suspend fun history(undo: Boolean): HistoryResponse = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject { put("op", if (undo) "undo" else "redo") }))
    }

    private fun callObject(request: JsonObject): JsonObject =
        json.parseToJsonElement(call(request)).jsonObject

    fun localSyncStatusNow(): JsonObject =
        callObject(buildJsonObject { put("op", "sync_status") })

    suspend fun syncInit(): JsonObject = withContext(Dispatchers.IO) {
        callObject(buildJsonObject { put("op", "sync_init") })
    }

    suspend fun syncStatus(
        target: String,
        token: String,
        caCert: String,
        fingerprint: String,
    ): JsonObject = withContext(Dispatchers.IO) {
        callObject(buildJsonObject {
            put("op", "sync_status")
            put("target", target)
            put("token", token)
            put("ca_cert", caCert)
            put("fingerprint", fingerprint)
        })
    }

    suspend fun syncRun(
        target: String,
        token: String,
        caCert: String,
        fingerprint: String,
    ): Pair<JsonObject, Snapshot?> = withContext(Dispatchers.IO) {
        val root = callObject(buildJsonObject {
            put("op", "sync_run")
            put("target", target)
            put("token", token)
            put("ca_cert", caCert)
            put("fingerprint", fingerprint)
        })
        val outcome = root["outcome"]?.jsonObject ?: JsonObject(emptyMap())
        val snapshot = root["snapshot"]?.let { json.decodeFromString<Snapshot>(it.toString()) }
        outcome to snapshot
    }

    suspend fun syncCompact(): JsonObject = withContext(Dispatchers.IO) {
        callObject(buildJsonObject { put("op", "sync_compact") })
    }

    suspend fun syncCompactStore(
        target: String,
        token: String,
        caCert: String,
        fingerprint: String,
    ): Pair<JsonObject, Snapshot?> = withContext(Dispatchers.IO) {
        val root = callObject(buildJsonObject {
            put("op", "sync_compact_store")
            put("target", target)
            put("token", token)
            put("ca_cert", caCert)
            put("fingerprint", fingerprint)
        })
        val outcome = root["outcome"]?.jsonObject ?: JsonObject(emptyMap())
        val snapshot = root["snapshot"]?.let { json.decodeFromString<Snapshot>(it.toString()) }
        outcome to snapshot
    }

    suspend fun saveAttachment(name: String, bytes: ByteArray): String = withContext(Dispatchers.IO) {
        val clean = name.substringAfterLast('/')
            .ifBlank { "attachment" }
            .replace(Regex("""[^A-Za-z0-9._ -]"""), "_")
            .take(80)
            .ifBlank { "attachment" }
        val file = File(attachments, "${java.util.UUID.randomUUID().toString().take(8)}-$clean")
        file.writeBytes(bytes)
        file.absolutePath
    }

    suspend fun readAttachment(path: String): ByteArray = withContext(Dispatchers.IO) {
        val file = File(path)
        if (!file.exists()) throw ApiException("That attachment is not on this phone.")
        file.readBytes()
    }

    suspend fun exportLibrary(format: String = "json"): String = withContext(Dispatchers.IO) {
        val value = json.parseToJsonElement(call(buildJsonObject {
            put("op", "export")
            put("format", format)
        })).jsonObject
        value["data"]?.jsonPrimitive?.contentOrNull
            ?: throw ApiException("The library could not be exported.")
    }

    suspend fun importLibrary(
        text: String,
        format: String = "auto",
        merge: Boolean = false,
    ): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject {
            put("op", "import")
            put("text", text)
            put("format", format)
            put("merge", merge)
        }))
    }

    suspend fun importEmail(bytes: ByteArray): Snapshot = withContext(Dispatchers.IO) {
        json.decodeFromString(call(buildJsonObject {
            put("op", "import")
            put("format", "eml")
            put("bytes_base64", java.util.Base64.getEncoder().encodeToString(bytes))
        }))
    }

    private fun call(request: JsonObject): String = synchronized(this) {
        val raw = NativeCore.call(request.toString())
        val value = runCatching { json.parseToJsonElement(raw).jsonObject }.getOrNull()
            ?: throw ApiException("The local library did not answer.")
        value["error"]?.jsonPrimitive?.contentOrNull?.let { throw ApiException(it) }
        raw
    }

}
