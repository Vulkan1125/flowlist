package dev.flowlist.android

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.text.Html
import androidx.fragment.app.FragmentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.graphics.toArgb
import androidx.core.view.WindowCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.flowlist.android.data.AppPreferences
import dev.flowlist.android.icon.AppIcons
import dev.flowlist.android.icon.IconThemes
import dev.flowlist.android.data.PreferencesStore
import dev.flowlist.android.data.ThemeStore
import dev.flowlist.android.data.UpdateChecker
import dev.flowlist.android.data.UpdateInfo
import dev.flowlist.android.ui.FlowlistTheme
import dev.flowlist.android.ui.UpdateDialog
import dev.flowlist.android.ui.backgroundFor
import dev.flowlist.android.ui.MainScreen
import dev.flowlist.android.data.SharedPayload
import dev.flowlist.android.notify.NearbyReminders
import dev.flowlist.android.ui.PairingScreen
import dev.flowlist.android.ui.isDark
import dev.flowlist.android.ui.themeColors
import dev.flowlist.android.widget.FlowlistWidget
import dev.flowlist.android.widget.WidgetUpdater
import dev.flowlist.android.notify.DueNotifications
import dev.flowlist.android.notify.TaskReminders
import dev.flowlist.android.notify.ItemNotifications
import androidx.glance.appwidget.updateAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class MainActivity : FragmentActivity() {
    private var openTab by mutableStateOf<String?>(null)
    private var shared by mutableStateOf<SharedPayload?>(null)
    private var openMore by mutableStateOf<String?>(null)
    private var openCapture by mutableStateOf(false)
    private var openTaskId by mutableStateOf<String?>(null)
    private var dueNowIds by mutableStateOf<List<String>>(emptyList())

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        openTab = intent.getStringExtra("tab")
        openMore = intent.getStringExtra("more")
        openCapture = intent?.getBooleanExtra("capture", false) == true
        openTaskId = taskIdFromIntent(intent)
        dueNowIds = intent?.getStringArrayListExtra("due_task_ids")?.toList().orEmpty()
        shared = sharedPayload(intent)
        setContent {
            FlowlistApp(
                openTab = openTab,
                onTabConsumed = { openTab = null },
                shared = shared,
                onSharedConsumed = { shared = null },
                initialMore = openMore,
                onMoreConsumed = { openMore = null },
                initialCapture = openCapture,
                onCaptureConsumed = { openCapture = false },
                initialTaskId = openTaskId,
                onTaskConsumed = { openTaskId = null },
                initialDueNow = dueNowIds,
                onDueNowConsumed = { dueNowIds = emptyList() },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        openTab = intent.getStringExtra("tab")
        openMore = intent.getStringExtra("more")
        openCapture = intent.getBooleanExtra("capture", false)
        openTaskId = taskIdFromIntent(intent)
        dueNowIds = intent.getStringArrayListExtra("due_task_ids")?.toList().orEmpty()
        shared = sharedPayload(intent)
    }

    private fun taskIdFromIntent(intent: Intent?): String? {
        if (intent?.action != Intent.ACTION_VIEW) return null
        val uri = intent.data ?: return null
        if (!uri.scheme.equals("flowlist", ignoreCase = true)) return null
        val segments = uri.pathSegments
        val id = when {
            uri.host.equals("task", ignoreCase = true) -> segments.firstOrNull()
            uri.host.isNullOrEmpty() &&
                segments.size >= 2 &&
                segments[0].equals("task", ignoreCase = true) -> segments[1]
            else -> null
        }
        return id?.trim()?.takeIf { it.isNotEmpty() && !it.contains('/') }
    }

    /** What another app shared: a file, an email, a link, or plain text. */
    private fun sharedPayload(intent: Intent?): SharedPayload? {
        if (intent == null) return null
        when (intent.action) {
            Intent.ACTION_SEND -> {
                (streamUri(intent) ?: intent.data)?.let { uri ->
                    if (uri.scheme != "flowlist") {
                        val name = displayName(uri)
                        return if (isEmailFile(intent, uri, name)) {
                            SharedPayload.EmailFile(uri, name)
                        } else {
                            SharedPayload.File(uri, name)
                        }
                    }
                }
                val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.trim()
                val subject = intent.getCharSequenceExtra(Intent.EXTRA_SUBJECT)
                    ?.toString()?.trim()?.takeIf { it.isNotEmpty() }
                if (subject != null) {
                    return SharedPayload.Email(subject, plainText(intent, text.orEmpty()))
                }
                if (!text.isNullOrEmpty()) {
                    emailFromSharedText(text)?.let { return it }
                    return classify(intent, text)
                }
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val uris = intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
                val files = uris.map { uri -> SharedPayload.File(uri, displayName(uri)) }
                if (files.size == 1) {
                    val file = files.first()
                    return if (isEmailFile(intent, file.uri, file.name)) {
                        SharedPayload.EmailFile(file.uri, file.name)
                    } else {
                        file
                    }
                }
                if (files.isNotEmpty()) return SharedPayload.Files(files)
            }
            Intent.ACTION_VIEW -> {
                intent.data?.let { uri ->
                    if (uri.scheme != "flowlist") {
                        val name = displayName(uri)
                        return if (isEmailFile(intent, uri, name)) {
                            SharedPayload.EmailFile(uri, name)
                        } else {
                            SharedPayload.File(uri, name)
                        }
                    }
                }
            }
            Intent.ACTION_PROCESS_TEXT -> {
                val text = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString()?.trim()
                if (!text.isNullOrEmpty()) return SharedPayload.Text(text)
            }
        }
        return null
    }

    /**
     * Some mail apps (Thunderbird/K-9 Mail) share the message as plain text
     * whose first lines are a Subject/Date/From/To header block followed by a
     * blank line and the body. Lift the subject out as the task title.
     */
    private fun emailFromSharedText(text: String): SharedPayload.Email? {
        val lines = text.lines()
        val headerEnd = lines.indexOfFirst { it.isBlank() }
        if (headerEnd <= 0) return null
        val headerLines = lines.take(headerEnd)
        if (headerLines.size > 10) return null
        val known = setOf("subject", "date", "from", "to", "cc", "bcc")
        val firstKey = headerLines.firstOrNull()
            ?.substringBefore(':', "")
            ?.trim()?.lowercase()
        if (firstKey !in known) return null
        val headers = headerLines.mapNotNull { line ->
            val index = line.indexOf(':')
            if (index <= 0) return@mapNotNull null
            line.substring(0, index).trim().lowercase() to line.substring(index + 1).trim()
        }.toMap()
        val subject = headers["subject"]?.takeIf { it.isNotEmpty() } ?: return null
        val body = lines.drop(headerEnd + 1).joinToString("\n").trim()
        return SharedPayload.Email(subject, plainText(body))
    }

    private fun plainText(intent: Intent, text: String): String {
        if (text.isEmpty()) return text
        if (intent.type?.startsWith("text/html", ignoreCase = true) != true) return text
        return plainText(text)
    }

    private fun plainText(text: String): String = runCatching {
        Html.fromHtml(text, Html.FROM_HTML_MODE_LEGACY).toString().trim()
    }.getOrDefault(text)

    private fun isEmailFile(intent: Intent, uri: Uri, name: String?): Boolean {
        if (name?.endsWith(".eml", ignoreCase = true) == true) return true
        val types = listOf(
            intent.type,
            runCatching { contentResolver.getType(uri) }.getOrNull(),
        )
        return types.any { type ->
            type.equals("message/rfc822", ignoreCase = true) ||
                type.equals("application/eml", ignoreCase = true)
        }
    }

    private fun classify(intent: Intent, text: String): SharedPayload {
        val url = Regex("""https?://\S+""").find(text)?.value
        val link = url != null && (text == url || (text.length <= 200 && text.endsWith(url)))
        if (!link || url == null) return SharedPayload.Text(text)
        val title = listOf(Intent.EXTRA_TITLE, Intent.EXTRA_SUBJECT)
            .firstNotNullOfOrNull { key ->
                intent.getCharSequenceExtra(key)?.toString()?.trim()?.takeIf { it.isNotEmpty() }
            }
            ?: text.replace(url, "").trim().takeIf { it.isNotEmpty() }
        return SharedPayload.Link(url, title)
    }

    private fun streamUri(intent: Intent): Uri? =
        if (Build.VERSION.SDK_INT >= 33) {
            intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_STREAM)
        }

    private fun displayName(uri: Uri): String? = runCatching {
        contentResolver.query(
            uri,
            arrayOf(OpenableColumns.DISPLAY_NAME),
            null,
            null,
            null,
        )?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        } ?: uri.lastPathSegment
    }.getOrNull()
}

@Composable
private fun FlowlistApp(
    openTab: String?,
    onTabConsumed: () -> Unit,
    shared: SharedPayload?,
    onSharedConsumed: () -> Unit,
    initialMore: String? = null,
    onMoreConsumed: () -> Unit = {},
    initialCapture: Boolean = false,
    onCaptureConsumed: () -> Unit = {},
    initialTaskId: String? = null,
    onTaskConsumed: () -> Unit = {},
    initialDueNow: List<String> = emptyList(),
    onDueNowConsumed: () -> Unit = {},
) {
    val context = LocalContext.current
    val repository = remember {
        (context.applicationContext as FlowlistApplication).repository
    }
    val themeStore = remember { ThemeStore(context.applicationContext) }
    val preferencesStore = remember { PreferencesStore(context.applicationContext) }
    var theme by remember { mutableStateOf(themeStore.load()) }
    var preferences by remember { mutableStateOf(preferencesStore.load()) }
    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    val state by repository.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    val dark = theme.isDark()

    LaunchedEffect(theme, dark) {
        val resolved = themeColors(theme, dark)
        val autoTone = IconThemes.autoTone(theme, dark, resolved.accent.toArgb())
        if (AppIcons.syncTheme(context.applicationContext, autoTone)) {
            runCatching { WidgetUpdater.refresh(context.applicationContext) }
        }
    }

    SideEffect {
        val window = (view.context as? Activity)?.window ?: return@SideEffect
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }

    FlowlistTheme(theme, background = preferences.backgroundFor(theme, dark)) {
        if (!state.paired) {
            PairingScreen(
                busy = state.syncing,
                error = state.error,
                onUseLocal = {
                    scope.launch { repository.startLocal() }
                },
                onPair = { address, code ->
                    scope.launch { repository.pair(address, code) }
                },
                onPairBases = { addresses, code ->
                    scope.launch { repository.pairAny(addresses, code) }
                },
            )
        } else {
            MainScreen(
                repository = repository,
                state = state,
                scope = scope,
                theme = theme,
                onThemeChange = {
                    themeStore.save(it)
                    theme = it
                    scope.launch {
                        runCatching {
                            WidgetUpdater.refresh(context.applicationContext)
                        }
                        // Some launchers defer the first widget pass while the
                        // app is still in front. A second pass after the theme
                        // has settled makes the change stick.
                        delay(800)
                        runCatching {
                            WidgetUpdater.refresh(context.applicationContext)
                        }
                    }
                },
                initialTab = openTab,
                onTabConsumed = onTabConsumed,
                shared = shared,
                onSharedConsumed = onSharedConsumed,
                initialMore = initialMore,
                onMoreConsumed = onMoreConsumed,
                initialCapture = initialCapture,
                onCaptureConsumed = onCaptureConsumed,
                initialTaskId = initialTaskId,
                onTaskConsumed = onTaskConsumed,
                initialDueNow = initialDueNow,
                onDueNowConsumed = onDueNowConsumed,
                preferences = preferences,
                onPreferencesChange = {
                    preferencesStore.save(it)
                    preferences = it
                },
            )
        }
    }

    LaunchedEffect(Unit) {
        UpdateChecker.check().onSuccess { found ->
            if (found != null) updateInfo = found
        }
    }

    updateInfo?.let { info ->
        UpdateDialog(
            info = info,
            currentVersion = BuildConfig.VERSION_NAME,
            onUpdate = {
                updateInfo = null
                runCatching {
                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(info.downloadUrl)))
                }
            },
            onDismiss = { updateInfo = null },
        )
    }

    LaunchedEffect(Unit) {
        if (DueNotifications.enabled(context)) {
            DueNotifications.ensureChannel(context)
            DueNotifications.schedule(context)
        }
    }

    LaunchedEffect(preferences.fullScreenReminders) {
        TaskReminders.setEnabled(context, preferences.fullScreenReminders)
    }

    val cleanupProjects = rememberUpdatedState(preferences.cleanupProjectsDays)
    val cleanupTasks = rememberUpdatedState(preferences.cleanupTasksDays)
    LaunchedEffect(state.local) {
        if (!state.local) return@LaunchedEffect
        while (true) {
            repository.runScheduledCleanup(cleanupProjects.value, cleanupTasks.value)
            delay(60 * 60 * 1000L)
        }
    }

    LaunchedEffect(state.paired, state.local, state.macPaired) {
        if (!state.paired) return@LaunchedEffect
        repository.sync()
        if (!state.macPaired) return@LaunchedEffect
        while (true) {
            delay(20_000)
            repository.sync()
        }
    }

    LaunchedEffect(state.snapshot?.revision) {
        if (state.snapshot != null) {
            FlowlistWidget().updateAll(context.applicationContext)
            NearbyReminders.sync(context, state.snapshot!!.db)
            TaskReminders.sync(context, state.snapshot!!.db)
            ItemNotifications.sync(context, state.snapshot!!.db)
        }
    }

    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        if (state.paired) {
            scope.launch { repository.sync() }
            state.snapshot?.let { NearbyReminders.sync(context, it.db) }
        }
    }

    LifecycleEventEffect(Lifecycle.Event.ON_STOP) {
        if (state.paired) {
            scope.launch {
                runCatching { WidgetUpdater.refresh(context.applicationContext) }
            }
        }
        if (state.local && state.snapshot?.vault?.let { it.exists && it.unlocked } == true) {
            scope.launch { repository.lockVaultNow() }
        }
    }
}
