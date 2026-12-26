package dev.flowlist.android.data

import android.content.Context
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File

class SessionStore(context: Context) {
    private val prefs = context.getSharedPreferences("flowlist.session", Context.MODE_PRIVATE)

    /** True when this phone owns its library instead of talking to a Mac. */
    var local: Boolean
        get() = prefs.getBoolean("local", false)
        set(value) {
            prefs.edit().putBoolean("local", value).apply()
        }

    var baseUrl: String?
        get() = prefs.getString("base_url", null)
        set(value) {
            prefs.edit().putString("base_url", value).apply()
        }

    var token: String?
        get() = prefs.getString("token", null)
        set(value) {
            prefs.edit().putString("token", value).apply()
        }

    var deviceName: String?
        get() = prefs.getString("device_name", null)
        set(value) {
            prefs.edit().putString("device_name", value).apply()
        }

    /// A pre-local-first paired install: the phone talked directly to the Mac
    /// and kept only a cache. Migrated once on launch into a local library
    /// plus optional Mac sync.
    val legacyRemote: Boolean
        get() = !local &&
            !token.isNullOrEmpty() &&
            !baseUrl.isNullOrEmpty() &&
            baseUrl != "local"

    /// True once this phone has a library it can use entirely offline.
    val paired: Boolean
        get() = local || legacyRemote

    /// Optional Mac this phone syncs its local library with.
    var macBaseUrl: String?
        get() = prefs.getString("mac_base_url", null)
        set(value) {
            prefs.edit().putString("mac_base_url", value).apply()
        }

    /// Every address the Mac advertised (LAN and Tailscale), with the one
    /// currently working first. Sync fails over between them instead of
    /// dropping whenever the phone changes network.
    val macBases: List<String>
        get() {
            val saved = prefs.getString("mac_base_urls", null)
                ?.split('\n')
                ?.map { it.trim() }
                ?.filter { it.isNotEmpty() }
                .orEmpty()
            return orderedMacBases(macBaseUrl, saved)
        }

    /// Remember which address answered last so the next sync tries it first.
    fun setMacBase(base: String) {
        val list = orderedMacBases(base, macBases)
        prefs.edit()
            .putString("mac_base_url", base)
            .putString("mac_base_urls", list.joinToString("\n"))
            .apply()
    }

    /// Add addresses the Mac reported later (for example Tailscale after the
    /// phone paired over LAN) without changing the active address.
    fun addMacBases(extra: List<String>) {
        val list = orderedMacBases(macBaseUrl, macBases + extra)
        prefs.edit()
            .putString("mac_base_urls", list.joinToString("\n"))
            .apply()
    }

    var macToken: String?
        get() = prefs.getString("mac_token", null)
        set(value) {
            prefs.edit().putString("mac_token", value).apply()
        }

    var macDeviceName: String?
        get() = prefs.getString("mac_device_name", null)
        set(value) {
            prefs.edit().putString("mac_device_name", value).apply()
        }

    /// Last Mac revision whose contents this phone has fully reconciled.
    var macRevision: Long
        get() = prefs.getLong("mac_revision", 0L)
        set(value) {
            prefs.edit().putLong("mac_revision", value).apply()
        }

    /// Both libraries have data and the user still has to pick merge or one
    /// side. Set before showing the choice dialog so a restart does not sync
    /// over either library.
    var macChoicePending: Boolean
        get() = prefs.getBoolean("mac_choice_pending", false)
        set(value) {
            prefs.edit().putBoolean("mac_choice_pending", value).apply()
        }

    /// The local library changed through undo/redo or a backup import and must
    /// be pushed to the Mac as a whole before the next pull.
    var macFullPush: Boolean
        get() = prefs.getBoolean("mac_full_push", false)
        set(value) {
            prefs.edit().putBoolean("mac_full_push", value).apply()
        }

    val macPaired: Boolean
        get() = !macToken.isNullOrEmpty() && !macBaseUrl.isNullOrEmpty()

    /// Local multi-replica sync target, token, CA certificate and optional pin.
    var syncTarget: String
        get() = prefs.getString("multi_sync_target", "") ?: ""
        set(value) {
            prefs.edit().putString("multi_sync_target", value).apply()
        }

    var syncToken: String
        get() = prefs.getString("multi_sync_token", "") ?: ""
        set(value) {
            prefs.edit().putString("multi_sync_token", value).apply()
        }

    var syncCaCert: String
        get() = prefs.getString("multi_sync_ca_cert", "") ?: ""
        set(value) {
            prefs.edit().putString("multi_sync_ca_cert", value).apply()
        }

    var syncFingerprint: String
        get() = prefs.getString("multi_sync_fingerprint", "") ?: ""
        set(value) {
            prefs.edit().putString("multi_sync_fingerprint", value).apply()
        }

    fun startLocal() {
        prefs.edit()
            .putBoolean("local", true)
            .putString("base_url", "local")
            .putString("token", "local")
            .putString("device_name", "This phone")
            .apply()
    }

    fun setMac(
        base: String,
        token: String,
        device: String,
        bases: List<String> = listOf(base),
    ) {
        val list = orderedMacBases(base, bases)
        prefs.edit()
            .putString("mac_base_url", base)
            .putString("mac_base_urls", list.joinToString("\n"))
            .putString("mac_token", token)
            .putString("mac_device_name", device)
            .putLong("mac_revision", 0L)
            .putBoolean("mac_choice_pending", false)
            .putBoolean("mac_full_push", false)
            .apply()
    }

    fun clearMac() {
        prefs.edit()
            .remove("mac_base_url")
            .remove("mac_base_urls")
            .remove("mac_token")
            .remove("mac_device_name")
            .putLong("mac_revision", 0L)
            .putBoolean("mac_choice_pending", false)
            .putBoolean("mac_full_push", false)
            .apply()
    }

    /// Turn an old remote-only session into a local mirror with the same Mac.
    /// The repository restores the cached snapshot and queues the old outbox
    /// before this is called so nothing is lost.
    fun migrateLegacyToLocal() {
        prefs.edit()
            .putBoolean("local", true)
            .putString("mac_base_url", baseUrl)
            .putString("mac_base_urls", baseUrl)
            .putString("mac_token", token)
            .putString("mac_device_name", deviceName)
            .putLong("mac_revision", 0L)
            .putBoolean("mac_choice_pending", false)
            .putBoolean("mac_full_push", false)
            .remove("base_url")
            .remove("token")
            .remove("device_name")
            .apply()
    }

    fun clear() {
        prefs.edit().clear().apply()
    }
}

@Serializable
data class PendingOp(
    val id: String,
    val text: String? = null,
    val notes: String? = null,
    val taskId: String? = null,
    /// Project chosen in the capture sheet; applied with the capture in one
    /// undoable operation.
    val projectId: String? = null,
    val command: kotlinx.serialization.json.JsonObject? = null,
    val label: String = "",
)

private val opJson = Json { encodeDefaults = false }

/// Split an offline queue into batches the Mac server accepts: at most 200
/// operations and roughly under the 2 MB request body limit.
fun chunkPendingOps(
    ops: List<PendingOp>,
    maxCount: Int = 200,
    maxChars: Int = 1_500_000,
): List<List<PendingOp>> {
    if (ops.isEmpty()) return emptyList()
    val chunks = mutableListOf<List<PendingOp>>()
    var current = mutableListOf<PendingOp>()
    var chars = 0
    for (op in ops) {
        val size = runCatching { opJson.encodeToString(PendingOp.serializer(), op).length }
            .getOrDefault(0) + 64
        if (current.isNotEmpty() && (current.size >= maxCount || chars + size > maxChars)) {
            chunks += current
            current = mutableListOf()
            chars = 0
        }
        current += op
        chars += size
    }
    if (current.isNotEmpty()) chunks += current
    return chunks
}

class FileStore(context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        explicitNulls = false
    }
    private val directory = File(context.filesDir, "flowlist").apply { mkdirs() }
    private val snapshotFile = File(directory, "snapshot.json")
    private val outboxFile = File(directory, "outbox.json")
    private val macOutboxFile = File(directory, "mac_outbox.json")

    fun loadSnapshot(): Snapshot? = runCatching {
        if (!snapshotFile.exists()) return null
        json.decodeFromString<Snapshot>(snapshotFile.readText())
    }.getOrNull()

    fun saveSnapshot(snapshot: Snapshot) {
        write(snapshotFile, json.encodeToString(snapshot))
    }

    fun loadOutbox(): List<PendingOp> = runCatching {
        if (!outboxFile.exists()) return emptyList()
        json.decodeFromString<List<PendingOp>>(outboxFile.readText())
    }.getOrDefault(emptyList())

    fun saveOutbox(ops: List<PendingOp>) {
        write(outboxFile, json.encodeToString(ops))
    }

    /// Operations already applied to the phone library but not yet accepted
    /// by the Mac.
    fun loadMacOutbox(): List<PendingOp> = runCatching {
        if (!macOutboxFile.exists()) return emptyList()
        json.decodeFromString<List<PendingOp>>(macOutboxFile.readText())
    }.getOrDefault(emptyList())

    fun saveMacOutbox(ops: List<PendingOp>) {
        write(macOutboxFile, json.encodeToString(ops))
    }

    fun clear() {
        snapshotFile.delete()
        outboxFile.delete()
        macOutboxFile.delete()
    }

    private fun write(file: File, text: String) {
        val tmp = File(file.parentFile, "${file.name}.tmp")
        tmp.writeText(text)
        if (!tmp.renameTo(file)) {
            file.writeText(text)
            tmp.delete()
        }
    }
}
