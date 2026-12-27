package dev.flowlist.android.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Archive
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.CreateNewFolder
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.DriveFileMove
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Flag
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.Inbox
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Checklist
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.DeleteForever
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.FilterAlt
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.HourglassEmpty
import androidx.compose.material.icons.rounded.Menu
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Redo
import androidx.compose.material.icons.rounded.SwapVert
import androidx.compose.material.icons.rounded.Undo
import androidx.compose.material.icons.rounded.ViewKanban
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.outlined.WbSunny
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.foundation.text.selection.SelectionContainer
import dev.flowlist.android.data.VaultResult
import dev.flowlist.android.data.boardView
import dev.flowlist.android.data.boardsContainingTask
import dev.flowlist.android.data.blocksMacSync
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.rememberDrawerState
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.Surface
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Switch
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.activity.compose.BackHandler
import androidx.compose.ui.unit.sp
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import dev.flowlist.android.data.PhoneCalendarStore
import dev.flowlist.android.data.AppPreferences
import dev.flowlist.android.data.AppState
import dev.flowlist.android.data.BoardDto
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.archivedProjects
import dev.flowlist.android.data.reviewProjects
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.data.attachmentTasks
import dev.flowlist.android.data.changedTasks
import dev.flowlist.android.data.completedTasks
import dev.flowlist.android.data.flaggedTasks
import dev.flowlist.android.data.geotaggedTaskCount
import dev.flowlist.android.data.taggedTaskCount
import dev.flowlist.android.data.priorityGroups
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.PerspectiveDto
import dev.flowlist.android.data.LockedContainerDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.ProjectHeadingDto
import dev.flowlist.android.data.Repository
import dev.flowlist.android.data.SharedPayload
import dev.flowlist.android.data.SyncChoice
import dev.flowlist.android.data.SyncChoiceAction
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.forecast
import dev.flowlist.android.data.forecastTaskDays
import dev.flowlist.android.data.forecastUndated
import dev.flowlist.android.data.inbox
import dev.flowlist.android.data.inboxPlacement
import dev.flowlist.android.data.parentPlacement
import dev.flowlist.android.data.projectPlacement
import dev.flowlist.android.data.orderedChildTasks
import dev.flowlist.android.data.isActive
import dev.flowlist.android.data.projectTaskIds
import dev.flowlist.android.data.projectSections
import dev.flowlist.android.data.sequenceBlocker
import dev.flowlist.android.data.effectiveProject
import dev.flowlist.android.data.effectiveDue
import dev.flowlist.android.data.effectiveDefer
import dev.flowlist.android.data.effectivePlanned
import dev.flowlist.android.data.focusAllowsProject
import dev.flowlist.android.data.focusLabels
import dev.flowlist.android.data.scopedToFocus
import dev.flowlist.android.data.tagBlocking
import dev.flowlist.android.data.isOverdue
import dev.flowlist.android.data.label
import dev.flowlist.android.data.linkWithName
import dev.flowlist.android.data.today
import dev.flowlist.android.data.taskViews
import dev.flowlist.android.data.tagBlocking
import dev.flowlist.android.data.tasksForTag
import dev.flowlist.android.data.trashedTasks
import dev.flowlist.android.data.isToday
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import dev.flowlist.android.data.isArchived
import dev.flowlist.android.data.isOpen
import dev.flowlist.android.data.viewOf
import dev.flowlist.android.data.childrenByParent
import dev.flowlist.android.data.rootOrOrphans

enum class Tab(val label: String, val icon: ImageVector) {
    Inbox("Inbox", Icons.Outlined.Inbox),
    Today("Today", Icons.Outlined.WbSunny),
    Forecast("Forecast", Icons.Outlined.CalendarMonth),
    Browse("Browse", Icons.Outlined.FolderOpen),
    Settings("Settings", Icons.Outlined.Settings),
}

enum class Perspective(
    val key: String,
    val label: String,
    val icon: ImageVector,
    val tab: Tab? = null,
    val more: MoreView? = null,
) {
    Inbox("inbox", "Inbox", Icons.Outlined.Inbox, tab = Tab.Inbox),
    Today("today", "Today", Icons.Outlined.WbSunny, tab = Tab.Today),
    Forecast("forecast", "Forecast", Icons.Outlined.CalendarMonth, tab = Tab.Forecast),
    Flagged("flagged", "Flagged", Icons.Outlined.Flag, more = MoreView.Flagged),
    Library("browse", "Library", Icons.Outlined.FolderOpen, tab = Tab.Browse),
    Review("review", "Review", MoreView.Review.icon, more = MoreView.Review),
    Completed("completed", "Completed", MoreView.Completed.icon, more = MoreView.Completed),
    Archive("archive", "Archive", MoreView.Archive.icon, more = MoreView.Archive),
    Trash("trash", "Trash", MoreView.Trash.icon, more = MoreView.Trash),
    Tags("tags", "Tags", MoreView.Tags.icon, more = MoreView.Tags),
    Nearby("nearby", "Nearby", MoreView.Nearby.icon, more = MoreView.Nearby),
    Priorities("priorities", "Priorities", MoreView.Priorities.icon, more = MoreView.Priorities),
    Changed("changed", "Changed", MoreView.Changed.icon, more = MoreView.Changed),
    Attachments("attachments", "Attachments", MoreView.Attachments.icon, more = MoreView.Attachments),
}

fun resolveBottomBar(keys: List<String>): List<Perspective> {
    val chosen = keys
        .mapNotNull { key -> Perspective.entries.firstOrNull { it.key == key } }
        .distinct()
        .take(4)
        .toMutableList()
    for (item in Perspective.entries) {
        if (chosen.size >= 4) break
        if (item !in chosen) chosen.add(item)
    }
    return chosen
}

/// Apply the saved drawer order, then append any perspectives the saved order
/// does not know about yet (for example after an update adds one).
fun orderedPerspectives(order: List<String>): List<Perspective> {
    val result = mutableListOf<Perspective>()
    order.forEach { key ->
        Perspective.entries.firstOrNull { it.key == key }?.let { item ->
            if (item !in result) result.add(item)
        }
    }
    Perspective.entries.forEach { item -> if (item !in result) result.add(item) }
    return result
}

/// The number shown beside a drawer row. It mirrors the list each destination
/// opens, so a count never promises more than the screen delivers.
fun drawerCount(db: Db?, perspective: Perspective): Int {
    db ?: return 0
    return when (perspective) {
        Perspective.Inbox -> db.inbox().size
        Perspective.Today -> db.today().size
        Perspective.Forecast -> {
            val (tagged, flagged) = db.forecastUndated()
            (db.forecastTaskDays(false, true).values.flatten() + tagged + flagged)
                .distinctBy { it.id }
                .size
        }
        Perspective.Flagged -> db.flaggedTasks().size
        Perspective.Library -> db.projects.values.count { it.status == "active" }
        Perspective.Review -> db.reviewProjects().size
        Perspective.Completed -> db.completedTasks().size
        Perspective.Archive -> db.archivedProjects().size
        Perspective.Trash -> db.trashedTasks().size
        Perspective.Tags -> db.taggedTaskCount()
        Perspective.Nearby -> db.geotaggedTaskCount()
        Perspective.Priorities -> db.priorityGroups().sumOf { it.second.size }
        Perspective.Changed -> db.changedTasks().size
        Perspective.Attachments -> db.attachmentTasks().size
    }
}

/// Move one drawer row and keep every other row (including bottom-bar picks)
/// in the slot it already occupied.
fun reorderPerspectiveKeys(
    order: List<String>,
    moving: List<String>,
    from: Int,
    to: Int,
): List<String> {
    if (from == to || moving.isEmpty()) return order
    val next = moving.toMutableList()
    val item = next.removeAt(from)
    next.add(to, item)
    val slots = order.withIndex().filter { it.value in moving }.map { it.index }
    if (slots.size != next.size) return order
    val result = order.toMutableList()
    next.forEachIndexed { index, key -> result[slots[index]] = key }
    return result
}

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun MainScreen(
    repository: Repository,
    state: AppState,
    scope: kotlinx.coroutines.CoroutineScope,
    theme: ThemeSettings,
    onThemeChange: (ThemeSettings) -> Unit,
    initialTab: String?,
    onTabConsumed: () -> Unit,
    shared: SharedPayload? = null,
    onSharedConsumed: () -> Unit = {},
    initialMore: String? = null,
    onMoreConsumed: () -> Unit = {},
    initialCapture: Boolean = false,
    onCaptureConsumed: () -> Unit = {},
    initialTaskId: String? = null,
    onTaskConsumed: () -> Unit = {},
    initialDueNow: List<String> = emptyList(),
    onDueNowConsumed: () -> Unit = {},
    preferences: AppPreferences,
    onPreferencesChange: (AppPreferences) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    var tab by rememberSaveable {
        mutableStateOf(
            when (preferences.startTab) {
                "today" -> Tab.Today
                "forecast" -> Tab.Forecast
                "browse" -> Tab.Browse
                else -> Tab.Inbox
            },
        )
    }
    var capture by rememberSaveable { mutableStateOf(false) }
    var captureInitial by rememberSaveable { mutableStateOf("") }
    var captureNotes by rememberSaveable { mutableStateOf("") }
    var captureProject by remember { mutableStateOf<String?>(null) }
    var captureAttachments by remember { mutableStateOf<List<String>>(emptyList()) }
    var captureAttachmentLabel by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(initialCapture) {
        if (initialCapture) {
            captureInitial = ""
            captureNotes = ""
            captureAttachments = emptyList()
            captureAttachmentLabel = null
            capture = true
            onCaptureConsumed()
        }
    }
    var sharePrompt by remember { mutableStateOf<SharedPayload?>(null) }
    var previewTarget by remember { mutableStateOf<PreviewTarget?>(null) }
    var tagTasks by remember { mutableStateOf<TagDto?>(null) }
    var sharePicking by remember { mutableStateOf(false) }
    var selecting by rememberSaveable { mutableStateOf(false) }
    var selectedIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var batchEditing by remember { mutableStateOf(false) }
    var movePickerOpen by remember { mutableStateOf(false) }
    var movePickerIds by remember { mutableStateOf<List<String>>(emptyList()) }
    var moveHeadingProject by remember { mutableStateOf<ProjectDto?>(null) }
    var search by rememberSaveable { mutableStateOf(false) }
    val fabCompact = remember { mutableStateOf(false) }
    val fabScrollAccum = remember { mutableFloatStateOf(0f) }
    val fabScrollConnection = remember {
        object : NestedScrollConnection {
            override fun onPostScroll(
                consumed: Offset,
                available: Offset,
                source: NestedScrollSource,
            ): Offset {
                if (source == NestedScrollSource.UserInput) {
                    val dy = consumed.y
                    if (dy < -0.5f) {
                        if (fabScrollAccum.floatValue > 0f) fabScrollAccum.floatValue = 0f
                        fabScrollAccum.floatValue =
                            (fabScrollAccum.floatValue + dy).coerceAtLeast(-140f)
                        if (fabScrollAccum.floatValue < -44f) {
                            fabCompact.value = true
                            fabScrollAccum.floatValue = 0f
                        }
                    } else if (dy > 0.5f) {
                        if (fabScrollAccum.floatValue < 0f) fabScrollAccum.floatValue = 0f
                        fabScrollAccum.floatValue =
                            (fabScrollAccum.floatValue + dy).coerceAtMost(90f)
                        if (fabScrollAccum.floatValue > 28f) {
                            fabCompact.value = false
                            fabScrollAccum.floatValue = 0f
                        }
                    }
                }
                return Offset.Zero
            }
        }
    }
    var focusSheet by remember { mutableStateOf(false) }
    var detail by remember { mutableStateOf<TaskView?>(null) }
    LaunchedEffect(initialTaskId, state.snapshot?.db, state.snapshot?.vault?.unlocked) {
        val id = initialTaskId ?: return@LaunchedEffect
        val snap = state.snapshot ?: return@LaunchedEffect
        val vault = snap.vault
        if (vault?.exists == true && !vault.unlocked) return@LaunchedEffect
        val view = snap.db.taskViews().firstOrNull { it.id == id }
        if (view != null) detail = view
        onTaskConsumed()
    }
    var dueNowIds by remember { mutableStateOf(initialDueNow) }
    var project by remember { mutableStateOf<ProjectDto?>(null) }
    var openBoardId by rememberSaveable { mutableStateOf<String?>(null) }
    var newBoardOpen by remember { mutableStateOf(false) }
    var moreView by remember { mutableStateOf<MoreView?>(null) }
    var mapTouching by remember { mutableStateOf(false) }
    var settingsSection by rememberSaveable { mutableStateOf<String?>(null) }
    var projectEditor by remember { mutableStateOf<ProjectEditorTarget?>(null) }
    var headingEditor by remember { mutableStateOf<HeadingEditTarget?>(null) }
    var vaultLockTarget by remember { mutableStateOf<VaultLockTarget?>(null) }
    var vaultSetupOpen by remember { mutableStateOf(false) }
    var vaultRecoveryPrompt by remember { mutableStateOf<VaultRecoveryPrompt?>(null) }
    var folderEditor by remember { mutableStateOf<FolderEditorTarget?>(null) }
    var tagEditor by remember { mutableStateOf<TagEditorTarget?>(null) }
    var perspectiveEditor by remember { mutableStateOf<PerspectiveEditorTarget?>(null) }
    var savedPerspective by remember { mutableStateOf<PerspectiveDto?>(null) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    BackHandler(enabled = moreView != null) { moreView = null }
    BackHandler(enabled = savedPerspective != null) { savedPerspective = null }
    BackHandler(enabled = project != null) { project = null }
    BackHandler(enabled = openBoardId != null) { openBoardId = null }
    BackHandler(enabled = selecting) {
        selecting = false
        batchEditing = false
        selectedIds = emptySet()
    }
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val haptics = LocalHapticFeedback.current
    var offlineWarning by remember { mutableStateOf(false) }
    LaunchedEffect(state.offlineSince) {
        if (state.offlineSince != null) {
            delay(60_000)
            offlineWarning = true
        } else {
            offlineWarning = false
        }
    }
    // A project can disappear under an open page (undo, or a delete from the
    // Mac). Close the stale page instead of showing a ghost.
    LaunchedEffect(project?.id, state.snapshot?.db?.projects) {
        val known = project
        val projects = state.snapshot?.db?.projects
        if (known != null && projects != null && !projects.containsKey(known.id)) {
            project = null
        }
    }
    LaunchedEffect(initialDueNow) {
        if (initialDueNow.isNotEmpty()) {
            dueNowIds = initialDueNow
            onDueNowConsumed()
        }
    }
    LaunchedEffect(initialMore) {
        if (initialMore == "nearby") {
            moreView = MoreView.Nearby
            savedPerspective = null
        }
        if (initialMore != null) onMoreConsumed()
    }
    LaunchedEffect(moreView) {
        if (moreView != MoreView.Nearby) mapTouching = false
    }
    LaunchedEffect(initialTab) {
        when (initialTab) {
            "today" -> tab = Tab.Today
            "forecast" -> tab = Tab.Forecast
            "browse" -> tab = Tab.Browse
        }
        if (initialTab != null) onTabConsumed()
    }
    val fullSnapshot = state.snapshot
    val validFocusTargets = remember(fullSnapshot?.db, preferences.focusTargets) {
        val db = fullSnapshot?.db
        if (db == null) {
            preferences.focusTargets
        } else {
            preferences.focusTargets.filter { key ->
                when {
                    key.startsWith("project:") -> db.projects.containsKey(key.removePrefix("project:"))
                    key.startsWith("folder:") -> db.folders.containsKey(key.removePrefix("folder:"))
                    else -> false
                }
            }
        }
    }
    LaunchedEffect(preferences.focusTargets, validFocusTargets) {
        if (preferences.focusTargets != validFocusTargets) {
            onPreferencesChange(preferences.copy(focusTargets = validFocusTargets))
        }
    }
    val snapshot = remember(fullSnapshot, validFocusTargets) {
        fullSnapshot?.let { full ->
            if (validFocusTargets.isEmpty()) {
                full
            } else {
                full.copy(db = full.db.scopedToFocus(validFocusTargets))
            }
        }
    }
    val focusLabels = remember(fullSnapshot?.db, validFocusTargets) {
        fullSnapshot?.db?.focusLabels(validFocusTargets).orEmpty()
    }
    LaunchedEffect(validFocusTargets, project?.id, fullSnapshot?.db) {
        val known = project ?: return@LaunchedEffect
        val db = fullSnapshot?.db ?: return@LaunchedEffect
        if (!db.focusAllowsProject(known.id, validFocusTargets)) {
            project = null
        }
    }
    LaunchedEffect(preferences.saveAllAttachments, snapshot?.revision, state.online) {
        if (preferences.saveAllAttachments && state.online) {
            val paths = (
                snapshot?.db?.tasks?.values?.flatMap { it.attachments }.orEmpty() +
                    snapshot?.db?.projects?.values?.flatMap { it.attachments }.orEmpty()
                ).filter { it.startsWith("/") }.distinct()
            if (paths.any { it !in state.savedAttachments }) {
                repository.saveAllAttachments()
            }
        }
    }
    val children = remember(snapshot, preferences.keepCompletedSubtasks) {
        snapshot?.db?.childrenByParent(includeCompleted = preferences.keepCompletedSubtasks).orEmpty()
    }
    LaunchedEffect(tab, moreView, savedPerspective, project?.id) {
        selecting = false
        selectedIds = emptySet()
        fabCompact.value = false
        fabScrollAccum.floatValue = 0f
        if (tab == Tab.Settings) drawer.close()
    }
    val toasts = remember { Toasts(scope) }
    val snackbarHost = toasts.host
    fun lockItem(kind: String, id: String, name: String) {
        val vault = state.snapshot?.vault
        if (vault?.exists == true) {
            if (!vault.unlocked) {
                toasts.show(
                    message = "Unlock the library before locking another item",
                    duration = SnackbarDuration.Short,
                )
                return
            }
            scope.launch {
                val error = repository.lockVaultItem(kind, id, null)
                toasts.show(
                    message = error ?: "Locked “$name”",
                    duration = SnackbarDuration.Short,
                )
            }
        } else {
            vaultLockTarget = VaultLockTarget(kind, id, name)
        }
    }
    LaunchedEffect(shared) {
        val payload = shared ?: return@LaunchedEffect
        when (payload) {
            is SharedPayload.Text -> {
                captureInitial = payload.text
                captureNotes = ""
                captureAttachments = emptyList()
                captureAttachmentLabel = null
                capture = true
            }
            is SharedPayload.Email -> {
                captureInitial = payload.subject
                captureNotes = payload.body
                captureAttachments = emptyList()
                captureAttachmentLabel = null
                capture = true
            }
            is SharedPayload.EmailFile -> scope.launch {
                val bytes = withContext(Dispatchers.IO) {
                    runCatching {
                        context.contentResolver.openInputStream(payload.uri)?.use { it.readBytes() }
                    }.getOrNull()
                }
                if (bytes == null) {
                    toasts.show(
                        message = "Couldn't read that email",
                        duration = SnackbarDuration.Short,
                    )
                } else {
                    val task = repository.importEmailTask(bytes)
                    if (task == null) {
                        toasts.show(
                            message = "That email couldn't be imported",
                            duration = SnackbarDuration.Short,
                        )
                    } else {
                        toasts.show(
                            message = "Added “${task.title}”",
                            duration = SnackbarDuration.Short,
                        )
                        detail = repository.state.value.snapshot?.db?.taskViews()
                            ?.firstOrNull { it.id == task.id }
                    }
                }
            }
            is SharedPayload.Link -> sharePrompt = payload
            is SharedPayload.File -> sharePrompt = payload
            is SharedPayload.Files -> sharePrompt = payload
        }
        onSharedConsumed()
    }
    val attachmentPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri ->
        val current = detail
        if (uri != null && current != null) {
            scope.launch {
                val uploaded = repository.uploadAttachment(current.id, uri)
                toasts.show(
                    message = if (uploaded) "Attachment added" else "Couldn't add the attachment",
                    duration = SnackbarDuration.Short,
                )
            }
        }
    }
    LaunchedEffect(state.error, state.online) {
        val message = state.error
        if (message != null && state.online) {
            toasts.show(message, duration = SnackbarDuration.Short)
            repository.clearError()
        }
    }
    val sidebarForChrome = state.snapshot?.db?.settings?.sidebar
    val bottomPerspectives = remember(preferences.bottomBar, sidebarForChrome?.hidden) {
        val hidden = sidebarForChrome?.hidden.orEmpty()
        resolveBottomBar(preferences.bottomBar).filter {
            "builtin:${it.key}" !in hidden
        }
    }
    val drawerOrder = remember(preferences.perspectiveOrder) {
        orderedPerspectives(preferences.perspectiveOrder)
    }
    val openPerspective: (Perspective) -> Unit = { item ->
        savedPerspective = null
        project = null
        openBoardId = null
        val targetTab = item.tab
        if (targetTab != null) {
            tab = targetTab
            moreView = null
        } else {
            moreView = item.more
        }
    }

    val complete: (TaskView, Boolean) -> Unit = { task, done ->
        if (preferences.haptics) {
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
        }
        scope.launch {
            val changed = repository.complete(task.id, done)
            if (changed) {
                toasts.show(
                    message = if (done) "Completed “${task.title}”" else "Reopened “${task.title}”",
                    actionLabel = "Undo",
                    duration = SnackbarDuration.Long,
                    onAction = { repository.complete(task.id, !done) },
                )
            }
        }
    }
    val trash: (TaskView) -> Unit = { task ->
        scope.launch {
            val removed = repository.delete(task.id)
            toasts.show(
                message = "Moved “${task.title}” to Trash",
                actionLabel = "Undo",
                duration = SnackbarDuration.Long,
                onAction = { if (removed != null) repository.restore(removed) },
            )
        }
    }

    val moveSelectedTasks: (List<String>, String?, String?, String?) -> Unit =
        { ids, projectId, headingId, projectName ->
            if (ids.isNotEmpty()) {
                val placement = if (projectId == null) {
                    inboxPlacement(JsonPrimitive("end"))
                } else {
                    projectPlacement(projectId, JsonPrimitive("end"))
                }
                scope.launch {
                    repository.moveTasks(
                        ids,
                        placement,
                        if (projectId == null) null else headingId,
                    )
                    val destination = when {
                        projectId == null -> "Inbox"
                        projectName.isNullOrBlank() -> "project"
                        else -> "“$projectName”"
                    }
                    toasts.show(
                        message = if (ids.size == 1) {
                            "Moved to $destination"
                        } else {
                            "Moved ${taskCount(ids.size)} to $destination"
                        },
                        actionLabel = "Undo",
                        duration = SnackbarDuration.Long,
                        onAction = { scope.launch { repository.undo() } },
                    )
                }
            }
        }
    val closeSelection: () -> Unit = {
        selecting = false
        batchEditing = false
        selectedIds = emptySet()
    }
    val selectAllTrash: () -> Unit = {
        selectedIds = snapshot?.db?.trashedTasks()?.map { it.id }?.toSet().orEmpty()
    }
    val bulkComplete: () -> Unit = {
        val ids = selectedIds.toList()
        if (ids.isNotEmpty()) {
            val reopen = moreView == MoreView.Completed
            closeSelection()
            scope.launch {
                val changed = repository.completeMany(ids, !reopen)
                if (changed) {
                    toasts.show(
                        message = if (reopen) {
                            "Reopened ${taskCount(ids.size)}"
                        } else {
                            "Completed ${taskCount(ids.size)}"
                        },
                        actionLabel = "Undo",
                        duration = SnackbarDuration.Long,
                        onAction = { repository.completeMany(ids, reopen) },
                    )
                }
            }
        }
    }
    val bulkTrash: () -> Unit = {
        val ids = selectedIds.toList()
        if (ids.isNotEmpty()) {
            closeSelection()
            scope.launch {
                val removed = repository.deleteMany(ids)
                toasts.show(
                    message = "Moved ${taskCount(ids.size)} to Trash",
                    actionLabel = "Undo",
                    duration = SnackbarDuration.Long,
                    onAction = { repository.restoreMany(removed) },
                )
            }
        }
    }
    val bulkPurge: () -> Unit = {
        val ids = selectedIds.toList()
        if (ids.isNotEmpty()) {
            confirm = ConfirmRequest(
                title = if (ids.size == 1) {
                    "Delete task forever?"
                } else {
                    "Delete ${ids.size} tasks forever?"
                },
                body = "This removes them from Trash. You can still undo from the toast.",
                confirmLabel = "Delete forever",
            ) {
                closeSelection()
                scope.launch {
                    repository.purgeMany(ids)
                    toasts.show(
                        message = "Deleted ${taskCount(ids.size)} forever",
                        actionLabel = "Undo",
                        duration = SnackbarDuration.Long,
                        onAction = { scope.launch { repository.undo() } },
                    )
                }
            }
        }
    }

    val togglePerspectivePin: (PerspectiveDto) -> Unit = { item ->
        val pinned = !item.pinned
        if (savedPerspective?.id == item.id) {
            savedPerspective = savedPerspective?.copy(pinned = pinned)
        }
        scope.launch {
            repository.savePerspective(
                id = item.id,
                name = item.name,
                filter = item.filter ?: buildJsonObject { },
                groupBy = item.groupBy,
                sort = item.sort,
                projectGroupBy = item.projectGroupBy,
                projectSort = item.projectSort,
                showCompleted = item.showCompleted,
                pinned = pinned,
                position = item.position,
                icon = item.icon,
                description = item.description,
            )
            toasts.show(
                message = if (pinned) "Pinned “${item.name}”" else "Unpinned “${item.name}”",
                duration = SnackbarDuration.Short,
            )
        }
    }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
    // A tablet has room for a rail; landscape phones keep the bottom bar.
    val wide = maxWidth >= 720.dp && maxHeight >= 560.dp
    LaunchedEffect(wide) {
        if (wide) drawer.close()
    }
    ModalNavigationDrawer(
        drawerState = drawer,
        gesturesEnabled = !wide && tab != Tab.Settings && !(moreView == MoreView.Nearby && mapTouching),
        drawerContent = {
            ModalDrawerSheet(
                modifier = Modifier.width(310.dp).fillMaxHeight(),
                drawerShape = RoundedCornerShape(topEnd = 28.dp, bottomEnd = 28.dp),
                drawerContainerColor = colors.sheet,
                drawerTonalElevation = 0.dp,
            ) {
                LibraryDrawer(
                    open = drawer.currentValue == DrawerValue.Open,
                    tab = tab,
                    more = moreView,
                    bottom = bottomPerspectives,
                    order = drawerOrder,
                    onReorder = { moving, from, to ->
                        val full = orderedPerspectives(preferences.perspectiveOrder)
                            .map { it.key }
                        onPreferencesChange(
                            preferences.copy(
                                perspectiveOrder = reorderPerspectiveKeys(full, moving, from, to),
                            ),
                        )
                    },
                    saved = snapshot?.db?.perspectives?.values
                        ?.sortedWith(
                            compareByDescending<PerspectiveDto> { it.pinned }
                                .thenBy { it.position }
                                .thenBy { it.name.lowercase() },
                        )
                        .orEmpty(),
                    hideEmptyViews = preferences.hideEmptyViews,
                    db = snapshot?.db,
                    focusLabels = focusLabels,
                    onFocus = {
                        scope.launch {
                            drawer.close()
                            focusSheet = true
                        }
                    },
                    state = state,
                    canUndo = state.canUndo,
                    canRedo = state.canRedo,
                    undoLabel = state.undoLabel,
                    redoLabel = state.redoLabel,
                    onUndo = { scope.launch { repository.undo() } },
                    onRedo = { scope.launch { repository.redo() } },
                    onPerspective = { item ->
                        openBoardId = null
                        val targetTab = item.tab
                        if (targetTab != null) {
                            tab = targetTab
                            moreView = null
                        } else {
                            moreView = item.more
                        }
                        savedPerspective = null
                        scope.launch { drawer.close() }
                    },
                    onSaved = { item ->
                        moreView = null
                        project = null
                        openBoardId = null
                        savedPerspective = item
                        scope.launch { drawer.close() }
                    },
                    onNewPerspective = {
                        perspectiveEditor = PerspectiveEditorTarget()
                        scope.launch { drawer.close() }
                    },
                    onEditPerspective = { item ->
                        perspectiveEditor = PerspectiveEditorTarget(item)
                        scope.launch { drawer.close() }
                    },
                    onTogglePinPerspective = togglePerspectivePin,
                    onDeletePerspective = { item ->
                        confirm = ConfirmRequest(
                            title = "Delete perspective?",
                            body = "“${item.name}” is removed from the drawer.",
                            confirmLabel = "Delete",
                        ) {
                            if (savedPerspective?.id == item.id) savedPerspective = null
                            scope.launch { repository.deletePerspective(item) }
                        }
                    },
                )
            }
        },
    ) {
    val canSelectNow = savedPerspective != null ||
        project != null ||
        moreView == MoreView.Flagged ||
        moreView == MoreView.Completed ||
        moreView == MoreView.Trash ||
        moreView == MoreView.Changed ||
        moreView == MoreView.Priorities ||
        moreView == MoreView.Attachments ||
        (moreView == null &&
            (tab == Tab.Inbox || tab == Tab.Today || tab == Tab.Forecast))
    Scaffold(
        containerColor = Color.Transparent,
        snackbarHost = { FlowSnackbarHost(snackbarHost) },
        bottomBar = {
            if (selecting) {
                SelectionBar(
                    count = selectedIds.size,
                    trashMode = moreView == MoreView.Trash,
                    reopenMode = moreView == MoreView.Completed,
                    canSelectAll = moreView == MoreView.Trash,
                    onClose = closeSelection,
                    onSelectAll = selectAllTrash,
                    onComplete = bulkComplete,
                    onTrash = bulkTrash,
                    onPurge = bulkPurge,
                    onBatchEdit = if (moreView == MoreView.Trash) {
                        null
                    } else {
                        { batchEditing = true }
                    },
                    onMove = if (moreView == MoreView.Trash) {
                        null
                    } else {
                        {
                            if (selectedIds.isNotEmpty()) {
                                movePickerIds = selectedIds.toList()
                                movePickerOpen = true
                            }
                        }
                    },
                )
            } else if (!wide && !(tab == Tab.Settings && settingsSection != null)) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(start = 16.dp, end = 16.dp, bottom = 12.dp),
            ) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(32.dp),
                    color = colors.sheet.copy(alpha = 0.97f),
                    tonalElevation = 0.dp,
                    shadowElevation = 10.dp,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.7f)),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(if (preferences.bottomBarLabels) 70.dp else 56.dp)
                            .padding(horizontal = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        bottomPerspectives.forEach { item ->
                            val selected = savedPerspective == null && (
                                (item.tab != null && moreView == null && tab == item.tab) ||
                                    (item.more != null && moreView == item.more)
                                )
                            DockItem(
                                icon = item.icon,
                                label = item.label,
                                selected = selected,
                                showLabel = preferences.bottomBarLabels,
                                onClick = { openPerspective(item) },
                                modifier = Modifier.weight(1f),
                            )
                        }
                        DockItem(
                            icon = Icons.Outlined.Settings,
                            label = "Settings",
                            selected = tab == Tab.Settings && moreView == null && savedPerspective == null,
                            showLabel = preferences.bottomBarLabels,
                            onClick = {
                                tab = Tab.Settings
                                settingsSection = null
                                moreView = null
                                savedPerspective = null
                                project = null
                                openBoardId = null
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
            }
        },
        floatingActionButton = {
            if (tab != Tab.Settings && tab != Tab.Forecast && openBoardId == null) {
                val compact = fabCompact.value
                ExtendedFloatingActionButton(
                    text = {
                        Text(
                            text = "New task",
                            style = MaterialTheme.typography.labelLarge,
                        )
                    },
                    icon = {
                        Icon(
                            imageVector = Icons.Rounded.Add,
                            contentDescription = if (compact) "New task" else null,
                            modifier = Modifier.size(24.dp),
                        )
                    },
                    onClick = {
                        if (preferences.haptics) {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        captureInitial = ""
                        captureNotes = ""
                        captureProject = project?.id ?: validFocusTargets
                            .singleOrNull()
                            ?.takeIf { it.startsWith("project:") }
                            ?.removePrefix("project:")
                        captureAttachments = emptyList()
                        captureAttachmentLabel = null
                        capture = true
                    },
                    modifier = Modifier.height(58.dp),
                    expanded = !compact,
                    shape = FlowFabShape,
                    containerColor = colors.accent,
                    contentColor = colors.onAccent,
                    elevation = FloatingActionButtonDefaults.elevation(
                        defaultElevation = 6.dp,
                        pressedElevation = 10.dp,
                    ),
                )
            }
        },
    ) { padding ->
        val selectionState = if (selecting) {
            TaskSelection(selectedIds) { id ->
                selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
            }
        } else {
            null
        }
        CompositionLocalProvider(
            LocalTaskSelection provides selectionState,
            LocalTaskLongPress provides if (canSelectNow) {
                { task ->
                    if (preferences.haptics) {
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    }
                    selectedIds = setOf(task.id)
                    selecting = true
                }
            } else {
                null
            },
            LocalRowMetadata provides RowMetadataOptions(
                show = !preferences.hideRowMetadata,
                project = preferences.showRowProject,
                dates = preferences.showRowDates,
                tags = preferences.showRowTags,
                progress = preferences.showRowProgress,
            ),
            LocalCompactRows provides preferences.compactRowDensity,
            LocalHapticsEnabled provides preferences.haptics,
        ) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding),
        ) {
            if (wide) {
                TabletRail(
                    tab = tab,
                    more = moreView,
                    savedPerspective = savedPerspective,
                    perspectives = if (sidebarForChrome?.showPerspectives == false) {
                        emptyList()
                    } else {
                        bottomPerspectives.filter {
                            "builtin:${it.key}" !in sidebarForChrome?.hidden.orEmpty()
                        }
                    },
                    savedPerspectives = if (sidebarForChrome?.showSaved == false) {
                        emptyList()
                    } else {
                        snapshot?.db?.perspectives?.values
                            ?.sortedWith(
                                compareByDescending<PerspectiveDto> { it.pinned }
                                    .thenBy { it.position }
                                    .thenBy { it.name.lowercase() },
                            )
                            ?.filter { item ->
                                "custom:${item.id}" !in sidebarForChrome?.hidden.orEmpty() &&
                                    (item.pinned ||
                                        !preferences.hideEmptyViews ||
                                        perspectiveHasMatches(snapshot?.db, item))
                            }
                            .orEmpty()
                    },
                    onSaved = { item ->
                        moreView = null
                        project = null
                        openBoardId = null
                        savedPerspective = item
                    },
                    onPerspective = { item -> openPerspective(item) },
                    onSettings = {
                        tab = Tab.Settings
                        settingsSection = null
                        moreView = null
                        savedPerspective = null
                        openBoardId = null
                    },
                )
                Box(
                    modifier = Modifier
                        .width(1.dp)
                        .fillMaxHeight()
                        .background(colors.hairline),
                )
            }
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .nestedScroll(fabScrollConnection),
            ) {
            Column(modifier = Modifier.fillMaxSize()) {
            val activeMore = moreView
            val activeSaved = savedPerspective
            val activeProject = project?.let { known ->
                snapshot?.db?.projects?.get(known.id) ?: known
            }
            val activeBoard = openBoardId?.let { id -> snapshot?.db?.boards?.get(id) }
            val projectKey = activeProject?.let { "project:${it.id}" }
            val projectSort = projectKey?.let { preferences.sortFor(it) } ?: "manual"
            val projectGroup = projectKey?.let { preferences.groupFor(it) } ?: "none"
            val projectShowCompleted = projectKey?.let { preferences.showsCompleted(it) } ?: false
            val projectAvailable = projectKey?.let { preferences.onlyAvailable(it) } ?: false
            val canSelect = canSelectNow
            val sortable = activeSaved == null && when {
                activeMore != null -> activeMore == MoreView.Flagged ||
                    activeMore == MoreView.Completed ||
                    activeMore == MoreView.Trash ||
                    activeMore == MoreView.Changed ||
                    activeMore == MoreView.Priorities ||
                    activeMore == MoreView.Attachments
                else -> tab == Tab.Inbox || tab == Tab.Today || tab == Tab.Forecast
            }
            val sortKey = projectKey ?: activeSaved?.id ?: activeMore?.name?.lowercase() ?: when (tab) {
                Tab.Inbox -> "inbox"
                Tab.Today -> "today"
                Tab.Forecast -> "forecast"
                Tab.Browse -> "browse"
                Tab.Settings -> "settings"
            }
            val currentSort = preferences.sortFor(sortKey)
            val headerSort = activeSaved?.sort ?: currentSort
            val viewPriority = preferences.priorityFor(sortKey)
            val viewAvailable = preferences.onlyAvailable(sortKey)
            val viewGroup = when {
                activeProject != null -> projectGroup
                activeSaved != null -> activeSaved.groupBy
                else -> preferences.groupFor(sortKey)
            }
            val groupable = activeProject != null || (activeSaved == null && when {
                activeMore != null -> activeMore == MoreView.Flagged ||
                    activeMore == MoreView.Completed ||
                    activeMore == MoreView.Changed ||
                    activeMore == MoreView.Attachments
                else -> tab == Tab.Inbox || tab == Tab.Today
            })
            val filtersApply = activeProject != null ||
                activeSaved != null ||
                (activeMore != null && (
                    activeMore == MoreView.Flagged ||
                        activeMore == MoreView.Completed ||
                        activeMore == MoreView.Changed ||
                        activeMore == MoreView.Attachments ||
                        activeMore == MoreView.Priorities
                    )) ||
                (activeMore == null && (tab == Tab.Inbox || tab == Tab.Today || tab == Tab.Forecast))
            val forecastActive = activeProject == null &&
                activeSaved == null &&
                activeMore == null &&
                tab == Tab.Forecast
            if (!(tab == Tab.Settings && settingsSection != null)) {
            Header(
                title = activeBoard?.name ?: activeProject?.name ?: activeSaved?.name ?: activeMore?.label ?: tab.label,
                subtitle = when {
                    activeBoard != null -> "Board"
                    activeProject != null -> activeProject.folder
                        ?.let { snapshot?.db?.folders?.get(it)?.name }
                        ?: "Project"
                    activeSaved != null -> "Saved perspective"
                    else -> headerSubtitle(activeMore, tab, snapshot?.db)
                },
                onMenu = { scope.launch { drawer.open() } },
                onSearch = { search = true },
                sort = if (activeProject != null) projectSort else headerSort,
                onSort = when {
                    activeBoard != null -> null
                    activeProject != null -> { option: String ->
                        onPreferencesChange(preferences.withSort(projectKey!!, option))
                    }
                    sortable -> { option: String ->
                        onPreferencesChange(preferences.withSort(sortKey, option))
                    }
                    else -> null
                },
                group = if (activeSaved != null) activeSaved.groupBy else viewGroup,
                onGroup = if (activeBoard != null || !groupable || activeSaved != null) {
                    null
                } else {
                    { option: String -> onPreferencesChange(preferences.withGroup(sortKey, option)) }
                },
                groupOptions = if (activeProject != null) {
                    projectGroupOptions
                } else {
                    builtinGroupOptions
                },
                available = viewAvailable,
                onAvailable = if (activeBoard == null && filtersApply && activeProject == null) {
                    { enabled -> onPreferencesChange(preferences.withAvailable(sortKey, enabled)) }
                } else {
                    null
                },
                priority = viewPriority,
                onPriority = if (activeBoard == null && filtersApply) {
                    { value -> onPreferencesChange(preferences.withPriority(sortKey, value)) }
                } else {
                    null
                },
                onBack = if (activeBoard != null) {
                    { openBoardId = null }
                } else {
                    activeProject?.let { { project = null } }
                },
                selecting = selecting,
                onSelect = if (canSelect) {
                    {
                        if (selecting) {
                            selecting = false
                            selectedIds = emptySet()
                        } else {
                            selectedIds = emptySet()
                            selecting = true
                        }
                    }
                } else {
                    null
                },
                showMenuButton = tab != Tab.Settings,
                showSearchButton = tab != Tab.Settings && activeMore != MoreView.Nearby,
                showSubtitle = tab != Tab.Settings,
                plannedDates = preferences.forecastPlanned,
                onPlannedDatesChange = if (forecastActive) {
                    { enabled ->
                        onPreferencesChange(preferences.copy(forecastPlanned = enabled))
                    }
                } else {
                    null
                },
                forecastLatestStart = preferences.forecastLatestStart,
                onForecastLatestStartChange = if (forecastActive) {
                    { enabled ->
                        onPreferencesChange(preferences.copy(forecastLatestStart = enabled))
                    }
                } else {
                    null
                },
                forecastDueOnly = preferences.forecastDueOnly,
                onForecastDueOnlyChange = if (forecastActive) {
                    { enabled ->
                        onPreferencesChange(preferences.copy(forecastDueOnly = enabled))
                    }
                } else {
                    null
                },
                calendarEvents = preferences.calendarEvents,
                onCalendarEventsChange = if (forecastActive) {
                    { enabled ->
                        onPreferencesChange(preferences.copy(calendarEvents = enabled))
                    }
                } else {
                    null
                },
                onResetOptions = {
                    var next = preferences
                    if (activeProject != null) {
                        val key = projectKey!!
                        next = next.withSort(key, "manual").withPriority(key, "all")
                        if (groupable) next = next.withGroup(key, "none")
                    } else {
                        if (sortable) next = next.withSort(sortKey, "manual")
                        if (groupable && activeSaved == null) next = next.withGroup(sortKey, "none")
                        if (filtersApply) {
                            next = next.withAvailable(sortKey, false).withPriority(sortKey, "all")
                        }
                    }
                    if (forecastActive) {
                        next = next.copy(
                            forecastPlanned = true,
                            forecastLatestStart = false,
                            forecastDueOnly = false,
                            calendarEvents = false,
                        )
                    }
                    onPreferencesChange(next)
                },
            )
            }
            if (focusLabels.isNotEmpty()) {
                FocusBanner(
                    labels = focusLabels,
                    onEdit = { focusSheet = true },
                    onClear = {
                        onPreferencesChange(preferences.copy(focusTargets = emptyList()))
                    },
                )
            }
            if (offlineWarning && state.macPaired && !state.snapshot?.vault.blocksMacSync()) {
                OfflineNotice(onRetry = { scope.launch { repository.sync() } })
            }
            if (activeBoard != null && snapshot?.db != null) {
                BoardPage(
                    board = activeBoard,
                    db = snapshot.db,
                    repository = repository,
                    onOpenTask = { detail = it },
                    onToggleTask = { task -> complete(task, !task.completed) },
                    onDeleted = { openBoardId = null },
                    modifier = Modifier.weight(1f),
                )
            } else if (activeProject != null) {
                ProjectPage(
                    project = activeProject,
                    db = snapshot?.db,
                    sort = projectSort,
                    group = projectGroup,
                    priority = viewPriority,
                    showCompleted = projectShowCompleted,
                    availableOnly = projectAvailable,
                    swipeActions = preferences.swipeActions,
                    pending = state.pending,
                    onToggle = { task -> complete(task, !task.completed) },
                    onClick = { detail = it },
                    onTrash = trash,
                    onEdit = {
                        projectEditor = ProjectEditorTarget(activeProject, activeProject.folder)
                    },
                    onToggleCompleted = { enabled ->
                        onPreferencesChange(
                            preferences.withShowCompleted(projectKey!!, enabled),
                        )
                    },
                    onToggleAvailable = { enabled ->
                        onPreferencesChange(preferences.withAvailable(projectKey!!, enabled))
                    },
                    onStatus = {
                        scope.launch {
                            repository.setProjectStatus(
                                activeProject,
                                if (activeProject.status == "active") "on_hold" else "active",
                            )
                        }
                    },
                    onKind = {
                        val next = when (activeProject.kind) {
                            "parallel" -> "sequential"
                            "sequential" -> "single_actions"
                            else -> "parallel"
                        }
                        scope.launch {
                            repository.updateProject(
                                project = activeProject,
                                name = activeProject.name,
                                folder = activeProject.folder,
                                status = activeProject.status,
                                kind = next,
                            )
                        }
                    },
                    onReview = { scope.launch { repository.reviewProject(activeProject) } },
                    noteColors = preferences.noteColors,
                    onAddHeading = {
                        headingEditor = HeadingEditTarget(activeProject.id, null, "")
                    },
                    onRenameHeading = { heading ->
                        headingEditor = HeadingEditTarget(
                            activeProject.id,
                            heading,
                            heading.title,
                        )
                    },
                    onDeleteHeading = { heading ->
                        scope.launch {
                            repository.deleteHeading(activeProject.id, heading.id)
                            toasts.show(
                                message = "Heading “${heading.title}” deleted",
                                actionLabel = "Undo",
                                duration = SnackbarDuration.Long,
                                onAction = { scope.launch { repository.undo() } },
                            )
                        }
                    },
                    onMoveHeading = { heading, before ->
                        scope.launch {
                            repository.moveHeading(activeProject.id, heading.id, before)
                        }
                    },
                )
            } else if (activeSaved != null) {
                SavedPerspectiveView(
                    perspective = activeSaved,
                    snapshot = snapshot,
                    priority = viewPriority,
                    availableOnly = viewAvailable,
                    swipeActions = preferences.swipeActions,
                    pending = state.pending,
                    onToggle = { task -> complete(task, !task.completed) },
                    onClick = { detail = it },
                    onTrash = trash,
                    onProject = { item -> project = item },
                )
            } else if (activeMore != null) {
                val db = snapshot?.db
                if (db != null) {
                    MoreDestination(
                        view = activeMore,
                        db = db,
                        sort = currentSort,
                        priority = viewPriority,
                        availableOnly = viewAvailable,
                        group = viewGroup,
                        trashSwipe = preferences.trashSwipe,
                        pending = state.pending,
                        onTask = { task -> detail = task },
                        onToggle = { task -> complete(task, !task.completed) },
                        onRestore = { id ->
                            db.tasks[id]?.let { dto ->
                                scope.launch {
                                    repository.restore(dto)
                                    toasts.show(
                                        message = "Restored “${dto.title}”",
                                        actionLabel = "Undo",
                                        duration = SnackbarDuration.Long,
                                        onAction = { scope.launch { repository.undo() } },
                                    )
                                }
                            }
                        },
                        onPurge = { id ->
                            db.tasks[id]?.let { dto ->
                                scope.launch {
                                    repository.purge(id)
                                    toasts.show(
                                        message = "Deleted “${dto.title}” forever",
                                        actionLabel = "Undo",
                                        duration = SnackbarDuration.Long,
                                        onAction = { scope.launch { repository.undo() } },
                                    )
                                }
                            }
                        },
                        onReview = { projectItem ->
                            scope.launch { repository.reviewProject(projectItem) }
                        },
                        onRescheduleReview = { projectItem, date ->
                            scope.launch { repository.rescheduleReview(projectItem, date) }
                        },
                        onProject = { projectItem -> project = projectItem },
                        onUnarchive = { projectItem ->
                            scope.launch { repository.setProjectArchived(projectItem, false) }
                        },
                        onReopen = { projectItem ->
                            scope.launch { repository.setProjectStatus(projectItem, "active") }
                        },
                        onDeleteProject = { item ->
                            confirm = ConfirmRequest(
                                title = "Delete project?",
                                body = "“${item.name}” and its tasks move to Trash. You can restore them from Trash.",
                                confirmLabel = "Delete",
                            ) {
                                scope.launch { repository.deleteProject(item) }
                            }
                        },
                        onNewTag = { tagEditor = TagEditorTarget() },
                        onEditTag = { item -> tagEditor = TagEditorTarget(item, item.parent) },
                        onDeleteTag = { item ->
                            confirm = ConfirmRequest(
                                title = "Delete tag?",
                                body = "“#${item.name}” is removed from every task and project.",
                                confirmLabel = "Delete",
                            ) {
                                scope.launch { repository.deleteTag(item) }
                            }
                        },
                        onOpenTag = { item -> tagTasks = item },
                        nearbyMapKind = preferences.nearbyMapKind,
                        onNearbyMapKindChange = { kind ->
                            onPreferencesChange(preferences.copy(nearbyMapKind = kind))
                        },
                        onMapTouchChange = { mapTouching = it },
                        onSetHomeTag = { item ->
                            scope.launch {
                                repository.setHomeTag(item?.id)
                                if (item == null) {
                                    toasts.show(
                                        message = "Home tag cleared",
                                        duration = SnackbarDuration.Short,
                                    )
                                } else if (item.location == null) {
                                    toasts.show(
                                        message = "Add a location to use ${item.name} as home",
                                        duration = SnackbarDuration.Short,
                                    )
                                    tagEditor = TagEditorTarget(item, item.parent)
                                } else {
                                    toasts.show(
                                        message = "Home set to ${item.name}",
                                        duration = SnackbarDuration.Short,
                                    )
                                }
                            }
                        },
                        weekStartsMonday = preferences.weekStartsMonday,
                    )
                }
            } else when (tab) {
                Tab.Inbox -> InboxList(
                    db = snapshot?.db,
                    swipeActions = preferences.swipeActions,
                    children = children,
                    tasks = filterViewTasks(
                        snapshot?.db,
                        sortTasks(snapshot?.db?.inbox().orEmpty(), currentSort),
                        viewPriority,
                        viewAvailable,
                    ),
                    group = viewGroup,
                    sort = currentSort,
                    pending = state.pending,
                    onToggle = { task -> complete(task, !task.completed) },
                    onClick = { detail = it },
                    onTrash = trash,
                )
                Tab.Today -> TodayList(
                    db = snapshot?.db,
                    swipeActions = preferences.swipeActions,
                    children = children,
                    tasks = filterViewTasks(
                        snapshot?.db,
                        sortTasks(snapshot?.db?.today().orEmpty(), currentSort),
                        viewPriority,
                        viewAvailable,
                    ),
                    group = viewGroup,
                    sort = currentSort,
                    pending = state.pending,
                    onToggle = { task -> complete(task, !task.completed) },
                    onClick = { detail = it },
                    onTrash = trash,
                )
                Tab.Forecast -> ForecastScreen(
                    view = preferences.forecastView,
                    sort = currentSort,
                    priority = viewPriority,
                    availableOnly = viewAvailable,
                    dueOnly = preferences.forecastDueOnly,
                    planned = preferences.forecastPlanned,
                    latestStart = preferences.forecastLatestStart,
                    onViewChange = { onPreferencesChange(preferences.copy(forecastView = it)) },
                    snapshot = snapshot,
                    weekStartsMonday = preferences.weekStartsMonday,
                    swipeActions = preferences.swipeActions,
                    children = children,
                    pending = state.pending,
                    onToggle = { task -> complete(task, !task.completed) },
                    onClick = { detail = it },
                    onTrash = trash,
                    onProject = { item ->
                        moreView = null
                        savedPerspective = null
                        project = item
                    },
                    calendarEvents = preferences.calendarEvents,
                    calendarHidden = preferences.calendarHidden,
                    agendaPinned = preferences.agendaCalendarPinned,
                    onAgendaPinnedChange = { pinned ->
                        onPreferencesChange(preferences.copy(agendaCalendarPinned = pinned))
                    },
                )
                Tab.Browse -> BrowseList(
                    snapshot = snapshot,
                    onOpen = { project = it },
                    onOpenBoard = { openBoardId = it.id },
                    onNewBoard = { newBoardOpen = true },
                    onNewProject = { folder -> projectEditor = ProjectEditorTarget(null, folder) },
                    onNewFolder = { parent -> folderEditor = FolderEditorTarget(null, parent) },
                    onEditProject = { projectEditor = ProjectEditorTarget(it, it.folder) },
                    onArchiveProject = { item ->
                        scope.launch {
                            repository.setProjectArchived(item, true)
                            toasts.show(
                                message = "Archived “${item.name}”",
                                duration = SnackbarDuration.Short,
                            )
                        }
                    },
                    onDeleteProject = { item ->
                        confirm = ConfirmRequest(
                            title = "Delete project?",
                            body = "“${item.name}” and its tasks move to Trash. You can restore them from Trash.",
                            confirmLabel = "Delete",
                        ) {
                            scope.launch { repository.deleteProject(item) }
                        }
                    },
                    onEditFolder = { folderEditor = FolderEditorTarget(it, it.parent) },
                    onLockProject = { item -> lockItem("project", item.id, item.name) },
                    onLockFolder = { item -> lockItem("folder", item.id, item.name) },
                    hideLockedItems = preferences.hideLockedItems,
                    onDeleteFolder = { item ->
                        confirm = ConfirmRequest(
                            title = "Delete folder?",
                            body = "“${item.name}”, anything inside it, and its tasks move to Trash.",
                            confirmLabel = "Delete",
                        ) {
                            scope.launch { repository.deleteFolder(item) }
                        }
                    },
                )
                Tab.Settings -> SettingsScreen(
                    state = state,
                    section = settingsSection,
                    onSectionChange = { settingsSection = it },
                    theme = theme,
                    onThemeChange = onThemeChange,
                    preferences = preferences,
                    onPreferencesChange = onPreferencesChange,
                    librarySettings = snapshot?.db?.settings ?: dev.flowlist.android.data.SettingsDto(),
                    onLibrarySettings = { updated ->
                        scope.launch { repository.updateLibrarySettings(updated) }
                    },
                    onSync = { scope.launch { repository.sync() } },
                    onDisconnectMac = { scope.launch { repository.disconnectMac() } },
                    onConnect = { address, code ->
                        scope.launch { repository.pair(address, code) }
                    },
                    onConnectAny = { addresses, code ->
                        scope.launch { repository.pairAny(addresses, code) }
                    },
                    onMultiSyncRefresh = { scope.launch { repository.refreshMultiSync() } },
                    onMultiSyncInit = { scope.launch { repository.enableMultiSync() } },
                    onMultiSyncRun = { target, token, caCert, fingerprint ->
                        scope.launch { repository.runMultiSync(target, token, caCert, fingerprint) }
                    },
                    onMultiSyncCompact = { scope.launch { repository.compactMultiSyncLog() } },
                    onMultiSyncCompactStore = { target, token, caCert, fingerprint ->
                        scope.launch { repository.compactMultiSyncStore(target, token, caCert, fingerprint) }
                    },
                    onSaveAllPreference = { enabled ->
                        onPreferencesChange(preferences.copy(saveAllAttachments = enabled))
                    },
                    onRemoveAllSaved = {
                        onPreferencesChange(preferences.copy(saveAllAttachments = false))
                        scope.launch {
                            repository.removeAllSavedAttachments()
                            toasts.show(
                                message = "Offline attachment copies removed",
                                duration = SnackbarDuration.Short,
                            )
                        }
                    },
                    onExportLibrary = { format -> repository.exportLibrary(format) },
                    onImportLibrary = { text, format, merge ->
                        repository.importLibrary(text, format, merge)
                    },
                    onImportEmail = { bytes -> repository.importEmail(bytes) },
                    onRunCleanup = { projectDays, taskDays ->
                        repository.runArchiveCleanup(projectDays, taskDays)
                    },
                    onVaultUnlock = { passphrase -> repository.unlockVault(passphrase) },
                    onVaultUnlockRecovery = { code -> repository.unlockVaultRecovery(code) },
                    onVaultLockNow = { repository.lockVaultNow() },
                    onVaultRemoveLock = { repository.removeVaultLock() },
                    onVaultSetup = { vaultSetupOpen = true },
                    onVaultGetKey = { repository.vaultKeyForBiometric() },
                    onVaultUnlockWithKey = { key -> repository.unlockVaultWithKey(key) },
                )
            }
        }
            }
    }
    }
    }
    }

    previewTarget?.let { target ->
        AttachmentPreviewSheet(
            target = target,
            onOpen = {
                scope.launch { repository.openAttachment(target.path) }
            },
            onDismiss = { previewTarget = null },
        )
    }

    sharePrompt?.let { payload ->
        val label = when (payload) {
            is SharedPayload.Link -> payload.title?.takeIf { it.isNotBlank() } ?: payload.url
            is SharedPayload.File -> payload.name ?: "Shared file"
            is SharedPayload.Files ->
                if (payload.items.size == 1) payload.items.first().name ?: "Shared file"
                else "${payload.items.size} files"
            is SharedPayload.Text -> payload.text
            is SharedPayload.Email -> payload.subject
            is SharedPayload.EmailFile -> payload.name ?: "Shared email"
        }
        if (sharePicking) {
            ShareTaskPickerSheet(
                label = label,
                tasks = snapshot?.db?.taskViews().orEmpty(),
                onDismiss = {
                    sharePicking = false
                    sharePrompt = null
                },
                onPick = { task ->
                    sharePicking = false
                    sharePrompt = null
                    when (payload) {
                        is SharedPayload.Link -> scope.launch {
                            val dto = snapshot?.db?.tasks?.get(task.id)
                            if (dto != null) {
                                repository.addAttachmentLink(dto, payload.url, payload.title.orEmpty())
                                toasts.show(
                                    message = "Added link to “${task.title}”",
                                    duration = SnackbarDuration.Short,
                                )
                            }
                        }
                        is SharedPayload.File -> scope.launch {
                            toasts.show(
                                message = "Uploading “${payload.name ?: "file"}”…",
                                duration = SnackbarDuration.Short,
                            )
                            val path = repository.uploadSharedFile(payload.uri)
                            if (path == null) {
                                toasts.show(
                                    message = "Couldn't attach that file",
                                    duration = SnackbarDuration.Short,
                                )
                            } else {
                                repository.addAttachment(task.id, path)
                                toasts.show(
                                    message = "Attached to “${task.title}”",
                                    duration = SnackbarDuration.Short,
                                )
                            }
                        }
                        is SharedPayload.Files -> scope.launch {
                            val total = payload.items.size
                            toasts.show(
                                message = "Uploading $total files…",
                                duration = SnackbarDuration.Short,
                            )
                            val paths = payload.items.mapNotNull { file ->
                                repository.uploadSharedFile(file.uri)
                            }
                            if (paths.isEmpty()) {
                                toasts.show(
                                    message = "Couldn't attach those files",
                                    duration = SnackbarDuration.Short,
                                )
                            } else {
                                repository.addAttachments(task.id, paths)
                                toasts.show(
                                    message = if (paths.size == total) {
                                        "Attached ${paths.size} files to “${task.title}”"
                                    } else {
                                        "Attached ${paths.size} of $total files to “${task.title}”"
                                    },
                                    duration = SnackbarDuration.Short,
                                )
                            }
                        }
                        is SharedPayload.Text,
                        is SharedPayload.Email,
                        is SharedPayload.EmailFile -> Unit
                    }
                },
            )
        } else {
            ShareChoiceSheet(
                label = label,
                onNewTask = {
                    sharePrompt = null
                    when (payload) {
                        is SharedPayload.Link -> {
                            captureInitial = payload.title?.takeIf { it.isNotBlank() }
                                ?: android.net.Uri.parse(payload.url).host
                                ?: payload.url
                            captureNotes = ""
                            captureAttachments =
                                listOf(linkWithName(payload.url, payload.title.orEmpty()))
                            captureAttachmentLabel =
                                payload.title?.takeIf { it.isNotBlank() } ?: payload.url
                            capture = true
                        }
                        is SharedPayload.File -> scope.launch {
                            val title = payload.name
                                ?.substringBeforeLast('.', payload.name)
                                ?.takeIf { it.isNotBlank() }
                                ?: "Shared file"
                            val path = repository.uploadSharedFile(payload.uri)
                            if (path == null) {
                                toasts.show(
                                    message = "Couldn't attach that file",
                                    duration = SnackbarDuration.Short,
                                )
                            } else {
                                captureInitial = title
                                captureNotes = ""
                                captureAttachments = listOf(path)
                                captureAttachmentLabel = payload.name ?: path.substringAfterLast('/')
                                capture = true
                            }
                        }
                        is SharedPayload.Files -> scope.launch {
                            val paths = payload.items.mapNotNull { file ->
                                repository.uploadSharedFile(file.uri)
                            }
                            if (paths.isEmpty()) {
                                toasts.show(
                                    message = "Couldn't attach those files",
                                    duration = SnackbarDuration.Short,
                                )
                            } else {
                                val first = payload.items.firstOrNull()?.name
                                    ?.substringBeforeLast('.')
                                    ?.takeIf { it.isNotBlank() }
                                    ?: "Shared files"
                                captureInitial = if (paths.size == 1) first else "${paths.size} files"
                                captureNotes = ""
                                captureAttachments = paths
                                captureAttachmentLabel = if (paths.size == 1) {
                                    payload.items.firstOrNull()?.name ?: paths.first().substringAfterLast('/')
                                } else {
                                    "${paths.size} attachments"
                                }
                                capture = true
                            }
                        }
                        is SharedPayload.Text,
                        is SharedPayload.Email,
                        is SharedPayload.EmailFile -> Unit
                    }
                },
                onExisting = { sharePicking = true },
                onDismiss = { sharePrompt = null },
            )
        }
    }

    detail?.let { taskView ->
        val db = snapshot?.db
        val dto = db?.tasks?.get(taskView.id)
        if (dto != null) {
            TaskEditSheet(
                task = dto,
                projects = db.projects.values.toList(),
                folders = db.folders.values.toList(),
                tags = db.tags.values.toList(),
                settings = db.settings,
                effectiveDue = db.effectiveDue(dto),
                effectiveDefer = db.effectiveDefer(dto),
                effectivePlanned = db.effectivePlanned(dto),
                subtasks = db.orderedChildTasks(taskView.id),
                moveTargets = db.tasks.values
                    .filter { it.isActive && it.parent == null && it.id != taskView.id }
                    .sortedBy { it.title.lowercase() },
                pending = taskView.id in state.pending,
                weekStartsMonday = preferences.weekStartsMonday,
                defaultTimeMinutes = preferences.defaultTimeMinutes,
                noteTextSize = preferences.noteTextSize,
                noteColors = preferences.noteColors,
                onNoteTextSizeChange = { size ->
                    onPreferencesChange(
                        preferences.copy(noteTextSize = size.coerceIn(12, 22)),
                    )
                },
                onDismiss = { detail = null },
                onSave = { edit ->
                    detail = null
                    scope.launch {
                        repository.update(dto, edit)
                        toasts.show(
                            message = "Saved “${edit.title}”",
                            duration = SnackbarDuration.Short,
                        )
                    }
                },
                savedAttachments = state.savedAttachments,
                onCreateProject = { name ->
                    scope.launch { repository.createProject(name, null) }
                },
                onCreateTag = { name ->
                    scope.launch { repository.createTag(name, null) }
                },
                boards = db.boards.values.toList(),
                taskBoardNames = db.boardsContainingTask(dto.id).map { it.name },
                onAddToBoard = { boardId, columnId ->
                    val board = db.boards[boardId]
                    val column = board?.columns?.firstOrNull { it.id == columnId }
                    if (board != null && column != null) {
                        scope.launch { repository.addTaskToBoard(board, dto, column) }
                    }
                },
                onAddAttachment = { attachmentPicker.launch("*/*") },
                onSaveAttachment = { path ->
                    scope.launch {
                        val saved = repository.saveAttachmentForOffline(path)
                        toasts.show(
                            message = if (saved) {
                                "Saved for offline"
                            } else {
                                "Couldn't save the attachment"
                            },
                            duration = SnackbarDuration.Short,
                        )
                    }
                },
                onRemoveSavedAttachment = { path ->
                    scope.launch { repository.removeSavedAttachment(path) }
                },
                onOpenAttachment = { path ->
                    scope.launch {
                        if (!repository.openAttachment(path)) {
                            toasts.show(
                                message = "Couldn't open that attachment",
                                duration = SnackbarDuration.Short,
                            )
                        }
                    }
                },
                onPreviewAttachment = { path ->
                    scope.launch {
                        val file = repository.attachmentFile(path)
                        if (file == null) {
                            toasts.show(
                                message = "Couldn't load that attachment",
                                duration = SnackbarDuration.Short,
                            )
                        } else {
                            previewTarget = PreviewTarget(path, file)
                        }
                    }
                },
                onRemoveAttachment = { path ->
                    scope.launch { repository.removeAttachment(dto.id, path) }
                },
                onAddSubtask = { title ->
                    scope.launch { repository.addSubtask(dto, title) }
                },
                onToggleSubtask = { child, completed ->
                    scope.launch { repository.complete(child.id, completed) }
                },
                onMoveSubtask = { child, parent ->
                    scope.launch { repository.moveSubtask(child, parent) }
                },
                onDeleteSubtask = { child ->
                    scope.launch {
                        val removed = repository.delete(child.id)
                        toasts.show(
                            message = "Moved “${child.title}” to Trash",
                            actionLabel = "Undo",
                            duration = SnackbarDuration.Long,
                            onAction = { if (removed != null) repository.restore(removed) },
                        )
                    }
                },
                onReorderSubtasks = { ordered ->
                    scope.launch { repository.reorderSubtasks(dto.id, ordered) }
                },
                onAddLink = { url, name ->
                    scope.launch { repository.addAttachmentLink(dto, url, name) }
                },
                onRenameLink = { original, url, name ->
                    scope.launch { repository.renameAttachmentLink(dto, original, url, name) }
                },
                onChecklist = { item, completed ->
                    scope.launch { repository.toggleChecklist(dto, item.id, completed) }
                },
                onAddChecklist = { title ->
                    scope.launch { repository.addChecklist(dto, title) }
                },
                onDeleteChecklist = { item ->
                    scope.launch { repository.deleteChecklist(dto, item) }
                },
                onMoveChecklist = { item, to ->
                    scope.launch { repository.moveChecklist(dto, item, to) }
                },
                onDeleteSeries = {
                    detail = null
                    scope.launch { repository.deleteSeries(dto) }
                },
                onComplete = {
                    complete(taskView, !taskView.completed)
                    detail = null
                },
                onConvertToProject = {
                    detail = null
                    val folder = taskView.projectId
                        ?.let { id -> db.projects[id]?.folder }
                    scope.launch {
                        repository.convertToProject(taskView)
                        val created = repository.state.value.snapshot?.db?.projects
                            ?.values
                            ?.firstOrNull {
                                it.name == taskView.title && it.folder == folder
                            }
                        if (created != null) {
                            tab = Tab.Browse
                            moreView = null
                            savedPerspective = null
                            project = created
                        }
                        toasts.show(
                            message = "Converted “${taskView.title}” to a project",
                            actionLabel = "Undo",
                            duration = SnackbarDuration.Long,
                            onAction = { scope.launch { repository.undo() } },
                        )
                    }
                },
                onDelete = {
                    trash(taskView)
                    detail = null
                },
            )
        }
        }
    }

    if (dueNowIds.isNotEmpty()) {
        val dueNowTasks = dueNowIds.mapNotNull { id ->
            snapshot?.db?.let { db -> dueTaskView(db, id, state.pending) }
        }
        DueNowDialog(
            tasks = dueNowTasks,
            noteColors = preferences.noteColors,
            onDismiss = { dueNowIds = emptyList() },
            onToggle = { task -> complete(task, !task.completed) },
        )
    }

    if (movePickerOpen) {
        val db = snapshot?.db
        val projects = db?.projects?.values
            ?.filter { !it.isArchived && it.isOpen }
            ?.toList()
            .orEmpty()
        ProjectPickerSheet(
            title = if (movePickerIds.size == 1) "Move task" else "Move ${movePickerIds.size} tasks",
            projects = projects,
            folders = db?.folders?.values?.toList().orEmpty(),
            markSelected = false,
            onDismiss = {
                movePickerOpen = false
                movePickerIds = emptyList()
            },
            onPick = { id ->
                movePickerOpen = false
                val ids = movePickerIds
                if (id == null) {
                    movePickerIds = emptyList()
                    closeSelection()
                    moveSelectedTasks(ids, null, null, null)
                } else {
                    val chosen = db?.projects?.get(id)
                    if (chosen != null && chosen.headings.isNotEmpty()) {
                        moveHeadingProject = chosen
                    } else {
                        movePickerIds = emptyList()
                        closeSelection()
                        moveSelectedTasks(ids, id, null, chosen?.name)
                    }
                }
            },
        )
    }

    moveHeadingProject?.let { chosen ->
        HeadingPickerSheet(
            title = "Heading in “${chosen.name}”",
            headings = chosen.headings,
            onDismiss = {
                moveHeadingProject = null
                movePickerIds = emptyList()
            },
            onPick = { headingId ->
                moveHeadingProject = null
                val ids = movePickerIds
                movePickerIds = emptyList()
                closeSelection()
                moveSelectedTasks(ids, chosen.id, headingId, chosen.name)
            },
        )
    }

    if (batchEditing) {
        BatchEditSheet(
            count = selectedIds.size,
            projects = snapshot?.db?.projects?.values?.toList().orEmpty(),
            folders = snapshot?.db?.folders?.values?.toList().orEmpty(),
            tags = snapshot?.db?.tags?.values?.toList().orEmpty(),
            weekStartsMonday = preferences.weekStartsMonday,
            defaultTimeMinutes = preferences.defaultTimeMinutes,
            onDismiss = { batchEditing = false },
            onApply = { edit ->
                val ids = selectedIds.toList()
                closeSelection()
                if (ids.isNotEmpty()) {
                    scope.launch {
                        repository.batchUpdate(ids, edit)
                        toasts.show(
                            message = "Edited ${taskCount(ids.size)}",
                            actionLabel = "Undo",
                            duration = SnackbarDuration.Long,
                            onAction = { repository.undo() },
                        )
                    }
                }
            },
        )
    }

    headingEditor?.let { target ->
        HeadingPromptDialog(
            initial = target.title,
            isEdit = target.heading != null,
            onDismiss = { headingEditor = null },
            onSave = { title ->
                val edit = target
                headingEditor = null
                scope.launch {
                    if (edit.heading == null) {
                        repository.createHeading(edit.projectId, title)
                        toasts.show(
                            message = "Heading “${title.trim()}” added",
                            actionLabel = "Undo",
                            duration = SnackbarDuration.Long,
                            onAction = { scope.launch { repository.undo() } },
                        )
                    } else {
                        repository.renameHeading(edit.projectId, edit.heading.id, title)
                    }
                }
            },
        )
    }

    vaultLockTarget?.let { target ->
        VaultPassphraseDialog(
            title = "Lock ${target.kind}",
            name = target.name,
            intro = "Choose a passphrase for the encrypted vault. You can add a one-time recovery key next.",
            showNamesOption = true,
            onSubmit = { passphrase, showNames ->
                repository.prepareVaultLock(target.kind, target.id, passphrase, showNames)
            },
            onDismiss = { vaultLockTarget = null },
            onPrepared = { recoveryKey, showNames ->
                vaultLockTarget = null
                vaultRecoveryPrompt = VaultRecoveryPrompt(target, recoveryKey, showNames)
            },
        )
    }
    if (vaultSetupOpen) {
        VaultPassphraseDialog(
            title = "Set up vault",
            name = null,
            intro = "Choose a passphrase. Locking folders or projects is then one tap, and a one-time recovery key comes next.",
            showNamesOption = false,
            onSubmit = { passphrase, _ -> repository.prepareVaultSetup(passphrase) },
            onDismiss = { vaultSetupOpen = false },
            onPrepared = { recoveryKey, _ ->
                vaultSetupOpen = false
                vaultRecoveryPrompt = VaultRecoveryPrompt(null, recoveryKey, false)
            },
        )
    }
    vaultRecoveryPrompt?.let { prompt ->
        val target = prompt.target
        VaultRecoveryDialog(
            target = target,
            recoveryKey = prompt.recoveryKey,
            onCancel = {
                vaultRecoveryPrompt = null
                scope.launch {
                    if (target == null) repository.cancelVaultSetup() else repository.cancelVaultLock()
                }
            },
            onConfirm = {
                vaultRecoveryPrompt = null
                scope.launch {
                    val error = if (target == null) {
                        repository.commitVaultSetup()
                    } else {
                        repository.commitVaultLock()
                    }
                    toasts.show(
                        message = error ?: if (target == null) {
                            "Vault set up"
                        } else {
                            "Locked “${target.name}”"
                        },
                        duration = SnackbarDuration.Short,
                    )
                }
            },
        )
    }

    if (newBoardOpen) {
        BoardEditSheet(
            board = null,
            db = snapshot?.db,
            onDismiss = { newBoardOpen = false },
            onSave = { name, description, filter, swimlaneBy, cardFields ->
                newBoardOpen = false
                scope.launch {
                    repository.createBoard(
                        name,
                        description,
                        filter,
                        swimlaneBy = swimlaneBy,
                        cardFields = cardFields,
                    )
                }
            },
        )
    }

    projectEditor?.let { target ->
        val editing = target.project
        ProjectEditorSheet(
            target = target,
            folders = snapshot?.db?.folders?.values?.toList().orEmpty(),
            tags = snapshot?.db?.tags?.values?.toList().orEmpty(),
            settings = snapshot?.db?.settings ?: dev.flowlist.android.data.SettingsDto(),
            weekStartsMonday = preferences.weekStartsMonday,
            defaultTimeMinutes = preferences.defaultTimeMinutes,
            noteTextSize = preferences.noteTextSize,
            noteColors = preferences.noteColors,
            onNoteTextSizeChange = { size ->
                onPreferencesChange(
                    preferences.copy(noteTextSize = size.coerceIn(12, 22)),
                )
            },
            onUploadAttachment = { uri -> repository.uploadSharedFile(uri) },
            savedAttachments = state.savedAttachments,
            onOpenAttachment = { path ->
                scope.launch {
                    if (!repository.openAttachment(path)) {
                        toasts.show(
                            message = "Couldn't open that attachment",
                            duration = SnackbarDuration.Short,
                        )
                    }
                }
            },
            defaultReviewDays = snapshot?.db?.settings?.defaultReviewDays ?: 7,
            onDismiss = { projectEditor = null },
            onSave = { name, folder, status, kind, notes, reviewDays, icon, fullscreen, completeWithLastAction, archived, due, defer, planned, tagIds, attachmentPaths, alerts, removedNotifications, customNotifications ->
                projectEditor = null
                scope.launch {
                    if (editing == null) {
                        repository.createProject(
                            name,
                            folder,
                            kind,
                            notes,
                            reviewDays,
                            icon,
                            fullscreen,
                            completeWithLastAction,
                            due = due,
                            defer = defer,
                            planned = planned,
                            tags = tagIds,
                            attachments = attachmentPaths,
                            alerts = alerts,
                            removedNotifications = removedNotifications,
                            customNotifications = customNotifications,
                            archived = archived,
                        )
                    } else {
                        repository.updateProject(
                            editing,
                            name,
                            folder,
                            status,
                            kind,
                            notes,
                            reviewDays,
                            icon,
                            fullscreen,
                            completeWithLastAction,
                            archived,
                            due = due,
                            defer = defer,
                            planned = planned,
                            tags = tagIds,
                            attachments = attachmentPaths,
                            alerts = alerts,
                            removedNotifications = removedNotifications,
                            customNotifications = customNotifications,
                        )
                    }
                }
            },
            onDelete = editing?.let { item ->
                {
                    projectEditor = null
                    confirm = ConfirmRequest(
                        title = "Delete project?",
                        body = "“${item.name}” and its tasks move to Trash.",
                        confirmLabel = "Delete",
                    ) {
                        scope.launch { repository.deleteProject(item) }
                    }
                }
            },
        )
    }

    folderEditor?.let { target ->
        val editing = target.folder
        FolderEditorDialog(
            target = target,
            folders = snapshot?.db?.folders?.values?.toList().orEmpty(),
            onDismiss = { folderEditor = null },
            onSave = { name, parent, fullscreen ->
                folderEditor = null
                scope.launch {
                    if (editing == null) {
                        repository.createFolder(name, parent, fullscreen)
                    } else {
                        repository.updateFolder(editing, name, parent)
                    }
                }
            },
            onDelete = editing?.let { item ->
                {
                    folderEditor = null
                    confirm = ConfirmRequest(
                        title = "Delete folder?",
                        body = "“${item.name}”, anything inside it, and its tasks move to Trash.",
                        confirmLabel = "Delete",
                    ) {
                        scope.launch { repository.deleteFolder(item) }
                    }
                }
            },
        )
    }

    tagEditor?.let { target ->
        val editing = target.tag
        val homeTagId = snapshot?.db?.settings?.homeTag
        TagEditorDialog(
            target = target,
            tags = snapshot?.db?.tags?.values?.toList().orEmpty(),
            isHome = editing != null && editing.id == homeTagId,
            onHomeChange = editing?.let { item ->
                { makeHome ->
                    scope.launch {
                        repository.setHomeTag(if (makeHome) item.id else null)
                        toasts.show(
                            message = if (makeHome) {
                                "Home set to ${item.name}"
                            } else {
                                "Home tag cleared"
                            },
                            duration = SnackbarDuration.Short,
                        )
                    }
                }
            },
            onDismiss = { tagEditor = null },
            onSave = { name, parent, location, status ->
                tagEditor = null
                scope.launch {
                    if (editing == null) {
                        repository.createTag(name, parent, location, status)
                    } else {
                        repository.updateTag(editing, name, parent, location, status)
                    }
                }
            },
            onDelete = editing?.let { item ->
                {
                    tagEditor = null
                    confirm = ConfirmRequest(
                        title = "Delete tag?",
                        body = "“#${item.name}” is removed from every task and project.",
                        confirmLabel = "Delete",
                    ) {
                        scope.launch { repository.deleteTag(item) }
                    }
                }
            },
        )
    }

    perspectiveEditor?.let { target ->
        val editing = target.perspective
        PerspectiveEditorSheet(
            target = target,
            projects = snapshot?.db?.projects?.values?.toList().orEmpty(),
            tags = snapshot?.db?.tags?.values?.toList().orEmpty(),
            folders = snapshot?.db?.folders?.values?.toList().orEmpty(),
            rememberedTab = editing?.let { preferences.perspectiveTabs[it.id] },
            onTabChange = { tab ->
                if (editing != null) {
                    onPreferencesChange(
                        preferences.copy(
                            perspectiveTabs = preferences.perspectiveTabs + (editing.id to tab),
                        ),
                    )
                }
            },
            onDismiss = { perspectiveEditor = null },
            onSave = { draft ->
                perspectiveEditor = null
                val savedFilter = draft.customFilter ?: draft.toFilter()
                // Keep an open view in step with the edit; the sync reply is
                // authoritative but arrives a beat later.
                if (editing != null && savedPerspective?.id == editing.id) {
                    savedPerspective = editing.copy(
                        name = draft.name,
                        filter = savedFilter,
                        groupBy = draft.group,
                        sort = draft.sort,
                        projectGroupBy = draft.projectGroupBy,
                        projectSort = draft.projectSort,
                        showCompleted = draft.showCompleted,
                        pinned = draft.pinned,
                        icon = draft.icon,
                        description = draft.description,
                    )
                }
                scope.launch {
                    repository.savePerspective(
                        id = editing?.id.orEmpty(),
                        name = draft.name,
                        filter = savedFilter,
                        groupBy = draft.group,
                        sort = draft.sort,
                        projectGroupBy = draft.projectGroupBy,
                        projectSort = draft.projectSort,
                        showCompleted = draft.showCompleted,
                        pinned = draft.pinned,
                        position = editing?.position ?: 0,
                        icon = draft.icon,
                        description = draft.description,
                    )
                }
            },
            onDelete = editing?.let { item ->
                {
                    perspectiveEditor = null
                    confirm = ConfirmRequest(
                        title = "Delete perspective?",
                        body = "“${item.name}” is removed from the drawer.",
                        confirmLabel = "Delete",
                    ) {
                        if (savedPerspective?.id == item.id) savedPerspective = null
                        scope.launch { repository.deletePerspective(item) }
                    }
                }
            },
        )
    }

    confirm?.let { request ->
        ConfirmDialog(
            title = request.title,
            body = request.body,
            confirmLabel = request.confirmLabel,
            onConfirm = {
                confirm = null
                request.action()
            },
            onDismiss = { confirm = null },
        )
    }

    if (search) {
        val searchDb = snapshot?.db
        val viewTasks = when {
            searchDb == null -> null
            project != null -> {
                val ids = searchDb.projectTaskIds(
                    project!!.id,
                    includeCompleted = true,
                )
                searchDb.taskViews(
                    includeCompleted = true,
                    includeArchived = project!!.isArchived,
                ).filter { it.id in ids }
            }
            savedPerspective != null -> {
                val ids = matchingPerspectiveTaskIds(searchDb, savedPerspective!!)
                searchDb.taskViews(includeCompleted = savedPerspective!!.showCompleted)
                    .filter { it.id in ids }
            }
            moreView == MoreView.Flagged -> searchDb.flaggedTasks()
            moreView == MoreView.Completed -> searchDb.completedTasks()
            moreView == MoreView.Changed -> searchDb.changedTasks()
            moreView == MoreView.Attachments -> searchDb.attachmentTasks()
            moreView == MoreView.Trash -> searchDb.trashedTasks()
            moreView == MoreView.Priorities -> searchDb.priorityGroups().flatMap { it.second }
            moreView != null -> null
            tab == Tab.Inbox -> searchDb.inbox()
            tab == Tab.Today -> searchDb.today()
            tab == Tab.Forecast -> {
                val (tagged, flagged) = searchDb.forecastUndated()
                searchDb.forecastTaskDays(false, true).values.flatten()
                    .distinctBy { it.id } + tagged + flagged
            }
            else -> null
        }
        SearchSheet(
            db = searchDb ?: dev.flowlist.android.data.Db(),
            pending = state.pending,
            viewTaskIds = viewTasks?.map { it.id }?.toSet(),
            viewName = when {
                project != null -> project?.name
                savedPerspective != null -> savedPerspective?.name
                moreView != null -> moreView?.label
                else -> tab.label
            },
            onDismiss = { search = false },
            onToggle = { task -> complete(task, !task.completed) },
            onClick = { task ->
                search = false
                detail = task
            },
            onProject = { projectItem ->
                search = false
                moreView = null
                savedPerspective = null
                project = projectItem
                tab = Tab.Browse
            },
            onFolder = {
                search = false
                tab = Tab.Browse
            },
            onTag = { tag ->
                search = false
                tagTasks = tag
            },
            onPerspective = { perspective ->
                search = false
                savedPerspective = perspective
                moreView = null
            },
            onBulkComplete = { ids ->
                search = false
                scope.launch {
                    val changed = repository.completeMany(ids, true)
                    if (changed) {
                        toasts.show(
                            message = "Completed ${taskCount(ids.size)}",
                            actionLabel = "Undo",
                            duration = SnackbarDuration.Long,
                            onAction = { repository.completeMany(ids, false) },
                        )
                    }
                }
            },
            onBulkTrash = { ids ->
                search = false
                scope.launch {
                    val removed = repository.deleteMany(ids)
                    toasts.show(
                        message = "Moved ${taskCount(ids.size)} to Trash",
                        actionLabel = "Undo",
                        duration = SnackbarDuration.Long,
                        onAction = { repository.restoreMany(removed) },
                    )
                }
            },
        )
    }

    tagTasks?.let { tag ->
        TagTasksSheet(
            tag = tag,
            tasks = snapshot?.db?.tasksForTag(tag.id).orEmpty(),
            pending = state.pending,
            onToggle = { task -> complete(task, !task.completed) },
            onClick = { task ->
                tagTasks = null
                detail = task
            },
            onDismiss = { tagTasks = null },
        )
    }



    if (capture) {
        CaptureSheet(
            initialText = captureInitial,
            initialNotes = captureNotes,
            attachmentLabel = captureAttachmentLabel,
            destination = project?.name
                ?: captureProject?.let { snapshot?.db?.projects?.get(it)?.name }
                ?: "Inbox",
            onDismiss = {
                capture = false
                captureProject = null
                captureAttachments = emptyList()
                captureAttachmentLabel = null
                captureNotes = ""
            },
            onAdd = { text, fullscreen, notes ->
                capture = false
                val captureInto = captureProject
                captureProject = null
                val attachments = captureAttachments
                captureAttachments = emptyList()
                captureAttachmentLabel = null
                captureNotes = ""
                if (preferences.haptics) {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                }
                scope.launch {
                    val task = if (attachments.isEmpty()) {
                        repository.capture(text, captureInto, notes)
                    } else {
                        repository.captureShared(text, attachments, notes).also { created ->
                            if (created != null) {
                                val label = if (attachments.size == 1) {
                                    "with its attachment"
                                } else {
                                    "with ${attachments.size} attachments"
                                }
                                toasts.show(
                                    message = "Added “${created.title}” $label",
                                    duration = SnackbarDuration.Short,
                                )
                            }
                        }
                    }
                    if (fullscreen && task != null) {
                        repository.setFullscreenReminder(task, true)
                    }
                }
            },
        )
    }

    if (focusSheet) {
        fullSnapshot?.db?.let { focusDb ->
            FocusSheet(
                db = focusDb,
                selected = validFocusTargets.toSet(),
                onApply = { targets ->
                    focusSheet = false
                    onPreferencesChange(preferences.copy(focusTargets = targets))
                },
                onClear = {
                    focusSheet = false
                    onPreferencesChange(preferences.copy(focusTargets = emptyList()))
                },
                onDismiss = { focusSheet = false },
            )
        }
    }

    state.syncChoice?.let { choice ->
        SyncChoiceDialog(
            choice = choice,
            error = state.error,
            syncing = state.syncing,
            onMerge = { scope.launch { repository.resolveSyncChoice(SyncChoiceAction.Merge) } },
            onUseMac = { scope.launch { repository.resolveSyncChoice(SyncChoiceAction.UseMac) } },
            onUsePhone = { scope.launch { repository.resolveSyncChoice(SyncChoiceAction.UsePhone) } },
        )
    }
}

@Composable
private fun SyncChoiceDialog(
    choice: SyncChoice,
    error: String?,
    syncing: Boolean,
    onMerge: () -> Unit,
    onUseMac: () -> Unit,
    onUsePhone: () -> Unit,
) {
    val colors = flow
    AlertDialog(
        onDismissRequest = {},
        title = { Text("Sync these libraries?") },
        text = {
            Column {
                Text(
                    text = "This phone has ${choice.localItems} items and the Mac has ${choice.macItems}. Choose how to combine them. The phone keeps working offline either way.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                )
                Spacer(modifier = Modifier.height(12.dp))
                SyncChoiceOption(
                    title = "Merge both libraries",
                    detail = "Adds what each side is missing. Recommended.",
                    enabled = !syncing,
                    onClick = onMerge,
                )
                Spacer(modifier = Modifier.height(8.dp))
                SyncChoiceOption(
                    title = "Use the Mac library on this phone",
                    detail = "Replaces this phone's library with the Mac's.",
                    enabled = !syncing,
                    onClick = onUseMac,
                )
                Spacer(modifier = Modifier.height(8.dp))
                SyncChoiceOption(
                    title = "Use this phone's library on the Mac",
                    detail = "Replaces the Mac's library with this phone's.",
                    enabled = !syncing,
                    onClick = onUsePhone,
                )
                if (syncing) {
                    Spacer(modifier = Modifier.height(10.dp))
                    Text(
                        text = "Syncing…",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                    )
                }
                if (error != null) {
                    Spacer(modifier = Modifier.height(10.dp))
                    Text(
                        text = error,
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.danger,
                    )
                }
            }
        },
        confirmButton = {},
        containerColor = colors.sheet,
    )
}

@Composable
private fun SyncChoiceOption(
    title: String,
    detail: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val colors = flow
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(FlowSmallCardShape)
            .background(colors.card)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
            color = if (enabled) colors.ink else colors.faint,
        )
        Text(
            text = detail,
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
        )
    }
}

@Composable
private fun SelectionAction(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    description: String,
    tint: androidx.compose.ui.graphics.Color,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(38.dp)
            .clip(CircleShape)
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = description,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun SelectionBar(
    count: Int,
    trashMode: Boolean,
    reopenMode: Boolean,
    canSelectAll: Boolean,
    onClose: () -> Unit,
    onSelectAll: () -> Unit,
    onComplete: () -> Unit,
    onTrash: () -> Unit,
    onPurge: () -> Unit,
    onBatchEdit: (() -> Unit)? = null,
    onMove: (() -> Unit)? = null,
) {
    val colors = flow
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(start = 12.dp, end = 12.dp, bottom = 10.dp),
    ) {
    Surface(
        shape = RoundedCornerShape(26.dp),
        color = colors.sheet,
        tonalElevation = 0.dp,
        shadowElevation = 6.dp,
        border = BorderStroke(1.dp, colors.hairline),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SelectionAction(
                icon = Icons.Rounded.Close,
                description = "Cancel selection",
                tint = colors.ink,
                enabled = true,
                onClick = onClose,
            )
            Text(
                text = if (count == 1) "1 selected" else "$count selected",
                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                color = colors.ink,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (canSelectAll) {
                TextButton(onClick = onSelectAll, contentPadding = PaddingValues(horizontal = 8.dp)) {
                    Text("Select all", color = colors.accent, maxLines = 1)
                }
            }
            if (trashMode) {
                SelectionAction(
                    icon = Icons.Rounded.DeleteForever,
                    description = "Delete forever",
                    tint = if (count > 0) colors.danger else colors.faint,
                    enabled = count > 0,
                    onClick = onPurge,
                )
            } else {
                if (onMove != null) {
                    SelectionAction(
                        icon = Icons.Outlined.DriveFileMove,
                        description = "Move selected tasks",
                        tint = if (count > 0) colors.accent else colors.faint,
                        enabled = count > 0,
                        onClick = onMove,
                    )
                }
                if (onBatchEdit != null) {
                    SelectionAction(
                        icon = Icons.Outlined.Edit,
                        description = "Edit selected tasks",
                        tint = if (count > 0) colors.accent else colors.faint,
                        enabled = count > 0,
                        onClick = onBatchEdit,
                    )
                }
                SelectionAction(
                    icon = if (reopenMode) Icons.Rounded.Undo else Icons.Rounded.CheckCircle,
                    description = if (reopenMode) "Reopen" else "Complete",
                    tint = if (count > 0) colors.success else colors.faint,
                    enabled = count > 0,
                    onClick = onComplete,
                )
                SelectionAction(
                    icon = Icons.Rounded.Delete,
                    description = "Trash",
                    tint = if (count > 0) colors.danger else colors.faint,
                    enabled = count > 0,
                    onClick = onTrash,
                )
            }
        }
    }
    }
}

@Composable
private fun SavedPerspectiveRow(
    item: PerspectiveDto,
    count: Int,
    showCount: Boolean = true,
    onOpen: () -> Unit,
    onEdit: () -> Unit,
    onTogglePin: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = flow
    var menu by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(16.dp)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .clickable(onClick = onOpen)
                .padding(start = 8.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(RoundedCornerShape(11.dp))
                    .background(colors.field),
                contentAlignment = Alignment.Center,
            ) {
                PerspectiveGlyph(
                    icon = item.icon,
                    pinned = item.pinned,
                    tint = if (item.pinned) colors.accent else colors.ink.copy(alpha = 0.65f),
                    modifier = Modifier.size(19.dp),
                )
            }
            Spacer(modifier = Modifier.width(11.dp))
            Text(
                text = item.name,
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.W500),
                color = colors.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (showCount) {
                if (count > 0) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(50))
                            .background(colors.field)
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text(
                            text = "$count",
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.faint,
                        )
                    }
                } else {
                    Icon(
                        imageVector = Icons.Rounded.Check,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
            Spacer(modifier = Modifier.width(6.dp))
        }
        Box {
            IconButton(onClick = { menu = true }, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = Icons.Rounded.MoreVert,
                    contentDescription = "Perspective actions",
                    tint = colors.faint,
                    modifier = Modifier.size(18.dp),
                )
            }
            DropdownMenu(
                expanded = menu,
                onDismissRequest = { menu = false },
                containerColor = colors.raised,
            ) {
                DropdownMenuItem(
                    text = {
                        Text(if (item.pinned) "Unpin from top" else "Pin to top")
                    },
                    onClick = {
                        menu = false
                        onTogglePin()
                    },
                )
                DropdownMenuItem(
                    text = { Text("Edit perspective") },
                    onClick = {
                        menu = false
                        onEdit()
                    },
                )
                DropdownMenuItem(
                    text = { Text("Delete perspective", color = colors.danger) },
                    onClick = {
                        menu = false
                        onDelete()
                    },
                )
            }
        }
    }
}

@Composable
private fun TabletRail(
    tab: Tab,
    more: MoreView?,
    savedPerspective: PerspectiveDto?,
    perspectives: List<Perspective>,
    savedPerspectives: List<PerspectiveDto>,
    onSaved: (PerspectiveDto) -> Unit,
    onPerspective: (Perspective) -> Unit,
    onSettings: () -> Unit,
) {
    val colors = flow
    NavigationRail(
        modifier = Modifier.fillMaxHeight(),
        containerColor = Color.Transparent,
    ) {
        Spacer(modifier = Modifier.height(8.dp))
        perspectives.forEach { item ->
            val selected = savedPerspective == null && (
                (item.tab != null && more == null && tab == item.tab) ||
                    (item.more != null && more == item.more)
                )
            NavigationRailItem(
                selected = selected,
                onClick = { onPerspective(item) },
                icon = {
                    Icon(
                        imageVector = item.icon,
                        contentDescription = item.label,
                        modifier = Modifier.size(21.dp),
                    )
                },
                label = {
                    Text(item.label, style = MaterialTheme.typography.labelSmall)
                },
                alwaysShowLabel = true,
                colors = NavigationRailItemDefaults.colors(
                    selectedIconColor = colors.accent,
                    selectedTextColor = colors.accent,
                    unselectedIconColor = colors.faint,
                    unselectedTextColor = colors.faint,
                    indicatorColor = Color.Transparent,
                ),
            )
        }
        if (savedPerspectives.isNotEmpty()) {
            Text(
                text = "SAVED",
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.6.sp,
                color = colors.faint,
                modifier = Modifier.padding(start = 12.dp, top = 14.dp, bottom = 4.dp),
            )
            savedPerspectives.forEach { item ->
                NavigationRailItem(
                    selected = savedPerspective?.id == item.id,
                    onClick = { onSaved(item) },
                    icon = {
                        PerspectiveGlyph(
                            icon = item.icon,
                            pinned = item.pinned,
                            tint = if (savedPerspective?.id == item.id) colors.accent else colors.faint,
                            modifier = Modifier.size(21.dp),
                        )
                    },
                    label = {
                        Text(
                            text = item.name,
                            style = MaterialTheme.typography.labelSmall,
                            maxLines = 1,
                        )
                    },
                    alwaysShowLabel = true,
                    colors = NavigationRailItemDefaults.colors(
                        selectedIconColor = colors.accent,
                        selectedTextColor = colors.accent,
                        unselectedIconColor = colors.faint,
                        unselectedTextColor = colors.faint,
                        indicatorColor = Color.Transparent,
                    ),
                )
            }
        }
        Spacer(modifier = Modifier.weight(1f))
        NavigationRailItem(
            selected = tab == Tab.Settings && more == null && savedPerspective == null,
            onClick = onSettings,
            icon = {
                Icon(
                    imageVector = Icons.Outlined.Settings,
                    contentDescription = "Settings",
                    modifier = Modifier.size(21.dp),
                )
            },
            label = {
                Text("Settings", style = MaterialTheme.typography.labelSmall)
            },
            alwaysShowLabel = true,
            colors = NavigationRailItemDefaults.colors(
                selectedIconColor = colors.accent,
                selectedTextColor = colors.accent,
                unselectedIconColor = colors.faint,
                unselectedTextColor = colors.faint,
                indicatorColor = Color.Transparent,
            ),
        )
        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
private fun LibraryDrawer(
    open: Boolean,
    tab: Tab,
    more: MoreView?,
    bottom: List<Perspective>,
    order: List<Perspective>,
    onReorder: (List<String>, Int, Int) -> Unit,
    saved: List<PerspectiveDto>,
    hideEmptyViews: Boolean,
    db: Db?,
    focusLabels: List<String>,
    onFocus: () -> Unit,
    state: AppState,
    canUndo: Boolean,
    canRedo: Boolean,
    undoLabel: String?,
    redoLabel: String?,
    onUndo: () -> Unit,
    onRedo: () -> Unit,
    onPerspective: (Perspective) -> Unit,
    onSaved: (PerspectiveDto) -> Unit,
    onNewPerspective: () -> Unit,
    onEditPerspective: (PerspectiveDto) -> Unit,
    onTogglePinPerspective: (PerspectiveDto) -> Unit,
    onDeletePerspective: (PerspectiveDto) -> Unit,
) {
    val colors = flow
    // Focus scopes the drawer's counts through the passed database.
    // Counts follow the library, not the sync revision: local edits replace
    // the Db before the server acknowledges them. The identity key keeps the
    // structural comparison of a large library off the recomposition path.
    val builtinCounts = remember(IdentityKey(db)) {
        Perspective.entries.associateWith { drawerCount(db, it) }
    }
    val savedCounts = remember(IdentityKey(db)) {
        db?.perspectives?.values?.associate { it.id to countPerspectiveTasks(db, it) }.orEmpty()
    }
    val savedHasMatches = remember(IdentityKey(db)) {
        db?.perspectives?.values?.associate { it.id to perspectiveHasMatches(db, it) }.orEmpty()
    }
    val sidebar = db?.settings?.sidebar ?: dev.flowlist.android.data.SidebarDto()
    val anchors = setOf("builtin:inbox", "builtin:today", "builtin:trash")
    val remaining = order
        .filterNot { it in bottom }
        .filter { item ->
            val key = "builtin:${item.key}"
            (key !in sidebar.hidden || key in anchors) &&
                (sidebar.showPriorities || item != Perspective.Priorities) &&
                (sidebar.showTags || item != Perspective.Tags)
        }
    val visibleSaved = if (sidebar.showSaved) {
        saved.filter { "custom:${it.id}" !in sidebar.hidden }
    } else {
        emptyList()
    }
    var draggingKey by remember { mutableStateOf<String?>(null) }
    var dragFrom by remember { mutableIntStateOf(-1) }
    var dragTo by remember { mutableIntStateOf(-1) }
    var dragOffset by remember { mutableFloatStateOf(0f) }
    var settleFrom by remember { mutableFloatStateOf(0f) }
    var settleTo by remember { mutableFloatStateOf(0f) }
    var settling by remember { mutableStateOf(false) }
    // History stays folded away so a stray tap near the drawer's foot cannot
    // undo or redo a change. Keying on `open` folds it again every time the
    // drawer is reopened.
    var historyOpen by remember(open) { mutableStateOf(false) }
    var measuredRowHeight by remember { mutableFloatStateOf(0f) }
    val fallbackRowHeight = with(LocalDensity.current) { 42.dp.toPx() }
    val rowHeight = if (measuredRowHeight > 0f) measuredRowHeight else fallbackRowHeight
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val settleAnim = remember { Animatable(0f) }
    Column(
        modifier = Modifier
            .fillMaxHeight()
            .statusBarsPadding()
            .navigationBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 10.dp, vertical = 12.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 2.dp, vertical = 2.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(
                    if (focusLabels.isNotEmpty()) colors.accent.copy(alpha = 0.12f) else colors.field,
                )
                .clickable(onClick = onFocus)
                .padding(horizontal = 12.dp, vertical = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(13.dp))
                    .background(colors.accent.copy(alpha = 0.13f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Visibility,
                    contentDescription = null,
                    tint = colors.accent,
                    modifier = Modifier.size(20.dp),
                )
            }
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (focusLabels.isEmpty()) {
                        "Focus"
                    } else {
                        "Focus: ${focusLabels.joinToString(", ")}"
                    },
                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.W600),
                    color = if (focusLabels.isNotEmpty()) colors.accent else colors.ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(modifier = Modifier.height(1.dp))
                Text(
                    text = if (focusLabels.isEmpty()) {
                        "Scope views to projects or folders"
                    } else {
                        "Tap to change focus"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(modifier = Modifier.height(4.dp))
        if (sidebar.showPerspectives) {
        DrawerSectionLabel("Perspectives")
        remaining.forEachIndexed { index, item ->
            key(item.key) {
                val selected = if (item.tab != null) {
                    more == null && tab == item.tab
                } else {
                    more == item.more
                }
                val dragging = draggingKey == item.key
                val settlingThis = dragging && settling
                // Rows between the drag origin and the live target step aside, so
                // a gap opens exactly where the row will land.
                val shift = when {
                    dragging -> 0f
                    dragFrom >= 0 && dragTo > dragFrom && index in (dragFrom + 1)..dragTo -> -rowHeight
                    dragFrom >= 0 && dragTo < dragFrom && index in dragTo until dragFrom -> rowHeight
                    else -> 0f
                }
                val animatedShift by animateFloatAsState(
                    targetValue = shift,
                    // The snap when the drag clears keeps the reordered rows from
                    // animating a second time as their base position changes.
                    animationSpec = if (dragFrom >= 0) {
                        spring(dampingRatio = 0.82f, stiffness = 700f)
                    } else {
                        snap()
                    },
                    label = "drawer-shift-$index",
                )
                val translation = when {
                    settlingThis -> settleFrom + (settleTo - settleFrom) * settleAnim.value
                    dragging -> dragOffset
                    else -> animatedShift
                }
                DrawerRow(
                    label = item.label,
                    icon = item.icon,
                    selected = selected,
                    dragging = dragging,
                    count = if (sidebar.isCountHidden("builtin:${item.key}")) {
                        0
                    } else {
                        builtinCounts[item] ?: 0
                    },
                    onClick = { onPerspective(item) },
                    modifier = Modifier
                        .onSizeChanged { size ->
                            if (measuredRowHeight <= 0f && size.height > 0) {
                                measuredRowHeight = size.height.toFloat()
                            }
                        }
                        .zIndex(if (dragging) 1f else 0f)
                        .graphicsLayer {
                            translationY = translation
                        }
                        .alpha(if (dragging) 0.95f else 1f)
                        .pointerInput(remaining, item.key, rowHeight) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = {
                                    draggingKey = item.key
                                    dragFrom = index
                                    dragTo = index
                                    dragOffset = 0f
                                    settling = false
                                },
                                onDrag = { change, dragAmount ->
                                    change.consume()
                                    dragOffset += dragAmount.y
                                    if (dragFrom >= 0) {
                                        val next = (dragFrom + (dragOffset / rowHeight).roundToInt())
                                            .coerceIn(0, remaining.lastIndex)
                                        if (next != dragTo) {
                                            dragTo = next
                                            haptics.performHapticFeedback(
                                                HapticFeedbackType.TextHandleMove,
                                            )
                                        }
                                    }
                                },
                                onDragEnd = {
                                    val from = dragFrom
                                    val to = dragTo
                                    if (from < 0) {
                                        draggingKey = null
                                        return@detectDragGesturesAfterLongPress
                                    }
                                    settleFrom = dragOffset
                                    settleTo = if (to != from) (to - from) * rowHeight else 0f
                                    settling = true
                                    scope.launch {
                                        settleAnim.snapTo(0f)
                                        settleAnim.animateTo(
                                            1f,
                                            tween(
                                                durationMillis = 190,
                                                easing = FastOutSlowInEasing,
                                            ),
                                        )
                                        if (from >= 0 && to != from) {
                                            onReorder(remaining.map { it.key }, from, to)
                                        }
                                        draggingKey = null
                                        dragFrom = -1
                                        dragTo = -1
                                        dragOffset = 0f
                                        settleFrom = 0f
                                        settleTo = 0f
                                        settling = false
                                        settleAnim.snapTo(0f)
                                    }
                                },
                                onDragCancel = {
                                    if (dragFrom < 0) return@detectDragGesturesAfterLongPress
                                    settleFrom = dragOffset
                                    settleTo = 0f
                                    settling = true
                                    scope.launch {
                                        settleAnim.snapTo(0f)
                                        settleAnim.animateTo(
                                            1f,
                                            tween(
                                                durationMillis = 160,
                                                easing = FastOutSlowInEasing,
                                            ),
                                        )
                                        draggingKey = null
                                        dragFrom = -1
                                        dragTo = -1
                                        dragOffset = 0f
                                        settleFrom = 0f
                                        settleTo = 0f
                                        settling = false
                                        settleAnim.snapTo(0f)
                                    }
                                },
                            )
                        },
                )
            }
        }
        }

        Spacer(modifier = Modifier.height(8.dp))
        HorizontalDivider(color = colors.hairline, modifier = Modifier.padding(horizontal = 8.dp))
        if (sidebar.showSaved) {
        val pinnedViews = visibleSaved.filter { it.pinned }
        val otherViews = visibleSaved
            .filterNot { it.pinned }
            .filter { !hideEmptyViews || savedHasMatches[it.id] == true }
        if (pinnedViews.isNotEmpty()) {
            DrawerSectionLabel("Pinned")
            pinnedViews.forEach { item ->
                SavedPerspectiveRow(
                    item = item,
                    count = savedCounts[item.id] ?: 0,
                    showCount = !sidebar.isCountHidden("custom:${item.id}"),
                    onOpen = { onSaved(item) },
                    onEdit = { onEditPerspective(item) },
                    onTogglePin = { onTogglePinPerspective(item) },
                    onDelete = { onDeletePerspective(item) },
                )
            }
            Spacer(modifier = Modifier.height(6.dp))
            HorizontalDivider(color = colors.hairline, modifier = Modifier.padding(horizontal = 8.dp))
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.weight(1f)) {
                DrawerSectionLabel("Saved")
            }
            Surface(
                onClick = onNewPerspective,
                modifier = Modifier.size(32.dp),
                shape = CircleShape,
                color = colors.field,
                contentColor = colors.ink,
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = "New perspective",
                        tint = colors.accent,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
        if (saved.isEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 2.dp, vertical = 2.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.field)
                    .clickable(onClick = onNewPerspective)
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.accent.copy(alpha = 0.12f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.BookmarkBorder,
                        contentDescription = null,
                        tint = colors.accent,
                        modifier = Modifier.size(17.dp),
                    )
                }
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = "New perspective",
                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.W600),
                    color = colors.ink,
                )
            }
        }
        otherViews.forEach { item ->
            SavedPerspectiveRow(
                item = item,
                count = savedCounts[item.id] ?: 0,
                showCount = !sidebar.isCountHidden("custom:${item.id}"),
                onOpen = { onSaved(item) },
                onEdit = { onEditPerspective(item) },
                onTogglePin = { onTogglePinPerspective(item) },
                onDelete = { onDeletePerspective(item) },
            )
        }
        }

        Spacer(modifier = Modifier.weight(1f))
        HorizontalDivider(color = colors.hairline, modifier = Modifier.padding(horizontal = 8.dp))
        HistoryHeader(
            open = historyOpen,
            available = canUndo || canRedo,
            onToggle = { historyOpen = !historyOpen },
        )
        if (historyOpen) {
            HistoryRow(
                icon = Icons.Rounded.Undo,
                label = "Undo",
                detail = undoLabel,
                enabled = canUndo,
                onClick = onUndo,
            )
            HistoryRow(
                icon = Icons.Rounded.Redo,
                label = "Redo",
                detail = redoLabel,
                enabled = canRedo,
                onClick = onRedo,
            )
        }
        HorizontalDivider(color = colors.hairline, modifier = Modifier.padding(horizontal = 8.dp))
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val syncPaused = state.snapshot?.vault.blocksMacSync() == true
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(
                        when {
                            syncPaused -> colors.warning
                            state.macPaired && state.online -> colors.success
                            state.macPaired -> colors.warning
                            else -> colors.faint
                        },
                    ),
            )
            Spacer(modifier = Modifier.width(6.dp))
            Text(
                text = when {
                    syncPaused -> "On this phone · sync paused for locked items"
                    state.macPaired && state.online -> "Synced with Mac"
                    state.macPaired -> "On this phone · Mac offline"
                    else -> "On this phone"
                },
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun DrawerSectionLabel(text: String) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 1.05.sp),
        fontWeight = FontWeight.W700,
        color = flow.faint,
        modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 18.dp, bottom = 8.dp),
    )
}

@Composable
private fun HistoryHeader(
    open: Boolean,
    available: Boolean,
    onToggle: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 2.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(colors.field)
            .clickable(onClick = onToggle)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.History,
            contentDescription = null,
            tint = colors.faint,
            modifier = Modifier.size(19.dp),
        )
        Spacer(modifier = Modifier.width(10.dp))
        Text(
            text = "History",
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
            color = colors.ink,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = if (available) "Undo available" else "Nothing yet",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
        )
        Spacer(modifier = Modifier.width(6.dp))
        Icon(
            imageVector = if (open) Icons.Rounded.ExpandMore else Icons.Rounded.ChevronRight,
            contentDescription = if (open) "Hide history" else "Show history",
            tint = colors.faint,
            modifier = Modifier.size(18.dp),
        )
    }
}

@Composable
private fun HistoryRow(
    icon: ImageVector,
    label: String,
    detail: String?,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = if (enabled) colors.ink else colors.faint.copy(alpha = 0.45f),
            modifier = Modifier.size(18.dp),
        )
        Spacer(modifier = Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = label,
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                color = if (enabled) colors.ink else colors.faint,
            )
            Text(
                text = detail ?: if (label == "Undo") "Nothing to undo" else "Nothing to redo",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                maxLines = 1,
                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun DrawerRow(
    label: String,
    icon: ImageVector,
    selected: Boolean,
    dragging: Boolean = false,
    count: Int = 0,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(
                when {
                    dragging -> colors.field
                    selected -> colors.accent.copy(alpha = 0.12f)
                    else -> Color.Transparent
                },
            )
            .then(
                if (dragging) {
                    Modifier.border(1.5.dp, colors.accent, RoundedCornerShape(16.dp))
                } else {
                    Modifier
                },
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(11.dp))
                .background(
                    if (selected) colors.accent.copy(alpha = 0.14f) else colors.field,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (selected) colors.accent else colors.ink.copy(alpha = 0.65f),
                modifier = Modifier.size(19.dp),
            )
        }
        Spacer(modifier = Modifier.width(11.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium.copy(
                fontWeight = if (selected) FontWeight.W600 else FontWeight.W500,
            ),
            color = if (selected) colors.accent else colors.ink,
            modifier = Modifier.weight(1f),
        )
        if (count > 0) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(50))
                    .background(if (selected) colors.accent.copy(alpha = 0.14f) else colors.field)
                    .padding(horizontal = 8.dp, vertical = 3.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "$count",
                    style = MaterialTheme.typography.labelSmall,
                    color = if (selected) colors.accent else colors.faint,
                )
            }
        }
    }
}


@Composable
private fun DockItem(
    icon: ImageVector,
    label: String,
    selected: Boolean,
    showLabel: Boolean = true,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val focused by interactionSource.collectIsFocusedAsState()
    val container by animateColorAsState(
        when {
            selected -> colors.accent.copy(alpha = 0.14f)
            pressed -> colors.accent.copy(alpha = 0.10f)
            focused -> colors.accent.copy(alpha = 0.07f)
            else -> Color.Transparent
        },
        animationSpec = FlowMotion.effects,
        label = "dock-container",
    )
    val tint by animateColorAsState(
        when {
            selected -> colors.accent
            pressed -> colors.accent
            else -> colors.faint
        },
        animationSpec = FlowMotion.effects,
        label = "dock-tint",
    )
    Column(
        modifier = modifier
            .fillMaxHeight()
            .clip(RoundedCornerShape(24.dp))
            .selectable(
                selected = selected,
                interactionSource = interactionSource,
                indication = null,
                role = Role.Tab,
                onClick = onClick,
            )
            .padding(vertical = if (showLabel) 8.dp else 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            modifier = Modifier
                .width(54.dp)
                .height(30.dp)
                .clip(CircleShape)
                .background(container),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = tint,
                modifier = Modifier.size(22.dp),
            )
        }
        if (showLabel) {
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall.copy(
                    fontSize = 11.sp,
                    lineHeight = 14.sp,
                ),
                fontWeight = if (selected) FontWeight.W700 else FontWeight.W500,
                color = tint,
                maxLines = 1,
                softWrap = false,
            )
        }
    }
}

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun ViewOptionsSheet(
    title: String,
    sort: String,
    onSort: ((String) -> Unit)?,
    group: String,
    onGroup: ((String) -> Unit)?,
    groupOptions: List<Pair<String, String>>,
    available: Boolean,
    onAvailable: ((Boolean) -> Unit)?,
    priority: String,
    onPriority: ((String) -> Unit)?,
    plannedDates: Boolean,
    onPlannedDatesChange: ((Boolean) -> Unit)?,
    forecastLatestStart: Boolean,
    onForecastLatestStartChange: ((Boolean) -> Unit)?,
    forecastDueOnly: Boolean,
    onForecastDueOnlyChange: ((Boolean) -> Unit)?,
    calendarAvailable: Boolean,
    calendarEvents: Boolean,
    onCalendarEventsChange: ((Boolean) -> Unit)?,
    selecting: Boolean,
    onSelect: (() -> Unit)?,
    hasActive: Boolean,
    onClear: (() -> Unit)?,
    onDismiss: () -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        modifier = Modifier.flowSheetInsets(),
        sheetState = sheet,
        containerColor = colors.sheet,
        shape = FlowSheetShape,
        dragHandle = { SheetHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "VIEW OPTIONS",
                        style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 1.1.sp),
                        color = colors.accent,
                    )
                    Text(
                        text = title,
                        style = MaterialTheme.typography.headlineSmall,
                        color = colors.ink,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Surface(
                    onClick = onDismiss,
                    modifier = Modifier.size(40.dp),
                    shape = CircleShape,
                    color = colors.field,
                    contentColor = colors.ink,
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            Icons.Rounded.Close,
                            contentDescription = "Close view options",
                            tint = colors.ink,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(14.dp))
            if (onSort != null) {
                FlowDropdownField(
                    label = "Sort",
                    value = sortOptionLabel(sort),
                    options = sortOptions.map { option ->
                        FlowDropdownOption(
                            label = sortOptionLabel(option),
                            selected = sort == option,
                        ) {
                            onSort(option)
                        }
                    },
                )
            }
            if (onGroup != null) {
                FlowDropdownField(
                    label = "Group",
                    value = groupOptions.firstOrNull { it.first == group }?.second ?: group,
                    options = groupOptions.map { (option, label) ->
                        FlowDropdownOption(label = label, selected = group == option) {
                            onGroup(option)
                        }
                    },
                )
            }
            if (onPriority != null) {
                FlowDropdownField(
                    label = "Priority",
                    value = when (priority) {
                        "high" -> "High"
                        "medium" -> "Medium"
                        "low" -> "Low"
                        else -> "Any"
                    },
                    options = listOf(
                        FlowDropdownOption(label = "Any", selected = priority == "all") {
                            onPriority("all")
                        },
                        FlowDropdownOption(
                            label = "High",
                            selected = priority == "high",
                            tone = colors.danger,
                        ) {
                            onPriority("high")
                        },
                        FlowDropdownOption(
                            label = "Medium",
                            selected = priority == "medium",
                            tone = colors.warning,
                        ) {
                            onPriority("medium")
                        },
                        FlowDropdownOption(
                            label = "Low",
                            selected = priority == "low",
                            tone = LowPriorityBlue,
                        ) {
                            onPriority("low")
                        },
                    ),
                )
            }
            if (onPlannedDatesChange != null || onForecastLatestStartChange != null ||
                onForecastDueOnlyChange != null ||
                (onCalendarEventsChange != null && calendarAvailable)
            ) {
                Spacer(modifier = Modifier.height(14.dp))
                Text(
                    text = "Forecast",
                    style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.8.sp),
                    fontWeight = FontWeight.Bold,
                    color = colors.faint,
                    modifier = Modifier.padding(start = 2.dp, bottom = 6.dp),
                )
                if (onPlannedDatesChange != null) {
                    ViewToggleRow(
                        title = "Planned dates",
                        body = if (forecastDueOnly) {
                            "Not used while due dates only is on"
                        } else {
                            "Include tasks planned for a date"
                        },
                        checked = plannedDates,
                        enabled = !forecastDueOnly,
                        onCheckedChange = onPlannedDatesChange,
                    )
                }
                if (onForecastLatestStartChange != null) {
                    ViewToggleRow(
                        title = "Latest start dates",
                        body = if (forecastDueOnly) {
                            "Not used while due dates only is on"
                        } else {
                            "Include each task's due time minus its estimate"
                        },
                        checked = forecastLatestStart,
                        enabled = !forecastDueOnly,
                        onCheckedChange = onForecastLatestStartChange,
                    )
                }
                if (onForecastDueOnlyChange != null) {
                    ViewToggleRow(
                        title = "Due dates only",
                        body = "Only show tasks with a due date",
                        checked = forecastDueOnly,
                        enabled = true,
                        onCheckedChange = onForecastDueOnlyChange,
                    )
                }
                if (onCalendarEventsChange != null && calendarAvailable) {
                    ViewToggleRow(
                        title = "Calendar events",
                        body = "Show phone calendar dates on Forecast",
                        checked = calendarEvents,
                        enabled = true,
                        onCheckedChange = onCalendarEventsChange,
                    )
                }
            }
            if (onAvailable != null) {
                Spacer(modifier = Modifier.height(6.dp))
                ViewToggleRow(
                    title = "Available only",
                    body = "Hide blocked, deferred and completed tasks",
                    checked = available,
                    enabled = true,
                    onCheckedChange = onAvailable,
                )
            }
            if (onSelect != null) {
                Spacer(modifier = Modifier.height(18.dp))
                Surface(
                    onClick = {
                        onDismiss()
                        onSelect()
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(46.dp),
                    shape = CircleShape,
                    color = colors.field,
                    contentColor = colors.ink,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                    tonalElevation = 0.dp,
                ) {
                    Row(
                        modifier = Modifier.fillMaxSize(),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            imageVector = if (selecting) Icons.Rounded.Close else Icons.Rounded.Checklist,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(18.dp),
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = if (selecting) "Exit select mode" else "Select tasks",
                            style = MaterialTheme.typography.labelLarge,
                            color = colors.ink,
                        )
                    }
                }
            }
            if (hasActive && onClear != null) {
                Spacer(modifier = Modifier.height(8.dp))
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(CircleShape)
                        .clickable(onClick = onClear)
                        .padding(vertical = 11.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Reset view options",
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.accent,
                    )
                }
            }
        }
    }
}

@Composable
private fun ViewToggleRow(
    title: String,
    body: String,
    checked: Boolean,
    enabled: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (enabled) colors.field else colors.field.copy(alpha = 0.55f))
            .clickable(enabled = enabled) { onCheckedChange(!checked) }
            .padding(horizontal = 12.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontSize = 14.sp,
                    lineHeight = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                ),
                color = if (enabled) colors.ink else colors.faint,
            )
            Text(
                text = body,
                style = MaterialTheme.typography.labelSmall.copy(
                    fontSize = 11.sp,
                    lineHeight = 14.sp,
                ),
                color = colors.faint,
            )
        }
        Spacer(modifier = Modifier.width(8.dp))
        Switch(
            checked = checked,
            onCheckedChange = null,
            enabled = enabled,
            colors = SwitchDefaults.colors(
                checkedThumbColor = colors.onAccent,
                checkedTrackColor = colors.accent,
                uncheckedThumbColor = colors.faint,
                uncheckedTrackColor = colors.sheet,
                uncheckedBorderColor = colors.hairline,
            ),
        )
    }
}

@Composable
private fun Header(
    title: String,
    subtitle: String,
    onMenu: () -> Unit,
    onSearch: () -> Unit,
    sort: String,
    onSort: ((String) -> Unit)?,
    group: String = "none",
    onGroup: ((String) -> Unit)? = null,
    groupOptions: List<Pair<String, String>> = projectGroupOptions,
    available: Boolean = false,
    onAvailable: ((Boolean) -> Unit)? = null,
    priority: String = "all",
    onPriority: ((String) -> Unit)? = null,
    plannedDates: Boolean = true,
    onPlannedDatesChange: ((Boolean) -> Unit)? = null,
    forecastLatestStart: Boolean = false,
    onForecastLatestStartChange: ((Boolean) -> Unit)? = null,
    forecastDueOnly: Boolean = false,
    onForecastDueOnlyChange: ((Boolean) -> Unit)? = null,
    calendarEvents: Boolean = false,
    onCalendarEventsChange: ((Boolean) -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    selecting: Boolean = false,
    onSelect: (() -> Unit)? = null,
    onResetOptions: (() -> Unit)? = null,
    showMenuButton: Boolean = true,
    showSearchButton: Boolean = true,
    showSubtitle: Boolean = true,
    modifier: Modifier = Modifier,
) {
    var viewSheet by remember { mutableStateOf(false) }
    val colors = flow
    val context = LocalContext.current
    val calendarAvailable = onCalendarEventsChange != null &&
        PhoneCalendarStore.hasPermission(context)
    val hasOptions = onSort != null || onGroup != null || onAvailable != null ||
        onPriority != null || onSelect != null ||
        onPlannedDatesChange != null || onForecastLatestStartChange != null ||
        onForecastDueOnlyChange != null ||
        onCalendarEventsChange != null
    val activeParts = buildList {
        if (onSort != null && sort != "manual") add("Sort · ${sortOptionLabel(sort)}")
        if (onGroup != null && group != "none") {
            add("Group · " + (groupOptions.firstOrNull { it.first == group }?.second ?: group))
        }
        if (onAvailable != null && available) add("Available")
        if (onPriority != null && priority != "all") {
            add("Priority · " + priority.replaceFirstChar { it.uppercase() })
        }
        if (onPlannedDatesChange != null && !plannedDates) add("Planned off")
        if (onForecastLatestStartChange != null && forecastLatestStart) add("Latest start")
        if (onForecastDueOnlyChange != null && forecastDueOnly) add("Due only")
        if (onCalendarEventsChange != null && calendarAvailable && calendarEvents) {
            add("Calendar on")
        }
    }
    val activeSummary = activeParts.joinToString(" · ")
    val hasActive = activeParts.isNotEmpty()
    val resetView: () -> Unit = onResetOptions ?: {
        if (onSort != null && sort != "manual") onSort("manual")
        if (onGroup != null && group != "none") onGroup("none")
        if (onAvailable != null && available) onAvailable(false)
        if (onPriority != null && priority != "all") onPriority("all")
    }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 16.dp, top = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (onBack != null || showMenuButton) {
                Surface(
                    onClick = onBack ?: onMenu,
                    modifier = Modifier.size(44.dp),
                    shape = CircleShape,
                    color = colors.card,
                    contentColor = colors.ink,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = if (onBack != null) {
                                Icons.AutoMirrored.Rounded.ArrowBack
                            } else {
                                Icons.Rounded.Menu
                            },
                            contentDescription = if (onBack != null) "Back" else "Library",
                            tint = colors.ink,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
                Spacer(modifier = Modifier.width(12.dp))
            }
            BoxWithConstraints(modifier = Modifier.weight(1f)) {
                val available = maxWidth.value
                val cap = when {
                    title.length <= 6 -> 36f
                    title.length <= 8 -> 32f
                    else -> 30f
                }
                val fitted = (available / (title.length.coerceAtLeast(1) * 0.68f))
                    .coerceIn(18f, cap)
                val base = when {
                    fitted >= 30f -> MaterialTheme.typography.displaySmall
                    fitted >= 26f -> MaterialTheme.typography.headlineLarge
                    else -> MaterialTheme.typography.headlineMedium
                }
                val titleStyle = base.copy(
                    fontSize = fitted.sp,
                    lineHeight = (fitted * 1.12f).sp,
                )
                Column {
                    if (showSubtitle) {
                        Text(
                            text = subtitle.ifBlank { "Flowlist" }.uppercase(Locale.getDefault()),
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontSize = 10.5.sp,
                                lineHeight = 14.sp,
                                letterSpacing = 0.55.sp,
                            ),
                            color = colors.accent,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(modifier = Modifier.height(1.dp))
                    }
                    Text(
                        text = title,
                        style = titleStyle,
                        color = colors.ink,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (showSearchButton || hasOptions) {
                Spacer(modifier = Modifier.width(8.dp))
                if (showSearchButton) {
                    Surface(
                        onClick = onSearch,
                        modifier = Modifier.size(44.dp),
                        shape = CircleShape,
                        color = colors.card,
                        contentColor = colors.ink,
                        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = Icons.Outlined.Search,
                                contentDescription = "Search tasks",
                                tint = colors.ink,
                                modifier = Modifier.size(21.dp),
                            )
                        }
                    }
                }
                if (hasOptions) {
                    if (showSearchButton) Spacer(modifier = Modifier.width(8.dp))
                    Surface(
                        onClick = { viewSheet = true },
                        modifier = Modifier.size(44.dp),
                        shape = CircleShape,
                        color = if (hasActive) colors.accent.copy(alpha = 0.14f) else colors.card,
                        contentColor = colors.ink,
                        border = BorderStroke(
                            1.dp,
                            if (hasActive) {
                                colors.accent.copy(alpha = 0.4f)
                            } else {
                                colors.hairline.copy(alpha = 0.85f)
                            },
                        ),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = Icons.Rounded.Tune,
                                contentDescription = "View options",
                                tint = if (hasActive) colors.accent else colors.ink,
                                modifier = Modifier.size(21.dp),
                            )
                        }
                    }
                }
            }
        }
        if (hasActive && activeSummary.isNotEmpty()) {
            Spacer(modifier = Modifier.height(10.dp))
            Surface(
                onClick = { viewSheet = true },
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                shape = CircleShape,
                color = colors.field,
                border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.75f)),
                tonalElevation = 0.dp,
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(34.dp)
                        .padding(start = 12.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Tune,
                        contentDescription = null,
                        tint = colors.accent,
                        modifier = Modifier.size(15.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = activeSummary,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.W600,
                        color = colors.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(CircleShape)
                            .clickable(onClick = resetView),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Reset view options",
                            tint = colors.faint,
                            modifier = Modifier.size(15.dp),
                        )
                    }
                }
            }
        }
    }
    if (viewSheet) {
        ViewOptionsSheet(
            title = title,
            sort = sort,
            onSort = onSort,
            group = group,
            onGroup = onGroup,
            groupOptions = groupOptions,
            available = available,
            onAvailable = onAvailable,
            priority = priority,
            onPriority = onPriority,
            plannedDates = plannedDates,
            onPlannedDatesChange = onPlannedDatesChange,
            forecastLatestStart = forecastLatestStart,
            onForecastLatestStartChange = onForecastLatestStartChange,
            forecastDueOnly = forecastDueOnly,
            onForecastDueOnlyChange = onForecastDueOnlyChange,
            calendarAvailable = calendarAvailable,
            calendarEvents = calendarEvents,
            onCalendarEventsChange = onCalendarEventsChange,
            selecting = selecting,
            onSelect = onSelect,
            hasActive = hasActive,
            onClear = if (hasActive) resetView else null,
            onDismiss = { viewSheet = false },
        )
    }
}

private class IdentityKey<T>(val value: T) {
    override fun equals(other: Any?): Boolean =
        other is IdentityKey<*> && other.value === value

    override fun hashCode(): Int = System.identityHashCode(value)
}

private fun taskCount(count: Int): String = if (count == 1) "1 task" else "$count tasks"

private fun headerSubtitle(more: MoreView?, tab: Tab, db: Db?): String {
    if (more != null) {
        return when (more) {
            MoreView.Review -> "Projects due for a check-in"
            MoreView.Completed -> "Recently finished"
            MoreView.Archive -> "Projects put away"
            MoreView.Trash -> "Recently deleted"
            MoreView.Tags -> "Browse the library by tag"
            MoreView.Flagged -> "Everything you flagged"
            MoreView.Priorities -> "Flagged and high-priority work"
            MoreView.Changed -> "Edited in the last few weeks"
            MoreView.Attachments -> "Files attached to tasks"
            MoreView.Nearby -> "Places near home or your phone"
        }
    }
    return when (tab) {
        Tab.Inbox -> db?.let {
            val count = it.inbox().size
            if (count == 0) "Nothing waiting" else "$count to sort"
        } ?: "Loading your library"

        Tab.Today -> LocalDate.now().format(
            DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()),
        )

        Tab.Forecast -> "Your week and agenda"
        Tab.Browse -> db?.let {
            val open = it.projects.values.count { project ->
                !project.isArchived && project.isOpen
            }
            val boardCount = it.boards.values.count { board -> !board.archived }
            val projectsLabel = when (open) {
                0 -> "No projects"
                1 -> "1 project"
                else -> "$open projects"
            }
            val boardsLabel = when (boardCount) {
                0 -> null
                1 -> "1 board"
                else -> "$boardCount boards"
            }
            if (boardsLabel == null) projectsLabel else "$projectsLabel · $boardsLabel"
        } ?: "Loading your library"
        Tab.Settings -> "Preferences"
    }
}

@Composable
private fun FocusBanner(labels: List<String>, onEdit: () -> Unit, onClear: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 4.dp)
            .clip(RoundedCornerShape(18.dp))
            .background(colors.accent.copy(alpha = 0.12f))
            .clickable(onClick = onEdit)
            .padding(start = 14.dp, end = 6.dp, top = 7.dp, bottom = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.Visibility,
            contentDescription = null,
            tint = colors.accent,
            modifier = Modifier.size(16.dp),
        )
        Spacer(modifier = Modifier.width(8.dp))
        Text(
            text = "Focus: ${labels.joinToString(", ")}",
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.SemiBold,
            color = colors.accent,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        IconButton(
            onClick = onClear,
            modifier = Modifier.size(30.dp),
        ) {
            Icon(
                imageVector = Icons.Rounded.Close,
                contentDescription = "Clear focus",
                tint = colors.accent,
                modifier = Modifier.size(16.dp),
            )
        }
    }
}

@Composable
private fun OfflineNotice(onRetry: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp, vertical = 2.dp)
            .clickable(onClick = onRetry),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(6.dp)
                .clip(CircleShape)
                .background(colors.warning),
        )
        Spacer(modifier = Modifier.width(7.dp))
        Text(
            text = "Mac offline · Local changes sync later · Tap to retry",
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
        )
    }
}

@Composable
private fun InboxList(
    db: Db?,
    swipeActions: Boolean,
    children: Map<String, List<TaskView>>,
    tasks: List<TaskView>,
    group: String,
    sort: String,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
) {
    val sections = groupSections(db, tasks, group, sort)
    LazyColumn(contentPadding = PaddingValues(bottom = 100.dp)) {
        if (tasks.isEmpty()) {
            item(key = "empty") {
                Box(
                    modifier = Modifier.fillParentMaxSize(),
                    contentAlignment = Alignment.Center,
                ) {
                    EmptyState(
                        title = "Inbox zero",
                        body = "A clean slate. Capture something and it lands here until you give it a date or project.",
                        framed = false,
                        doodle = { InboxIllustration() },
                    )
                }
            }
        }
        sections.forEach { section ->
            section.label?.let { label ->
                item(key = "section-$label") { SectionLabel(label) }
            }
            items(section.tasks, key = { it.id }) { task ->
                if (swipeActions) {
                    TaskTreeItem(
                        task = task,
                        children = children,
                        pending = task.id in pending,
                        swipeActions = swipeActions,
                        depth = 0,
                        onToggle = onToggle,
                        onTrash = onTrash,
                        onClick = onClick,
                    )
                } else {
                    TaskCardSurface {
                        TaskRow(
                            task = task.copy(pending = task.id in pending),
                            onToggle = { onToggle(task) },
                            onClick = { onClick(task) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun TodayList(
    db: Db?,
    swipeActions: Boolean,
    children: Map<String, List<TaskView>>,
    tasks: List<TaskView>,
    group: String,
    sort: String,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
) {
    val rows = tasks.rootOrOrphans()
    val overdue = rows.filter {
        it.effectiveDue?.local()?.toLocalDate()?.isBefore(LocalDate.now()) == true
    }
    val today = rows - overdue.toSet()
    val sections = if (group == "none") {
        listOfNotNull(
            overdue.takeIf { it.isNotEmpty() }?.let { TaskSection("Overdue", it) },
            today.takeIf { it.isNotEmpty() }?.let {
                TaskSection(if (overdue.isEmpty()) "Due today" else "Today", it)
            },
        )
    } else {
        groupSections(db, rows, group, sort)
    }
    LazyColumn(contentPadding = PaddingValues(bottom = 100.dp)) {
        if (rows.isEmpty()) {
            item(key = "empty") {
                Box(
                    modifier = Modifier.fillParentMaxSize(),
                    contentAlignment = Alignment.Center,
                ) {
                    EmptyState(
                        title = "Nothing due today",
                        body = "Enjoy the quiet, or look ahead in Forecast.",
                        framed = false,
                        doodle = { TodayIllustration() },
                    )
                }
            }
        }
        sections.forEach { section ->
            section.label?.let { label ->
                item(key = "section-$label") { SectionLabel(label) }
            }
            items(section.tasks, key = { it.id }) { task ->
                TaskTreeItem(
                    task = task,
                    children = children,
                    pending = task.id in pending,
                    swipeActions = swipeActions,
                    depth = 0,
                    onToggle = onToggle,
                    onTrash = onTrash,
                    onClick = onClick,
                )
            }
        }
    }
}

@Composable
fun ForecastList(
    modifier: Modifier = Modifier,
    swipeActions: Boolean,
    children: Map<String, List<TaskView>>,
    groups: Map<LocalDate, List<TaskView>>,
    projectGroups: Map<LocalDate, List<ProjectDto>> = emptyMap(),
    tagged: List<TaskView> = emptyList(),
    flagged: List<TaskView> = emptyList(),
    sort: String,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onProject: (ProjectDto) -> Unit,
    calendarEvents: Map<LocalDate, List<dev.flowlist.android.data.PhoneEvent>> = emptyMap(),
) {
    val dates = remember(groups.keys, projectGroups.keys, calendarEvents.keys) {
        (groups.keys + projectGroups.keys + calendarEvents.keys).distinct().sorted()
    }
    val empty = dates.isEmpty() && tagged.isEmpty() && flagged.isEmpty()
    LazyColumn(modifier = modifier, contentPadding = PaddingValues(bottom = 100.dp)) {
        if (empty) {
            item(key = "empty") {
                Box(
                    modifier = Modifier.fillParentMaxSize(),
                    contentAlignment = Alignment.Center,
                ) {
                    EmptyState(
                        title = "An open fortnight",
                        body = "Give a task or project a date and it appears here.",
                        framed = false,
                        doodle = { ForecastIllustration() },
                    )
                }
            }
        }
        dates.forEach { date ->
            val tasks = sortTasks(groups[date].orEmpty().rootOrOrphans(), sort)
            val projects = projectGroups[date].orEmpty()
            val events = calendarEvents[date].orEmpty()
            val showGroupLabels = listOf(
                events.isNotEmpty(),
                projects.isNotEmpty(),
                tasks.isNotEmpty(),
            ).count { it } > 1
            item(key = "day-$date") {
                ForecastHeader(date)
            }
            if (events.isNotEmpty()) {
                if (showGroupLabels) {
                    item(key = "day-calendar-$date") { SectionLabel("Calendar") }
                }
                items(events, key = { "day-$date-event-${it.id}" }) { event ->
                    CalendarEventRow(event)
                }
                if (showGroupLabels && (projects.isNotEmpty() || tasks.isNotEmpty())) {
                    item(key = "day-calendar-divider-$date") {
                        Hairline(Modifier.padding(horizontal = 20.dp, vertical = 2.dp))
                    }
                }
            }
            if (projects.isNotEmpty()) {
                if (showGroupLabels) {
                    item(key = "day-projects-$date") { SectionLabel("Projects") }
                }
                items(projects, key = { "day-$date-project-${it.id}" }) { project ->
                    ForecastProjectRow(project = project, onOpen = { onProject(project) })
                }
            }
            if (tasks.isNotEmpty() && showGroupLabels) {
                item(key = "day-tasks-$date") { SectionLabel("Tasks") }
            }
            items(tasks, key = { "day-$date-task-${it.id}" }) { task ->
                TaskTreeItem(
                    task = task,
                    children = children,
                    pending = task.id in pending,
                    swipeActions = swipeActions,
                    depth = 0,
                    onToggle = onToggle,
                    onTrash = onTrash,
                    onClick = onClick,
                )
            }
        }
        if (tagged.isNotEmpty()) {
            item(key = "tagged-header") { SectionLabel("Tagged") }
            items(tagged, key = { "tagged-${it.id}" }) { task ->
                TaskTreeItem(
                    task = task,
                    children = children,
                    pending = task.id in pending,
                    swipeActions = swipeActions,
                    depth = 0,
                    onToggle = onToggle,
                    onTrash = onTrash,
                    onClick = onClick,
                )
            }
        }
        if (flagged.isNotEmpty()) {
            item(key = "flagged-header") { SectionLabel("Flagged") }
            items(flagged, key = { "flagged-${it.id}" }) { task ->
                TaskTreeItem(
                    task = task,
                    children = children,
                    pending = task.id in pending,
                    swipeActions = swipeActions,
                    depth = 0,
                    onToggle = onToggle,
                    onTrash = onTrash,
                    onClick = onClick,
                )
            }
        }
    }
}

@Composable
private fun ForecastHeader(date: LocalDate) {
    val colors = flow
    val today = LocalDate.now()
    val title = when (date) {
        today -> "Today"
        today.plusDays(1) -> "Tomorrow"
        else -> date.format(DateTimeFormatter.ofPattern("EEEE, d MMM", Locale.getDefault()))
    }
    Text(
        text = title,
        style = MaterialTheme.typography.titleMedium,
        color = if (date.isBefore(today)) colors.danger else colors.ink,
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.background)
            .padding(start = 20.dp, end = 20.dp, top = 18.dp, bottom = 6.dp),
    )
}

private data class VaultLockTarget(
    val kind: String,
    val id: String,
    val name: String,
)

private data class VaultRecoveryPrompt(
    val target: VaultLockTarget?,
    val recoveryKey: String,
    val showNames: Boolean,
)

@Composable
private fun VaultPassphraseDialog(
    title: String,
    name: String?,
    intro: String,
    showNamesOption: Boolean,
    onSubmit: suspend (String, Boolean) -> VaultResult,
    onDismiss: () -> Unit,
    onPrepared: (String, Boolean) -> Unit,
) {
    val colors = flow
    val scope = rememberCoroutineScope()
    var passphrase by remember { mutableStateOf("") }
    var confirm by remember { mutableStateOf("") }
    var showNames by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    AlertDialog(
        onDismissRequest = { if (!busy) onDismiss() },
        title = { Text(title) },
        text = {
            Column {
                if (name != null) {
                    Text(
                        text = name,
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.ink,
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                }
                Text(
                    text = intro,
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.faint,
                )
                Spacer(modifier = Modifier.height(10.dp))
                OutlinedTextField(
                    value = passphrase,
                    onValueChange = { passphrase = it; error = null },
                    label = { Text("Passphrase") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(modifier = Modifier.height(6.dp))
                OutlinedTextField(
                    value = confirm,
                    onValueChange = { confirm = it; error = null },
                    label = { Text("Confirm passphrase") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
                if (showNamesOption) {
                    Spacer(modifier = Modifier.height(6.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = showNames,
                            onCheckedChange = { showNames = it },
                            colors = CheckboxDefaults.colors(checkedColor = colors.accent),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Show locked item names", style = MaterialTheme.typography.bodySmall, color = colors.ink)
                    }
                }
                error?.let {
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(it, style = MaterialTheme.typography.labelMedium, color = colors.danger)
                }
            }
        },
        confirmButton = {
            TextButton(
                enabled = !busy,
                onClick = {
                    error = when {
                        passphrase.length < 8 -> "Use at least 8 characters."
                        passphrase != confirm -> "The passphrases do not match."
                        else -> null
                    }
                    if (error == null) {
                        busy = true
                        scope.launch {
                            val result = onSubmit(passphrase, showNames)
                            busy = false
                            if (result.ok && result.recoveryKey != null) {
                                onPrepared(result.recoveryKey, showNames)
                            } else {
                                error = result.error ?: "Could not lock that item."
                            }
                        }
                    }
                },
            ) { Text("Continue", color = colors.accent) }
        },
        dismissButton = {
            TextButton(enabled = !busy, onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

@Composable
private fun VaultRecoveryDialog(
    target: VaultLockTarget?,
    recoveryKey: String,
    onCancel: () -> Unit,
    onConfirm: () -> Unit,
) {
    val colors = flow
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text("Save your recovery key") },
        text = {
            Column {
                Text(
                    text = if (target == null) {
                        "This one-time key unlocks your vault if you forget the passphrase. Store it somewhere safe; it will not be shown again."
                    } else {
                        "This one-time key unlocks “${target.name}” if you forget the passphrase. Store it somewhere safe; it will not be shown again."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.faint,
                )
                Spacer(modifier = Modifier.height(10.dp))
                SelectionContainer {
                    Text(
                        text = recoveryKey,
                        style = MaterialTheme.typography.titleMedium,
                        color = colors.ink,
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onConfirm) {
                Text(
                    if (target == null) "I saved it — finish" else "I saved it — lock",
                    color = colors.accent,
                )
            }
        },
        dismissButton = {
            TextButton(onClick = onCancel) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

private data class ConfirmRequest(
    val title: String,
    val body: String,
    val confirmLabel: String,
    val action: () -> Unit,
)

private data class HeadingEditTarget(
    val projectId: String,
    val heading: ProjectHeadingDto?,
    val title: String,
)

@Composable
private fun HeadingPromptDialog(
    initial: String,
    isEdit: Boolean,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
) {
    val colors = flow
    var value by remember(initial) { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (isEdit) "Rename heading" else "New heading") },
        text = {
            OutlinedTextField(
                value = value,
                onValueChange = { value = it },
                placeholder = { Text("Heading name", color = colors.faint) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        },
        confirmButton = {
            TextButton(
                onClick = { onSave(value) },
                enabled = value.isNotBlank(),
            ) {
                Text(if (isEdit) "Save" else "Add", color = colors.accent)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}

private sealed interface BrowseEntry {
    data class Folder(val folder: FolderDto, val depth: Int) : BrowseEntry
    data class Project(val project: ProjectDto, val depth: Int) : BrowseEntry
    data class Locked(val item: LockedContainerDto, val depth: Int) : BrowseEntry
}

@Composable
private fun BrowseList(
    snapshot: dev.flowlist.android.data.Snapshot?,
    onOpen: (ProjectDto) -> Unit,
    onOpenBoard: (BoardDto) -> Unit,
    onNewBoard: () -> Unit,
    onNewProject: (String?) -> Unit,
    onNewFolder: (String?) -> Unit,
    onEditProject: (ProjectDto) -> Unit,
    onArchiveProject: (ProjectDto) -> Unit,
    onDeleteProject: (ProjectDto) -> Unit,
    onEditFolder: (FolderDto) -> Unit,
    onLockProject: (ProjectDto) -> Unit,
    onLockFolder: (FolderDto) -> Unit,
    onDeleteFolder: (FolderDto) -> Unit,
    hideLockedItems: Boolean = false,
) {
    val colors = flow
    val db = snapshot?.db
    val projects = db?.projects?.values.orEmpty()
    val folders = db?.folders?.values.orEmpty()
    val boards = db?.boards?.values.orEmpty()
        .filter { !it.archived }
        .sortedBy { it.name.lowercase() }
    val vault = snapshot?.vault
    val lockedPlaceholders = if (
        vault != null && vault.exists && !vault.unlocked && !hideLockedItems
    ) {
        vault.locked
    } else {
        emptyList()
    }
    var expandedFolders by remember { mutableStateOf<Set<String>>(emptySet()) }
    val entries = remember(snapshot, expandedFolders, hideLockedItems) {
        val open = projects
            .filter { !it.isArchived && it.isOpen }
            .sortedBy { it.name.lowercase() }
        val orderedFolders = folders.sortedBy { it.name.lowercase() }

        fun collect(folderId: String?, depth: Int): List<BrowseEntry> {
            val rows = mutableListOf<BrowseEntry>()
            open.filter { it.folder == folderId }.forEach {
                rows += BrowseEntry.Project(it, depth)
            }
            orderedFolders.filter { it.parent == folderId }.forEach { folder ->
                rows += BrowseEntry.Folder(folder, depth)
                if (folder.id in expandedFolders) {
                    rows += collect(folder.id, depth + 1)
                }
            }
            lockedPlaceholders
                .filter { it.parent == folderId }
                .sortedBy { (it.name ?: "").lowercase() }
                .forEach { rows += BrowseEntry.Locked(it, depth) }
            return rows
        }
        collect(null, 0)
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BrowseActionButton("New board", Icons.Rounded.ViewKanban) { onNewBoard() }
            BrowseActionButton("New project", Icons.Rounded.Add) { onNewProject(null) }
            BrowseActionButton("New folder", Icons.Outlined.CreateNewFolder) { onNewFolder(null) }
        }
        Spacer(modifier = Modifier.height(6.dp))

        if (entries.isEmpty() && boards.isEmpty()) {
            Box(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                EmptyState(
                    title = "No projects yet",
                    body = "Create a project here to organise your tasks.",
                    framed = false,
                    doodle = { BrowseIllustration() },
                )
            }
            return@Column
        }

        LazyColumn(
            modifier = Modifier.weight(1f),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 120.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (boards.isNotEmpty()) {
                item(key = "browse-boards-label") {
                    Text(
                        text = "BOARDS",
                        style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 1.0.sp),
                        fontWeight = FontWeight.Bold,
                        color = colors.faint,
                        modifier = Modifier.padding(start = 4.dp, top = 6.dp, bottom = 2.dp),
                    )
                }
                items(boards, key = { "board-${it.id}" }) { board ->
                    val view = remember(db, board) {
                        db?.let { boardView(it, board) }
                    }
                    val cardCount = view?.columns?.sumOf { it.count } ?: 0
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(20.dp))
                            .background(colors.card)
                            .clickable { onOpenBoard(board) }
                            .padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(13.dp))
                                .background(colors.accent.copy(alpha = 0.13f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                Icons.Rounded.ViewKanban,
                                contentDescription = null,
                                tint = colors.accent,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                        Spacer(modifier = Modifier.width(11.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = board.name,
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.W600),
                                color = colors.ink,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "${board.columns.size} columns · $cardCount cards",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.faint,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Icon(
                            Icons.Rounded.ChevronRight,
                            contentDescription = null,
                            tint = colors.faint,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
                if (entries.isNotEmpty()) {
                    item(key = "browse-projects-label") {
                        Text(
                            text = "PROJECTS & FOLDERS",
                            style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 1.0.sp),
                            fontWeight = FontWeight.Bold,
                            color = colors.faint,
                            modifier = Modifier.padding(start = 4.dp, top = 8.dp, bottom = 2.dp),
                        )
                    }
                }
            }
            items(entries) { entry ->
                when (entry) {
                    is BrowseEntry.Folder -> {
                        var menu by remember { mutableStateOf(false) }
                        val projectCount = projects.count {
                            it.folder == entry.folder.id &&
                                !it.isArchived && it.isOpen
                        }
                        val folderExpanded = entry.folder.id in expandedFolders
                        val toggleFolder = {
                            expandedFolders = if (folderExpanded) {
                                expandedFolders - entry.folder.id
                            } else {
                                expandedFolders + entry.folder.id
                            }
                        }
                        Box(modifier = Modifier.fillMaxWidth().padding(start = (entry.depth * 14).dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(FlowSmallCardShape)
                                    .background(colors.card)
                                    .clickable(onClick = toggleFolder)
                                    .padding(start = 6.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                IconButton(
                                    onClick = toggleFolder,
                                    modifier = Modifier.size(34.dp),
                                ) {
                                    Icon(
                                        imageVector = if (folderExpanded) {
                                            Icons.Rounded.ExpandMore
                                        } else {
                                            Icons.Rounded.ChevronRight
                                        },
                                        contentDescription = if (folderExpanded) {
                                            "Collapse folder"
                                        } else {
                                            "Expand folder"
                                        },
                                        tint = colors.faint,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                                Box(
                                    modifier = Modifier
                                        .size(36.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(colors.field),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = Icons.Outlined.FolderOpen,
                                        contentDescription = null,
                                        tint = colors.accent,
                                        modifier = Modifier.size(19.dp),
                                    )
                                }
                                Spacer(modifier = Modifier.width(11.dp))
                                Text(
                                    text = entry.folder.name,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = colors.ink,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(50))
                                        .background(colors.field)
                                        .padding(horizontal = 8.dp, vertical = 3.dp),
                                ) {
                                    Text(
                                        text = "$projectCount",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.faint,
                                    )
                                }
                                Box {
                                    IconButton(
                                        onClick = { menu = true },
                                        modifier = Modifier.size(34.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.MoreVert,
                                            contentDescription = "Folder actions",
                                            tint = colors.faint,
                                            modifier = Modifier.size(19.dp),
                                        )
                                    }
                                    DropdownMenu(
                                        expanded = menu,
                                        onDismissRequest = { menu = false },
                                        containerColor = colors.raised,
                                        shape = RoundedCornerShape(20.dp),
                                    ) {
                                        DropdownMenuItem(
                                            text = { Text("Edit folder") },
                                            onClick = {
                                                menu = false
                                                onEditFolder(entry.folder)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("New project here") },
                                            onClick = {
                                                menu = false
                                                onNewProject(entry.folder.id)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("New folder inside") },
                                            onClick = {
                                                menu = false
                                                onNewFolder(entry.folder.id)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("Lock folder") },
                                            onClick = {
                                                menu = false
                                                onLockFolder(entry.folder)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("Delete folder", color = colors.danger) },
                                            onClick = {
                                                menu = false
                                                onDeleteFolder(entry.folder)
                                            },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    is BrowseEntry.Locked -> {
                        val label = if (entry.item.kind == "folder") "Locked folder" else "Locked project"
                        val savedName = entry.item.name?.takeIf { it.isNotBlank() }
                        val title = savedName ?: label
                        val detail = if (savedName != null) label else "Unlock in Settings → Privacy"
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(start = (entry.depth * 14).dp),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(FlowSmallCardShape)
                                    .background(colors.card)
                                    .padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(38.dp)
                                        .clip(RoundedCornerShape(13.dp))
                                        .background(colors.field),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = Icons.Outlined.Lock,
                                        contentDescription = label,
                                        tint = colors.faint,
                                        modifier = Modifier.size(19.dp),
                                    )
                                }
                                Spacer(modifier = Modifier.width(11.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = title,
                                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.W600),
                                        color = colors.ink,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = detail,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.faint,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                    }

                    is BrowseEntry.Project -> {
                        var menu by remember { mutableStateOf(false) }
                        val projectTasks = db?.tasks?.values?.filter {
                            it.project == entry.project.id && it.trashedAt == null
                        }.orEmpty()
                        val total = projectTasks.size
                        val done = projectTasks.count { it.completed }
                        val active = projectTasks.count { it.isActive }
                        val stalled = entry.project.status == "active" &&
                            entry.project.kind != "single_actions" &&
                            total > 0 && active == 0
                        val tone = when {
                            stalled || entry.project.status == "on_hold" -> colors.warning
                            entry.project.status == "done" -> colors.success
                            active > 0 -> colors.accent
                            else -> colors.faint
                        }
                        val meta = when {
                            entry.project.status == "done" -> "Done · $done ${if (done == 1) "task" else "tasks"}"
                            entry.project.status == "dropped" -> "Dropped"
                            entry.project.status == "on_hold" -> "$active active · On hold"
                            total == 0 -> "No tasks yet"
                            stalled -> "All caught up · Stalled"
                            else -> "$active active · $done/$total done"
                        }
                        Box(modifier = Modifier.fillMaxWidth().padding(start = (entry.depth * 14).dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(20.dp))
                                    .background(colors.card)
                                    .clickable { onOpen(entry.project) }
                                    .padding(start = 12.dp, end = 6.dp, top = 10.dp, bottom = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(38.dp)
                                        .clip(RoundedCornerShape(13.dp))
                                        .background(tone.copy(alpha = 0.13f)),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = projectIcon(entry.project.icon),
                                        contentDescription = null,
                                        tint = tone,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                                Spacer(modifier = Modifier.width(11.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = entry.project.name,
                                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.W600),
                                        color = colors.ink,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = meta,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = if (stalled || entry.project.status == "on_hold") {
                                            colors.warning
                                        } else {
                                            colors.faint
                                        },
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                Box {
                                    IconButton(
                                        onClick = { menu = true },
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.MoreVert,
                                            contentDescription = "Project actions",
                                            tint = colors.faint,
                                            modifier = Modifier.size(19.dp),
                                        )
                                    }
                                    DropdownMenu(
                                        expanded = menu,
                                        onDismissRequest = { menu = false },
                                        containerColor = colors.raised,
                                        shape = RoundedCornerShape(20.dp),
                                    ) {
                                        DropdownMenuItem(
                                            text = { Text("Edit project") },
                                            onClick = {
                                                menu = false
                                                onEditProject(entry.project)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("Archive") },
                                            onClick = {
                                                menu = false
                                                onArchiveProject(entry.project)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("Lock project") },
                                            onClick = {
                                                menu = false
                                                onLockProject(entry.project)
                                            },
                                        )
                                        DropdownMenuItem(
                                            text = { Text("Delete project", color = colors.danger) },
                                            onClick = {
                                                menu = false
                                                onDeleteProject(entry.project)
                                            },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun BrowseActionButton(label: String, icon: ImageVector, onClick: () -> Unit) {
    val colors = flow
    Surface(
        onClick = onClick,
        shape = CircleShape,
        color = colors.card,
        contentColor = colors.ink,
        modifier = Modifier.height(42.dp),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 15.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(icon, contentDescription = null, tint = colors.accent, modifier = Modifier.size(18.dp))
            Spacer(modifier = Modifier.width(7.dp))
            Text(label, style = MaterialTheme.typography.labelLarge, color = colors.ink)
        }
    }
}

@OptIn(
    androidx.compose.material3.ExperimentalMaterial3Api::class,
    androidx.compose.foundation.layout.ExperimentalLayoutApi::class,
)
@Composable
private fun ProjectPage(
    project: ProjectDto,
    db: Db?,
    sort: String,
    group: String,
    priority: String,
    showCompleted: Boolean,
    availableOnly: Boolean,
    swipeActions: Boolean,
    pending: Set<String>,
    onToggle: (TaskView) -> Unit,
    onClick: (TaskView) -> Unit,
    onTrash: (TaskView) -> Unit,
    onEdit: () -> Unit,
    onToggleCompleted: (Boolean) -> Unit,
    onToggleAvailable: (Boolean) -> Unit,
    onStatus: () -> Unit,
    onKind: () -> Unit,
    onReview: () -> Unit,
    noteColors: Boolean = true,
    onAddHeading: () -> Unit,
    onRenameHeading: (ProjectHeadingDto) -> Unit,
    onDeleteHeading: (ProjectHeadingDto) -> Unit,
    onMoveHeading: (ProjectHeadingDto, String?) -> Unit,
) {
    val colors = flow
    val allIds = remember(db, project.id) {
        db?.projectTaskIds(project.id, includeCompleted = true).orEmpty()
    }
    val total = remember(db, project.id, allIds) { allIds.size }
    val done = remember(db, project.id, allIds) {
        allIds.count { id -> db?.tasks?.get(id)?.completed == true }
    }
    val completedRoots = remember(db, project.id, allIds) {
        allIds.count { id ->
            val task = db?.tasks?.get(id) ?: return@count false
            task.completed && task.parent == null
        }
    }
    val views = remember(db, project.id, showCompleted) {
        val ids = db?.projectTaskIds(project.id, includeCompleted = showCompleted).orEmpty()
        db?.taskViews(includeCompleted = showCompleted, includeArchived = project.isArchived)
            ?.filter { it.id in ids }
            ?.map { it.copy(projectName = null) }
            .orEmpty()
    }
    val children = remember(db, showCompleted, project.isArchived) {
        db?.childrenByParent(includeCompleted = showCompleted, includeArchived = project.isArchived)
            ?.mapValues { (_, list) -> list.map { it.copy(projectName = null) } }
            .orEmpty()
    }
    val roots = remember(views) { views.filter { it.parent == null } }
    val sorted = remember(roots, sort) { sortTasks(roots, sort) }
    val visible = remember(sorted, availableOnly, priority, db) {
        filterViewTasks(db, sorted, priority, availableOnly)
    }
    val useHeadings = group == "none" && project.headings.isNotEmpty()
    val headingSections = remember(visible, project.headings, db) {
        db?.projectSections(project, visible).orEmpty()
    }
    var collapsedKey by rememberSaveable(project.id) { mutableStateOf("") }
    val collapsedHeadings = remember(collapsedKey) {
        collapsedKey.split(',').filter { it.isNotBlank() }.toSet()
    }
    val sections = remember(visible, group, sort, db) {
        when (group) {
            "none" -> taskSections(visible, sort)
            "due" -> taskSections(visible, "due")
            "defer" -> taskSections(visible, "defer")
            "priority" -> taskSections(visible, "priority")
            "created" -> taskSections(visible, "created")
            "completed" -> taskSections(visible, "completed_at")
            else -> {
                val map = LinkedHashMap<String, MutableList<TaskView>>()
                visible.forEach { task ->
                    map.getOrPut(groupLabel(db, task, group)) { mutableListOf() }.add(task)
                }
                map.map { TaskSection(it.key, it.value.toList()) }
            }
        }
    }
    val statusLabel = project.status
        .replace('_', ' ')
        .replaceFirstChar { it.uppercase() }
    val kindLabel = when (project.kind) {
        "sequential" -> "Sequential"
        "single_actions" -> "Single action"
        else -> "Parallel"
    }
    Column(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .padding(bottom = 10.dp)
                .clip(FlowCardShape)
                .background(colors.card)
                .padding(18.dp),
        ) {
            Row(verticalAlignment = Alignment.Top) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(colors.accent.copy(alpha = 0.12f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = projectIcon(project.icon),
                        contentDescription = null,
                        tint = colors.accent,
                        modifier = Modifier.size(20.dp),
                    )
                }
                Spacer(modifier = Modifier.width(12.dp))
                FlowRow(
                    modifier = Modifier.weight(1f),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ProjectChip(statusLabel, onClick = onStatus)
                    ProjectChip(kindLabel, onClick = onKind)
                    ProjectChip("Review in ${project.reviewIntervalDays}d", onClick = onEdit)
                }
                IconButton(onClick = onEdit, modifier = Modifier.size(36.dp)) {
                    Icon(
                        imageVector = Icons.Outlined.Edit,
                        contentDescription = "Edit project",
                        tint = colors.faint,
                        modifier = Modifier.size(19.dp),
                    )
                }
            }
            if (total > 0) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    LinearProgressIndicator(
                        progress = { done.toFloat() / total },
                        modifier = Modifier.weight(1f).height(6.dp).clip(CircleShape),
                        color = colors.accent,
                        trackColor = colors.hairline,
                        drawStopIndicator = {},
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = "$done of $total",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
            } else {
                Text(
                    text = "Everything is done",
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.faint,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
            val dates = listOfNotNull(
                project.due?.let { "Due ${it.label()}" },
                project.defer?.let { "Defer ${it.label()}" },
                project.planned?.let { "Planned ${it.label()}" },
            )
            if (dates.isNotEmpty()) {
                Text(
                    text = dates.joinToString(" · "),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
            if (project.notes.isNotBlank()) {
                RichNotes(
                    notes = project.notes,
                    color = colors.ink,
                    baseSize = 13.sp,
                    baseLineHeight = 19.sp,
                    colored = noteColors,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp),
                )
            }
            Row(
                modifier = Modifier.padding(top = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Review now",
                    style = MaterialTheme.typography.labelLarge,
                    color = colors.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(percent = 50))
                        .background(colors.accent.copy(alpha = 0.14f))
                        .clickable(onClick = onReview)
                        .padding(horizontal = 14.dp, vertical = 7.dp),
                )
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(percent = 50))
                        .background(colors.field)
                        .border(
                            1.dp,
                            colors.hairline.copy(alpha = 0.8f),
                            RoundedCornerShape(percent = 50),
                        )
                        .clickable(onClick = onAddHeading)
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = null,
                        tint = colors.accent,
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(modifier = Modifier.width(4.dp))
                    Text(
                        text = "Add heading",
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.ink,
                    )
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            ProjectToggle("Completed", showCompleted, onToggleCompleted)
            ProjectToggle("Available", availableOnly, onToggleAvailable)
        }
        val emptyText = when {
            roots.isEmpty() && completedRoots > 0 -> "All caught up."
            project.status == "on_hold" -> "This project is on hold."
            roots.isEmpty() -> "Nothing here yet."
            else -> "No tasks match."
        }
        if (useHeadings) {
            LazyColumn(
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(bottom = 100.dp),
            ) {
                headingSections.forEach { section ->
                    val heading = section.heading
                    if (heading != null) {
                        val expanded = heading.id !in collapsedHeadings
                        item(key = "project-heading-${heading.id}") {
                            val headingIndex = project.headings.indexOfFirst { it.id == heading.id }
                            ProjectHeadingRow(
                                title = heading.title,
                                expanded = expanded,
                                count = section.tasks.size,
                                onToggle = {
                                    collapsedKey = if (heading.id in collapsedHeadings) {
                                        (collapsedHeadings - heading.id).joinToString(",")
                                    } else {
                                        (collapsedHeadings + heading.id).joinToString(",")
                                    }
                                },
                                onRename = { onRenameHeading(heading) },
                                onDelete = { onDeleteHeading(heading) },
                                onMoveUp = if (headingIndex > 0) {
                                    {
                                        onMoveHeading(
                                            heading,
                                            project.headings[headingIndex - 1].id,
                                        )
                                    }
                                } else {
                                    null
                                },
                                onMoveDown = if (
                                    headingIndex >= 0 && headingIndex < project.headings.lastIndex
                                ) {
                                    {
                                        onMoveHeading(
                                            heading,
                                            project.headings.getOrNull(headingIndex + 2)?.id,
                                        )
                                    }
                                } else {
                                    null
                                },
                            )
                        }
                        if (expanded) {
                            items(section.tasks, key = { "project-task-${it.id}" }) { task ->
                                TaskTreeItem(
                                    task = task,
                                    children = children,
                                    pending = task.id in pending,
                                    swipeActions = swipeActions,
                                    depth = 0,
                                    onToggle = onToggle,
                                    onTrash = onTrash,
                                    onClick = onClick,
                                )
                            }
                        }
                    } else {
                        items(section.tasks, key = { "project-task-${it.id}" }) { task ->
                            TaskTreeItem(
                                task = task,
                                children = children,
                                pending = task.id in pending,
                                swipeActions = swipeActions,
                                depth = 0,
                                onToggle = onToggle,
                                onTrash = onTrash,
                                onClick = onClick,
                            )
                        }
                    }
                }
                if (visible.isEmpty()) {
                    item(key = "project-empty") {
                        Text(
                            text = emptyText,
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.faint,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 20.dp, vertical = 28.dp),
                        )
                    }
                }
                if (!showCompleted && completedRoots > 0) {
                    item(key = "completed-roots-footer") {
                        CompletedRootsFooter(completedRoots) { onToggleCompleted(true) }
                    }
                }
            }
        } else if (visible.isEmpty()) {
            Column(
                modifier = Modifier.fillMaxWidth().weight(1f),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    text = emptyText,
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                )
                if (!showCompleted && completedRoots > 0) {
                    Spacer(modifier = Modifier.height(8.dp))
                    CompletedRootsFooter(completedRoots) { onToggleCompleted(true) }
                }
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(bottom = 100.dp),
            ) {
                sections.forEach { (label, items) ->
                    if (label != null) {
                        item(key = "section-$label") { SectionLabel(label) }
                    }
                    items(items, key = { it.id }) { task ->
                        TaskTreeItem(
                            task = task,
                            children = children,
                            pending = task.id in pending,
                            swipeActions = swipeActions,
                            depth = 0,
                            onToggle = onToggle,
                            onTrash = onTrash,
                            onClick = onClick,
                        )
                    }
                }
                if (!showCompleted && completedRoots > 0) {
                    item(key = "completed-roots-footer") {
                        CompletedRootsFooter(completedRoots) { onToggleCompleted(true) }
                    }
                }
            }
        }
    }
}

@Composable
private fun ProjectHeadingRow(
    title: String,
    expanded: Boolean,
    count: Int,
    onToggle: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
    onMoveUp: (() -> Unit)?,
    onMoveDown: (() -> Unit)?,
) {
    val colors = flow
    var menu by remember { mutableStateOf(false) }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 6.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onToggle)
                .padding(start = 16.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = if (expanded) Icons.Rounded.ExpandMore else Icons.Rounded.ChevronRight,
                contentDescription = if (expanded) "Collapse $title" else "Expand $title",
                tint = colors.accent,
                modifier = Modifier.size(18.dp),
            )
            Spacer(modifier = Modifier.width(4.dp))
            Box(
                modifier = Modifier
                    .width(3.dp)
                    .height(14.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(colors.accent),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = title,
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.Bold,
                color = colors.accent,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (count > 0) {
                Text(
                    text = "$count",
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.faint,
                )
            }
            Box {
                IconButton(onClick = { menu = true }, modifier = Modifier.size(32.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.MoreVert,
                        contentDescription = "Heading actions",
                        tint = colors.faint,
                        modifier = Modifier.size(18.dp),
                    )
                }
                DropdownMenu(
                    expanded = menu,
                    onDismissRequest = { menu = false },
                    containerColor = colors.raised,
                    shape = RoundedCornerShape(18.dp),
                ) {
                    DropdownMenuItem(
                        text = { Text("Rename heading", color = colors.ink) },
                        onClick = {
                            menu = false
                            onRename()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Move up", color = colors.ink) },
                        enabled = onMoveUp != null,
                        onClick = {
                            menu = false
                            onMoveUp?.invoke()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Move down", color = colors.ink) },
                        enabled = onMoveDown != null,
                        onClick = {
                            menu = false
                            onMoveDown?.invoke()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Delete heading", color = colors.danger) },
                        onClick = {
                            menu = false
                            onDelete()
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun CompletedRootsFooter(count: Int, onClick: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.ChevronRight,
            contentDescription = null,
            tint = colors.faint,
            modifier = Modifier.size(16.dp),
        )
        Spacer(modifier = Modifier.width(8.dp))
        Text(
            text = "Completed ($count)",
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.SemiBold,
            color = colors.ink,
        )
    }
}

@Composable
private fun ProjectChip(label: String, onClick: () -> Unit) {
    val colors = flow
    Text(
        text = label,
        style = MaterialTheme.typography.labelSmall,
        color = colors.ink.copy(alpha = 0.72f),
        modifier = Modifier
            .clip(CircleShape)
            .background(colors.field)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 6.dp),
    )
}

@Composable
private fun ProjectToggle(
    label: String,
    selected: Boolean,
    onChange: (Boolean) -> Unit,
) {
    val colors = flow
    Text(
        text = label,
        style = MaterialTheme.typography.labelLarge,
        color = if (selected) colors.onAccent else colors.ink,
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) colors.accent else colors.card)
            .border(
                1.dp,
                if (selected) Color.Transparent else colors.hairline.copy(alpha = 0.8f),
                CircleShape,
            )
            .clickable { onChange(!selected) }
            .padding(horizontal = 14.dp, vertical = 8.dp),
    )
}

@Composable
private fun DueNowDialog(
    tasks: List<TaskView>,
    noteColors: Boolean = true,
    onDismiss: () -> Unit,
    onToggle: (TaskView) -> Unit,
) {
    val colors = flow
    var selectedId by remember { mutableStateOf<String?>(null) }
    val selected = tasks.firstOrNull { it.id == selectedId }
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(colors.background)
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = if (selected == null) "Due now" else "Task",
                        style = MaterialTheme.typography.headlineMedium,
                        color = colors.ink,
                    )
                    Text(
                        text = if (selected != null) {
                            selected.projectName ?: "Inbox"
                        } else if (tasks.size == 1) {
                            "1 reminder"
                        } else {
                            "${tasks.size} reminders"
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                    )
                }
                if (selected != null) {
                    Text(
                        text = "Back",
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(percent = 50))
                            .background(colors.field)
                            .clickable { selectedId = null }
                            .padding(horizontal = 16.dp, vertical = 9.dp),
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                }
                Text(
                    text = "Close",
                    style = MaterialTheme.typography.labelLarge,
                    color = colors.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(percent = 50))
                        .background(colors.field)
                        .clickable(onClick = onDismiss)
                        .padding(horizontal = 16.dp, vertical = 9.dp),
                )
            }
            if (selected != null) {
                DueNowDetail(
                    task = selected,
                    noteColors = noteColors,
                    modifier = Modifier.weight(1f),
                    onToggle = { onToggle(selected) },
                )
            } else {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .verticalScroll(rememberScrollState()),
                ) {
                    tasks.forEach { task ->
                        TaskCardSurface(background = colors.field) {
                            TaskRow(
                                task = task,
                                onToggle = { onToggle(task) },
                                onClick = { selectedId = task.id },
                            )
                        }
                    }
                    if (tasks.isEmpty()) {
                        Text(
                            text = "Everything is done.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.faint,
                            modifier = Modifier.padding(24.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun DueNowDetail(
    task: TaskView,
    noteColors: Boolean = true,
    modifier: Modifier = Modifier,
    onToggle: () -> Unit,
) {
    val colors = flow
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp),
    ) {
        Text(
            text = task.title,
            style = MaterialTheme.typography.headlineSmall,
            color = colors.ink,
        )
        Spacer(modifier = Modifier.height(12.dp))
        task.due?.let { detailLine("Due", it.label(), colors.ink, colors.faint) }
        task.defer?.let { detailLine("Defer", it.label(), colors.ink, colors.faint) }
        task.planned?.let { detailLine("Planned", it.label(), colors.ink, colors.faint) }
        task.priority?.let {
            detailLine("Priority", it.replaceFirstChar { c -> c.uppercase() }, colors.ink, colors.faint)
        }
        task.estimateMin?.let { detailLine("Estimate", formatEstimate(it), colors.ink, colors.faint) }
        if (task.tags.isNotEmpty()) {
            detailLine("Tags", task.tags.joinToString(" ") { "#$it" }, colors.ink, colors.faint)
        }
        if (task.checklistTotal > 0) {
            detailLine(
                "Checklist",
                "${task.checklistDone}/${task.checklistTotal}",
                colors.ink,
                colors.faint,
            )
        }
        task.blockedByTag?.let {
            detailLine("Blocked by", "#$it", colors.danger, colors.faint)
        }
        if (task.notes.isNotBlank()) {
            Spacer(modifier = Modifier.height(12.dp))
            RichNotes(
                notes = task.notes,
                color = colors.ink,
                colored = noteColors,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Spacer(modifier = Modifier.height(24.dp))
        Text(
            text = if (task.completed) "Reopen" else "Complete",
            style = MaterialTheme.typography.labelLarge,
            color = colors.accent,
            modifier = Modifier
                .clip(RoundedCornerShape(percent = 50))
                .background(colors.field)
                .clickable(onClick = onToggle)
                .padding(horizontal = 20.dp, vertical = 11.dp),
        )
        Spacer(modifier = Modifier.height(24.dp))
    }
}

@Composable
private fun detailLine(label: String, value: String, ink: androidx.compose.ui.graphics.Color, faint: androidx.compose.ui.graphics.Color) {
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = faint,
            modifier = Modifier.width(96.dp),
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            color = ink,
            modifier = Modifier.weight(1f),
        )
    }
}

/// Build a normal task row for the Due now sheet from the batch ids.
private fun dueTaskView(db: Db, id: String, pending: Set<String>): TaskView? {
    val task = db.tasks[id] ?: return null
    if (task.trashedAt != null) return null
    return db.viewOf(task, pending)
}

@Composable
fun SheetHandle() {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 12.dp, bottom = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .width(40.dp)
                .height(5.dp)
                .clip(CircleShape)
                .background(flow.faint.copy(alpha = 0.35f)),
        )
    }
}

private fun isTaskDescendant(db: dev.flowlist.android.data.Db, ancestorId: String, candidateId: String): Boolean {
    var current = db.tasks[candidateId]?.parent
    while (current != null) {
        if (current == ancestorId) return true
        current = db.tasks[current]?.parent
    }
    return false
}
