package dev.flowlist.android.ui

import android.Manifest
import android.app.AlarmManager
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material.icons.outlined.Palette
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Checklist
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.rounded.Numbers
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.Place
import androidx.compose.material.icons.rounded.PhoneAndroid
import androidx.compose.material.icons.rounded.Settings as SettingsIcon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material3.AlertDialog
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import dev.flowlist.android.widget.FlowlistWidgetReceiver
import dev.flowlist.android.widget.WidgetUpdater
import androidx.glance.appwidget.updateAll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import dev.flowlist.android.data.VaultInfoDto
import dev.flowlist.android.data.blocksMacSync
import dev.flowlist.android.data.VaultBiometric
import dev.flowlist.android.data.AppPreferences
import dev.flowlist.android.data.PhoneCalendar
import dev.flowlist.android.data.PhoneCalendarStore
import dev.flowlist.android.data.AppState
import dev.flowlist.android.data.SettingsDto
import dev.flowlist.android.R
import dev.flowlist.android.data.PerspectiveDto
import dev.flowlist.android.data.SidebarDto
import dev.flowlist.android.data.TagDto
import dev.flowlist.android.notify.DeviceLocation
import dev.flowlist.android.notify.NearbyReminders
import dev.flowlist.android.data.UpdateChecker
import dev.flowlist.android.data.UpdateInfo
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.toArgb
import dev.flowlist.android.icon.AppIcons
import dev.flowlist.android.icon.IconColor
import dev.flowlist.android.icon.IconSelection
import dev.flowlist.android.icon.IconShape
import dev.flowlist.android.icon.IconThemes
import dev.flowlist.android.icon.IconTone
import dev.flowlist.android.notify.DueNotifications
import dev.flowlist.android.notify.ItemNotifications
import dev.flowlist.android.notify.TaskReminders
import coil.compose.AsyncImage
import java.io.File
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val PRIVACY_POLICY_URL = "https://vulkan1125.github.io/flowlist/privacy/"
private const val SPONSORS_URL = "https://github.com/sponsors/Vulkan1125"
private const val ISSUES_URL = "https://github.com/Vulkan1125/flowlist/issues"
private const val WIKI_URL = "https://github.com/Vulkan1125/flowlist/wiki"

enum class SettingsSection(val label: String, val icon: ImageVector) {
    Appearance("Appearance", Icons.Outlined.Palette),
    Tasks("Tasks", Icons.Outlined.Tune),
    Library("Library", Icons.Rounded.Checklist),
    Drawer("Drawer", Icons.Outlined.Menu),
    Notifications("Notifications", Icons.Rounded.Notifications),
    Calendar("Calendar", Icons.Rounded.CalendarMonth),
    Connection("Connection", Icons.Rounded.PhoneAndroid),
    Privacy("Privacy", Icons.Outlined.Lock),
    Support("Support", Icons.Rounded.Favorite),
    About("About", Icons.Outlined.Info),
}

@Composable
fun SettingsScreen(
    state: AppState,
    section: String?,
    onSectionChange: (String?) -> Unit,
    theme: ThemeSettings,
    onThemeChange: (ThemeSettings) -> Unit,
    preferences: AppPreferences,
    onPreferencesChange: (AppPreferences) -> Unit,
    librarySettings: SettingsDto,
    onLibrarySettings: (SettingsDto) -> Unit,
    onSync: () -> Unit,
    onDisconnectMac: () -> Unit,
    onConnect: (String, String) -> Unit,
    onConnectAny: (List<String>, String) -> Unit,
    onMultiSyncRefresh: () -> Unit,
    onMultiSyncInit: () -> Unit,
    onMultiSyncRun: (String, String, String, String) -> Unit,
    onMultiSyncCompact: () -> Unit,
    onMultiSyncCompactStore: (String, String, String, String) -> Unit,
    onSaveAllPreference: (Boolean) -> Unit,
    onRemoveAllSaved: () -> Unit,
    onExportLibrary: suspend (String) -> String?,
    onImportLibrary: suspend (String, String, Boolean) -> Boolean,
    onImportEmail: suspend (ByteArray) -> Boolean,
    onRunCleanup: suspend (Int?, Int?) -> Int,
    onVaultUnlock: suspend (String) -> String?,
    onVaultUnlockRecovery: suspend (String) -> String?,
    onVaultLockNow: suspend () -> String?,
    onVaultRemoveLock: suspend () -> String?,
    onVaultSetup: () -> Unit,
    onVaultGetKey: suspend () -> String?,
    onVaultUnlockWithKey: suspend (String) -> String?,
) {
    val context = LocalContext.current
    val current = SettingsSection.entries.firstOrNull { it.name == section }
    BackHandler(enabled = current != null) { onSectionChange(null) }
    LaunchedEffect(section) {
        if (section == "Connection") onMultiSyncRefresh()
    }

    Column(
        modifier = Modifier
            .fillMaxSize(),
    ) {
        if (current == null) {
            SettingsHome(
                theme = theme,
                preferences = preferences,
                librarySettings = librarySettings,
                state = state,
                context = context,
                onOpen = { onSectionChange(it.name) },
            )
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Surface(
                    onClick = { onSectionChange(null) },
                    modifier = Modifier.size(46.dp),
                    shape = CircleShape,
                    color = flow.card,
                    contentColor = flow.ink,
                    border = BorderStroke(1.dp, flow.hairline.copy(alpha = 0.85f)),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                            contentDescription = "Back",
                            tint = flow.ink,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
                Spacer(modifier = Modifier.width(12.dp))
                Column {
                    Text(
                        text = "SETTINGS",
                        style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 1.15.sp),
                        color = flow.accent,
                    )
                    Text(
                        text = current.label,
                        style = MaterialTheme.typography.headlineMedium,
                        color = flow.ink,
                    )
                }
            }
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp)
                    .padding(top = 8.dp, bottom = 32.dp),
            ) {
                when (current) {
                    SettingsSection.Appearance -> AppearanceSettings(
                        theme = theme,
                        onThemeChange = onThemeChange,
                        preferences = preferences,
                        onPreferencesChange = onPreferencesChange,
                    )
                    SettingsSection.Tasks -> TaskSettings(preferences, onPreferencesChange)
                    SettingsSection.Library -> {
                        val attachmentPaths = (
                            state.snapshot?.db?.tasks?.values?.flatMap { it.attachments }.orEmpty() +
                                state.snapshot?.db?.projects?.values?.flatMap { it.attachments }.orEmpty()
                            ).filter { it.startsWith("/") }.distinct()
                        LibrarySettings(
                            settings = librarySettings,
                            tags = state.snapshot?.db?.tags?.values?.toList().orEmpty(),
                            onChange = onLibrarySettings,
                            attachmentTotal = attachmentPaths.size,
                            attachmentSaved = attachmentPaths.count { it in state.savedAttachments },
                            savingAttachments = state.savingAttachments,
                            saveAllAttachments = preferences.saveAllAttachments,
                            onSaveAllPreference = onSaveAllPreference,
                            hideEmptyViews = preferences.hideEmptyViews,
                            onHideEmptyViews = {
                                onPreferencesChange(preferences.copy(hideEmptyViews = it))
                            },
                            onRemoveAllSaved = onRemoveAllSaved,
                            local = state.local,
                            onExportLibrary = onExportLibrary,
                            onImportLibrary = onImportLibrary,
                            onImportEmail = onImportEmail,
                            cleanupProjectsDays = preferences.cleanupProjectsDays,
                            cleanupTasksDays = preferences.cleanupTasksDays,
                            onCleanupProjectsDaysChange = {
                                onPreferencesChange(preferences.copy(cleanupProjectsDays = it))
                            },
                            onCleanupTasksDaysChange = {
                                onPreferencesChange(preferences.copy(cleanupTasksDays = it))
                            },
                            onRunCleanup = onRunCleanup,
                        )
                    }
                    SettingsSection.Drawer -> DrawerSettings(
                        sidebar = librarySettings.sidebar,
                        saved = state.snapshot?.db?.perspectives?.values?.toList().orEmpty(),
                        onChange = { updated ->
                            onLibrarySettings(librarySettings.copy(sidebar = updated))
                        },
                    )
                    SettingsSection.Notifications -> NotificationSettings(
                        theme = theme,
                        preferences = preferences,
                        onPreferencesChange = onPreferencesChange,
                        librarySettings = librarySettings,
                        onLibrarySettings = onLibrarySettings,
                    )
                    SettingsSection.Calendar -> CalendarSettings(
                        preferences = preferences,
                        onPreferencesChange = onPreferencesChange,
                    )
                    SettingsSection.Connection -> ConnectionSettings(
                        state = state,
                        onSync = onSync,
                        onDisconnectMac = onDisconnectMac,
                        onConnect = onConnect,
                        onConnectAny = onConnectAny,
                        onMultiSyncInit = onMultiSyncInit,
                        onMultiSyncRun = onMultiSyncRun,
                        onMultiSyncCompact = onMultiSyncCompact,
                        onMultiSyncCompactStore = onMultiSyncCompactStore,
                    )
                    SettingsSection.Privacy -> VaultSettings(
                        vault = state.snapshot?.vault ?: VaultInfoDto(),
                        onUnlock = onVaultUnlock,
                        onUnlockRecovery = onVaultUnlockRecovery,
                        onLockNow = onVaultLockNow,
                        onRemoveLock = onVaultRemoveLock,
                        onSetup = onVaultSetup,
                        biometricEnabled = preferences.biometricUnlock,
                        onBiometricChange = { enabled ->
                            onPreferencesChange(preferences.copy(biometricUnlock = enabled))
                        },
                        onGetKey = onVaultGetKey,
                        onUnlockWithKey = onVaultUnlockWithKey,
                        hideLockedItems = preferences.hideLockedItems,
                        onHideLockedItemsChange = { hidden ->
                            onPreferencesChange(preferences.copy(hideLockedItems = hidden))
                        },
                    )
                    SettingsSection.Support -> SupportSettings()
                    SettingsSection.About -> AboutSettings(state)
                }
            }
        }
    }
}

@Composable
private fun SettingsHome(
    theme: ThemeSettings,
    preferences: AppPreferences,
    librarySettings: SettingsDto,
    state: AppState,
    context: Context,
    onOpen: (SettingsSection) -> Unit,
) {
    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 112.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        gridItems(SettingsSection.entries, key = { it.name }) { section ->
            SettingsTile(
                section = section,
                summary = summary(section, theme, preferences, librarySettings, state, context),
                onClick = { onOpen(section) },
            )
        }
    }
}

@Composable
private fun SettingsTile(
    section: SettingsSection,
    summary: String,
    onClick: () -> Unit,
) {
    val colors = flow
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .height(170.dp)
            .clip(FlowCardShape)
            .background(colors.card)
            .clickable(onClick = onClick)
            .padding(15.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(15.dp))
                    .background(colors.accent.copy(alpha = 0.12f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    section.icon,
                    contentDescription = null,
                    tint = colors.accent,
                    modifier = Modifier.size(22.dp),
                )
            }
            Spacer(modifier = Modifier.weight(1f))
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(CircleShape)
                    .background(colors.field),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    Icons.Rounded.ChevronRight,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(17.dp),
                )
            }
        }
        Spacer(modifier = Modifier.height(12.dp))
        Text(
            section.label,
            style = MaterialTheme.typography.titleMedium,
            color = colors.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(modifier = Modifier.height(2.dp))
        Text(
            text = summary,
            style = MaterialTheme.typography.labelSmall.copy(lineHeight = 16.sp),
            color = colors.faint,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private fun summary(
    section: SettingsSection,
    theme: ThemeSettings,
    preferences: AppPreferences,
    library: SettingsDto,
    state: AppState,
    context: Context,
): String = when (section) {
    SettingsSection.Appearance -> buildString {
        append("${theme.family.label} / ${theme.darkFamily.label} · ${theme.mode.name.lowercase()}")
        append(
            when {
                preferences.matchThemeBackground -> " · theme background"
                preferences.hasAnyWallpaper -> " · background"
                else -> " · ambient"
            },
        )
    }
    SettingsSection.Tasks -> "Opens ${preferences.startTab.replaceFirstChar { it.uppercase() }} · week starts ${if (preferences.weekStartsMonday) "Monday" else "Sunday"}"
    SettingsSection.Library -> "Review ${library.defaultReviewDays}d · trash ${if (library.trashRetentionDays == 0) "forever" else "${library.trashRetentionDays}d"}"
    SettingsSection.Drawer -> buildString {
        val hidden = library.sidebar.hidden.size
        append(if (hidden == 0) "Everything shown" else "$hidden hidden")
        if (!library.sidebar.showSaved) append(" · saved hidden")
    }
    SettingsSection.Notifications -> buildString {
        append(if (DueNotifications.enabled(context)) "Due on" else "Due off")
        if (dev.flowlist.android.BuildConfig.ARRIVAL_REMINDERS) {
            append(" · ")
            append(if (preferences.nearbyReminders) "geotags on" else "geotags off")
        }
        append(if (preferences.fullScreenReminders) " · full-screen on" else " · full-screen off")
    }
    SettingsSection.Calendar -> when {
        !PhoneCalendarStore.hasPermission(context) ->
            if (preferences.calendarEvents) "Permission needed" else "Off"
        !preferences.calendarEvents -> "Off"
        preferences.calendarHidden.isNotEmpty() -> "On · ${preferences.calendarHidden.size} hidden"
        else -> "On"
    }
    SettingsSection.Connection -> when {
        state.macPaired -> when {
            state.snapshot?.vault.blocksMacSync() == true ->
                "On this phone · sync paused for locked items"
            state.syncing -> "Syncing with Mac"
            state.online -> "Synced with Mac"
            else -> "On this phone · Mac offline"
        }
        state.local -> "On this phone"
        state.online -> "Connected"
        else -> "Offline"
    }
    SettingsSection.Privacy -> state.snapshot?.vault?.let { vault ->
        when {
            !vault.exists -> "No locked items"
            !vault.unlocked -> "Locked · ${vault.locked.size} hidden"
            vault.locked.isNotEmpty() -> "Unlocked · ${vault.locked.size} locked"
            else -> "Unlocked"
        }
    } ?: "No locked items"
    SettingsSection.Support -> "Sponsor Flowlist on GitHub"
    SettingsSection.About -> "Version ${dev.flowlist.android.BuildConfig.VERSION_NAME}"
}

// ---------------------------------------------------------------------------
// Sections

@Composable
private fun AppearanceSettings(
    theme: ThemeSettings,
    onThemeChange: (ThemeSettings) -> Unit,
    preferences: AppPreferences,
    onPreferencesChange: (AppPreferences) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val darkAppearance = theme.isDark()
    val accentArgb = colors.accent.toArgb()
    val autoTone = remember(theme, darkAppearance, accentArgb) {
        IconThemes.autoTone(theme, darkAppearance, accentArgb)
    }
    val initialSelection = remember { AppIcons.currentSelection(context) }
    var iconShape by remember { mutableStateOf(initialSelection.shape) }
    var iconColor by remember { mutableStateOf(initialSelection.color) }
    var wallpaperTarget by remember { mutableStateOf("shared") }
    val wallpaperPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) {
            val target = wallpaperTarget
            val current = when (target) {
                "light" -> preferences.wallpaperLight
                "dark" -> preferences.wallpaperDark
                else -> preferences.customWallpaper
            }
            scope.launch {
                val path = saveWallpaper(context, uri)
                if (path != null) {
                    val next = when (target) {
                        "light" -> preferences.copy(wallpaperLight = path, useWallpaper = true)
                        "dark" -> preferences.copy(wallpaperDark = path, useWallpaper = true)
                        else -> preferences.copy(customWallpaper = path, useWallpaper = true)
                    }
                    onPreferencesChange(next)
                    val keep = when (target) {
                        "light" -> listOf(next.wallpaperDark, next.customWallpaper)
                        "dark" -> listOf(next.wallpaperLight, next.customWallpaper)
                        else -> listOf(next.wallpaperLight, next.wallpaperDark)
                    }
                    discardWallpaper(current, keep)
                }
            }
        }
    }
    BottomBarSettings(preferences, onPreferencesChange)
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Theme") {
        ChoiceRow {
            AppearanceMode.entries.forEach { mode ->
                Pill(
                    when (mode) {
                        AppearanceMode.System -> "System"
                        AppearanceMode.Light -> "Light"
                        AppearanceMode.Dark -> "Dark"
                    },
                    theme.mode == mode,
                ) { onThemeChange(theme.copy(mode = mode)) }
            }
        }
        Spacer(modifier = Modifier.height(10.dp))
        ToggleRow(
            title = "AMOLED black",
            detail = "Pure black background in dark mode",
            checked = theme.amoled,
        ) {
            onThemeChange(theme.copy(amoled = it))
        }
        Spacer(modifier = Modifier.height(14.dp))
        SmallLabel("Light theme")
        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            items(Family.entries, key = { "light-${it.slug}" }) { family ->
                ThemeCard(family, theme.family == family, false) {
                    onThemeChange(theme.copy(family = family))
                }
            }
        }
        Spacer(modifier = Modifier.height(14.dp))
        SmallLabel("Dark theme")
        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            items(Family.entries, key = { "dark-${it.slug}" }) { family ->
                ThemeCard(family, theme.darkFamily == family, true) {
                    onThemeChange(theme.copy(darkFamily = family))
                }
            }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Background") {
        val activePath = if (preferences.wallpaperSeparate) {
            preferences.wallpaperPath(colors.dark)
        } else {
            preferences.customWallpaper
        }
        ToggleRow(
            title = "Use custom background",
            detail = when {
                preferences.wallpaperSeparate && activePath == null -> "Choose a photo for this appearance"
                activePath == null -> "Choose a photo to show behind the app"
                preferences.useWallpaper && preferences.wallpaperSeparate ->
                    "Your light and dark photos are behind the app"
                preferences.useWallpaper -> "Your photo is behind the app"
                else -> "Theme background"
            },
            checked = preferences.useWallpaper,
        ) {
            if (!it) {
                onPreferencesChange(preferences.copy(useWallpaper = false))
            } else if (activePath == null) {
                wallpaperTarget = if (preferences.wallpaperSeparate) {
                    if (colors.dark) "dark" else "light"
                } else {
                    "shared"
                }
                wallpaperPicker.launch("image/*")
            } else {
                onPreferencesChange(preferences.copy(useWallpaper = true))
            }
        }
        Spacer(modifier = Modifier.height(4.dp))
        ToggleRow(
            title = "Separate light and dark backgrounds",
            detail = "Off: one background. On: light and dark separately.",
            checked = preferences.wallpaperSeparate,
        ) { separate ->
            onPreferencesChange(
                if (separate) {
                    preferences.copy(
                        wallpaperSeparate = true,
                        wallpaperLight = preferences.wallpaperLight ?: preferences.customWallpaper,
                        wallpaperDark = preferences.wallpaperDark ?: preferences.customWallpaper,
                    )
                } else {
                    preferences.copy(
                        wallpaperSeparate = false,
                        customWallpaper = preferences.wallpaperLight
                            ?: preferences.wallpaperDark
                            ?: preferences.customWallpaper,
                    )
                },
            )
        }
        Spacer(modifier = Modifier.height(8.dp))
        if (preferences.wallpaperSeparate) {
            WallpaperSlot(
                title = "Light background",
                hint = "Shown while the app is light.",
                path = preferences.wallpaperLight,
                opacity = preferences.wallpaperOpacity,
                onChoose = {
                    wallpaperTarget = "light"
                    wallpaperPicker.launch("image/*")
                },
                onRemove = {
                    val old = preferences.wallpaperLight
                    onPreferencesChange(
                        preferences.copy(
                            wallpaperLight = null,
                            useWallpaper = preferences.useWallpaper && preferences.wallpaperDark != null,
                        ),
                    )
                    discardWallpaper(old, listOf(preferences.wallpaperDark, preferences.customWallpaper))
                },
            )
            Spacer(modifier = Modifier.height(10.dp))
            WallpaperSlot(
                title = "Dark background",
                hint = "Shown while the app is dark.",
                path = preferences.wallpaperDark,
                opacity = preferences.wallpaperOpacity,
                onChoose = {
                    wallpaperTarget = "dark"
                    wallpaperPicker.launch("image/*")
                },
                onRemove = {
                    val old = preferences.wallpaperDark
                    onPreferencesChange(
                        preferences.copy(
                            wallpaperDark = null,
                            useWallpaper = preferences.useWallpaper && preferences.wallpaperLight != null,
                        ),
                    )
                    discardWallpaper(old, listOf(preferences.wallpaperLight, preferences.customWallpaper))
                },
            )
        } else {
            WallpaperSlot(
                title = "Background",
                hint = "Shown in both light and dark modes.",
                path = preferences.customWallpaper,
                opacity = preferences.wallpaperOpacity,
                onChoose = {
                    wallpaperTarget = "shared"
                    wallpaperPicker.launch("image/*")
                },
                onRemove = {
                    val old = preferences.customWallpaper
                    onPreferencesChange(
                        preferences.copy(
                            customWallpaper = null,
                            wallpaperLight = null,
                            wallpaperDark = null,
                            useWallpaper = false,
                        ),
                    )
                    discardWallpaper(old, emptyList())
                },
            )
        }
        val anyWallpaper = if (preferences.wallpaperSeparate) {
            preferences.wallpaperLight != null || preferences.wallpaperDark != null
        } else {
            preferences.customWallpaper != null
        }
        if (anyWallpaper) {
            Spacer(modifier = Modifier.height(4.dp))
            SmallLabel("Background opacity")
            Slider(
                value = preferences.wallpaperOpacity.coerceIn(0.05f, 0.95f),
                onValueChange = {
                    onPreferencesChange(preferences.copy(wallpaperOpacity = it))
                },
                valueRange = 0.05f..0.95f,
                colors = SliderDefaults.colors(
                    thumbColor = colors.accent,
                    activeTrackColor = colors.accent,
                    inactiveTrackColor = colors.hairline,
                ),
            )
            Text(
                "${(preferences.wallpaperOpacity * 100).roundToInt()}%",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
        }
        Text(
            text = "The full-screen reminder can use these photos or the ambient background chosen in Notifications.",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
        )
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Accent") {
        ChoiceRow {
            val wallpaper = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
            Pill("Theme", theme.accentMode == AccentMode.Theme) {
                onThemeChange(theme.copy(accentMode = AccentMode.Theme))
            }
            Pill("Background", theme.accentMode == AccentMode.Wallpaper && wallpaper, wallpaper) {
                onThemeChange(theme.copy(accentMode = AccentMode.Wallpaper))
            }
            Pill("Custom", theme.accentMode == AccentMode.Custom) {
                onThemeChange(theme.copy(accentMode = AccentMode.Custom))
            }
        }
        if (theme.accentMode == AccentMode.Custom) {
            Spacer(modifier = Modifier.height(10.dp))
            LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                items(AccentPreset.entries, key = { it.key }) { preset ->
                    val tone = Color(if (colors.dark) preset.dark else preset.light)
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(tone)
                            .border(
                                if (theme.customAccent == preset) 2.dp else 1.dp,
                                if (theme.customAccent == preset) colors.ink else colors.hairline,
                                CircleShape,
                            )
                            .clickable {
                                onThemeChange(
                                    theme.copy(
                                        accentMode = AccentMode.Custom,
                                        customAccent = preset,
                                        customAccentLight = null,
                                        customAccentDark = null,
                                    ),
                                )
                            },
                    )
                }
            }
            Spacer(modifier = Modifier.height(12.dp))
            CustomAccentPicker(
                accent = colors.accent,
                onAccentChange = { argb ->
                    val picked = argb or 0xFF000000.toInt()
                    onThemeChange(
                        theme.copy(
                            accentMode = AccentMode.Custom,
                            customAccentLight = if (colors.dark) theme.customAccentLight else picked,
                            customAccentDark = if (colors.dark) picked else theme.customAccentDark,
                        ),
                    )
                },
            )
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("App icon") {
        val previewTone = iconColor.tone ?: autoTone
        val activeFamily = if (darkAppearance) theme.darkFamily else theme.family
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(
                text = "SHAPE",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                color = colors.faint,
            )
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                IconShape.entries.chunked(3).forEach { rowShapes ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        rowShapes.forEach { shape ->
                            IconPickerItem(
                                label = shape.label,
                                selected = iconShape == shape,
                                onClick = {
                                    val selection = IconSelection(shape, iconColor)
                                    AppIcons.apply(context, selection, autoTone)
                                    iconShape = shape
                                    scope.launch {
                                        WidgetUpdater.refresh(context.applicationContext)
                                    }
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                IconTilePreview(shape = shape, tone = previewTone, size = 54.dp)
                            }
                        }
                        repeat(3 - rowShapes.size) { Spacer(modifier = Modifier.weight(1f)) }
                    }
                }
            }
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = "COLOUR",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                color = colors.faint,
            )
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                IconColor.entries.chunked(4).forEach { rowColors ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        rowColors.forEach { color ->
                            val tone = color.tone ?: autoTone
                            IconPickerItem(
                                label = color.label,
                                selected = iconColor == color,
                                onClick = {
                                    val selection = IconSelection(iconShape, color)
                                    AppIcons.apply(context, selection, autoTone)
                                    iconColor = color
                                    scope.launch {
                                        WidgetUpdater.refresh(context.applicationContext)
                                    }
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                ColorSwatchPreview(tone = tone, size = 46.dp)
                            }
                        }
                        repeat(4 - rowColors.size) { Spacer(modifier = Modifier.weight(1f)) }
                    }
                }
            }
            Text(
                text = if (iconColor == IconColor.Theme) {
                    "Following ${activeFamily.label} · ${if (darkAppearance) "Dark" else "Light"}"
                } else {
                    "Manual · ${iconColor.label}"
                },
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
        }
    }
}

@Composable
private fun CalendarSettings(
    preferences: AppPreferences,
    onPreferencesChange: (AppPreferences) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(PhoneCalendarStore.hasPermission(context)) }
    var asked by rememberSaveable { mutableStateOf(false) }
    var refresh by remember { mutableStateOf(0) }
    var calendars by remember { mutableStateOf<List<PhoneCalendar>>(emptyList()) }

    fun openAppSettings() {
        runCatching {
            context.startActivity(
                Intent(
                    Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.parse("package:${context.packageName}"),
                ),
            )
        }
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        asked = true
        allowed = granted
        if (granted) {
            onPreferencesChange(preferences.copy(calendarEvents = true))
        }
        refresh += 1
    }

    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        allowed = PhoneCalendarStore.hasPermission(context)
        refresh += 1
    }

    LaunchedEffect(allowed, preferences.calendarEvents, refresh) {
        calendars = if (allowed) {
            withContext(Dispatchers.IO) { PhoneCalendarStore.calendars(context) }
        } else {
            emptyList()
        }
    }

    SettingsCard("Forecast") {
        ToggleRow(
            title = "Show Calendar events in Forecast",
            detail = if (allowed) {
                "Read-only events from this phone's calendars"
            } else {
                "Calendar access is needed to read events"
            },
            checked = preferences.calendarEvents,
        ) { on ->
            when {
                !on -> onPreferencesChange(preferences.copy(calendarEvents = false))
                allowed -> onPreferencesChange(preferences.copy(calendarEvents = true))
                !asked -> permissionLauncher.launch(Manifest.permission.READ_CALENDAR)
                else -> openAppSettings()
            }
        }
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = if (allowed) "Calendar access: Allowed" else "Calendar access: Not allowed",
            style = MaterialTheme.typography.labelMedium,
            color = if (allowed) colors.success else colors.faint,
        )
        if (!allowed) {
            TextButton(
                onClick = {
                    if (!asked) {
                        permissionLauncher.launch(Manifest.permission.READ_CALENDAR)
                    } else {
                        openAppSettings()
                    }
                },
            ) {
                Text(
                    if (!asked) "Allow Calendar access" else "Open app settings",
                    color = colors.accent,
                )
            }
        }
        Text(
            text = "Events appear under the month grid and in Agenda. Read-only; Flowlist never edits your calendars.",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
        )
    }
    if (allowed) {
        Spacer(modifier = Modifier.height(14.dp))
        SettingsCard("Calendars") {
            if (calendars.isEmpty()) {
                Text(
                    text = "No calendars are available.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                )
            } else {
                calendars.forEach { calendar ->
                    val hidden = calendar.id in preferences.calendarHidden
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(calendar.color?.let { Color(it) } ?: colors.accent),
                        )
                        Spacer(modifier = Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = calendar.title,
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.ink,
                                maxLines = 1,
                            )
                            calendar.account?.let { account ->
                                Text(
                                    text = account,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.faint,
                                    maxLines = 1,
                                )
                            }
                        }
                        Switch(
                            checked = !hidden,
                            onCheckedChange = { show ->
                                onPreferencesChange(
                                    preferences.copy(
                                        calendarHidden = if (show) {
                                            preferences.calendarHidden - calendar.id
                                        } else {
                                            preferences.calendarHidden + calendar.id
                                        },
                                    ),
                                )
                            },
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = colors.onAccent,
                                checkedTrackColor = colors.accent,
                                uncheckedThumbColor = colors.faint,
                                uncheckedTrackColor = colors.field,
                                uncheckedBorderColor = colors.hairline,
                            ),
                        )
                    }
                }
                Text(
                    text = "New calendars start on.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                )
            }
        }
    }
}

@Composable
private fun TaskSettings(preferences: AppPreferences, onChange: (AppPreferences) -> Unit) {
    val context = LocalContext.current
    SettingsCard("Startup") {
        SmallLabel("Open on")
        ChoiceRow {
            listOf("inbox" to "Inbox", "today" to "Today", "forecast" to "Forecast", "browse" to "Browse")
                .forEach { (key, label) ->
                    Pill(label, preferences.startTab == key) { onChange(preferences.copy(startTab = key)) }
                }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Dates") {
        SmallLabel("Week starts on")
        ChoiceRow {
            Pill("Monday", preferences.weekStartsMonday) { onChange(preferences.copy(weekStartsMonday = true)) }
            Pill("Sunday", !preferences.weekStartsMonday) { onChange(preferences.copy(weekStartsMonday = false)) }
        }
        Spacer(modifier = Modifier.height(14.dp))
        SmallLabel("Default time")
        ChoiceRow {
            listOf(9 to 0, 12 to 0, 18 to 0).forEach { (hour, minute) ->
                val minutes = hour * 60 + minute
                Pill("%02d:%02d".format(hour, minute), preferences.defaultTimeMinutes == minutes) {
                    onChange(preferences.copy(defaultTimeMinutes = minutes))
                }
            }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Rows") {
        ToggleRow(
            title = "Compact rows",
            detail = "Tighter spacing and a slightly smaller task title",
            checked = preferences.compactRowDensity,
        ) {
            onChange(preferences.copy(compactRowDensity = it))
        }
        ToggleRow(
            title = "Row metadata",
            detail = "Show details under each task title",
            checked = !preferences.hideRowMetadata,
        ) {
            onChange(preferences.copy(hideRowMetadata = !it))
        }
        if (!preferences.hideRowMetadata) {
            Spacer(modifier = Modifier.height(4.dp))
            SmallLabel("Under each task")
            ToggleRow(
                title = "Project",
                detail = "Project name",
                checked = preferences.showRowProject,
            ) {
                onChange(preferences.copy(showRowProject = it))
            }
            ToggleRow(
                title = "Dates",
                detail = "Due, planned, deferred and repeat",
                checked = preferences.showRowDates,
            ) {
                onChange(preferences.copy(showRowDates = it))
            }
            ToggleRow(
                title = "Tags",
                detail = "Tag names",
                checked = preferences.showRowTags,
            ) {
                onChange(preferences.copy(showRowTags = it))
            }
            ToggleRow(
                title = "Progress",
                detail = "Subtasks, checklist and estimate",
                checked = preferences.showRowProgress,
            ) {
                onChange(preferences.copy(showRowProgress = it))
            }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Notes") {
        SmallLabel("Note text size")
        ChoiceRow {
            listOf(13, 15, 17, 19).forEach { size ->
                Pill("${size}pt", preferences.noteTextSize == size) {
                    onChange(preferences.copy(noteTextSize = size))
                }
            }
        }
        Spacer(modifier = Modifier.height(8.dp))
        ToggleRow(
            title = "Colored Markdown",
            detail = "Color note headings, list markers and inline code",
            checked = preferences.noteColors,
        ) {
            onChange(preferences.copy(noteColors = it))
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Interaction") {
        ToggleRow("Haptics", "A tick on completion, drag and swipe actions", preferences.haptics) {
            onChange(preferences.copy(haptics = it))
        }
        ToggleRow("Swipe actions", "Right to complete, left to trash", preferences.swipeActions) {
            onChange(preferences.copy(swipeActions = it))
        }
        Spacer(modifier = Modifier.height(10.dp))
        SmallLabel("Trash swipes")
        ChoiceRow {
            Pill("Restore right", preferences.trashSwipe == "restore_right") {
                onChange(preferences.copy(trashSwipe = "restore_right"))
            }
            Pill("Restore left", preferences.trashSwipe == "restore_left") {
                onChange(preferences.copy(trashSwipe = "restore_left"))
            }
            Pill("Off", preferences.trashSwipe == "off") {
                onChange(preferences.copy(trashSwipe = "off"))
            }
        }
        Text(
            text = when (preferences.trashSwipe) {
                "restore_left" ->
                    "Restore left: swipe left to restore, right to delete."
                "off" ->
                    "Swipe actions are off; Restore and Delete buttons stay visible."
                else ->
                    "Restore right: swipe right to restore, left to delete."
            },
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
            modifier = Modifier.padding(top = 6.dp, bottom = 6.dp),
        )
        ToggleRow(
            "Keep completed subtasks",
            "Leave finished subtasks under the parent, struck through",
            preferences.keepCompletedSubtasks,
        ) {
            onChange(preferences.copy(keepCompletedSubtasks = it))
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Home-screen widgets") {
        Text(
            text = "Add a Today, Inbox or Upcoming widget. Each widget keeps its own theme, row count and options.",
            style = MaterialTheme.typography.bodySmall,
            color = flow.faint,
        )
        Spacer(modifier = Modifier.height(10.dp))
        Button(
            onClick = {
                AppWidgetManager.getInstance(context).requestPinAppWidget(
                    ComponentName(context, FlowlistWidgetReceiver::class.java),
                    null,
                    null,
                )
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = flow.accent,
                contentColor = flow.onAccent,
            ),
        ) {
            Text("Add widget")
        }
    }
}

@Composable
private fun GeotagSettings(
    preferences: AppPreferences,
    onChange: (AppPreferences) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    val backgroundLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }
    val foregroundLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        if (grants.values.any { it } && Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            backgroundLauncher.launch(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
        }
    }
    SettingsCard("Arrival reminders") {
        ToggleRow(
            "Location reminders",
            "Remind me when I arrive near a geotagged tag",
            preferences.nearbyReminders,
        ) {
            onChange(preferences.copy(nearbyReminders = it))
            NearbyReminders.setEnabled(context, it)
        }
        if (preferences.nearbyReminders) {
            val hasForeground = DeviceLocation.hasForeground(context)
            val hasBackground = DeviceLocation.hasBackground(context)
            when {
                !hasForeground -> TextButton(onClick = {
                    foregroundLauncher.launch(
                        arrayOf(
                            Manifest.permission.ACCESS_FINE_LOCATION,
                            Manifest.permission.ACCESS_COARSE_LOCATION,
                        ),
                    )
                }) {
                    Text("Allow location", color = colors.accent)
                }
                !hasBackground -> TextButton(onClick = {
                    backgroundLauncher.launch(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
                }) {
                    Text("Allow background location", color = colors.accent)
                }
            }
            Text(
                text = "Geotag a tag to get a reminder when you arrive within 250 m of it.",
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
            )
            TextButton(onClick = { NearbyReminders.sendTest(context) }) {
                Text("Send a test reminder", color = colors.accent)
            }
            TextButton(onClick = {
                NearbyReminders.ensureChannel(context)
                val channel = Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS).apply {
                    putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                    putExtra(Settings.EXTRA_CHANNEL_ID, NearbyReminders.CHANNEL)
                }
                runCatching { context.startActivity(channel) }.onFailure {
                    runCatching {
                        context.startActivity(
                            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).apply {
                                putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                            },
                        )
                    }
                }
            }) {
                Text("Android notification settings", color = colors.accent)
            }
        }
    }
}

@Composable
private fun DrawerSettings(
    sidebar: SidebarDto,
    saved: List<PerspectiveDto>,
    onChange: (SidebarDto) -> Unit,
) {
    val colors = flow
    val anchors = setOf("builtin:inbox", "builtin:today", "builtin:trash")

    fun toggleHidden(key: String) {
        if (key in anchors) return
        val next = if (key in sidebar.hidden) sidebar.hidden - key else sidebar.hidden + key
        onChange(sidebar.copy(hidden = next))
    }

    fun toggleCount(key: String) {
        val base = if (sidebar.countsConfigured) sidebar.countsHidden else emptySet()
        val next = if (key in base) base - key else base + key
        onChange(
            sidebar.copy(
                countsHidden = next,
                countsConfigured = true,
            ),
        )
    }

    SettingsCard("Sections") {
        ToggleRow(
            title = "Perspectives",
            detail = "Show the built-in perspectives in the drawer",
            checked = sidebar.showPerspectives,
        ) {
            onChange(sidebar.copy(showPerspectives = it))
        }
        Spacer(modifier = Modifier.height(8.dp))
        ToggleRow(
            title = "Saved views",
            detail = "Show pinned and saved perspectives in the drawer",
            checked = sidebar.showSaved,
        ) {
            onChange(sidebar.copy(showSaved = it))
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Rows") {
        Text(
            text = "Inbox, Today and Trash always stay visible.",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
            modifier = Modifier.padding(bottom = 6.dp),
        )
        Perspective.entries.forEach { item ->
            val key = "builtin:${item.key}"
            DrawerMatrixRow(
                label = item.label,
                visible = key !in sidebar.hidden || key in anchors,
                countVisible = !sidebar.isCountHidden(key),
                canHide = key !in anchors,
                onVisible = { toggleHidden(key) },
                onCount = { toggleCount(key) },
            )
        }
    }
    if (saved.isNotEmpty()) {
        Spacer(modifier = Modifier.height(14.dp))
        SettingsCard("Saved views") {
            saved.sortedBy { it.name.lowercase() }.forEach { item ->
                val key = "custom:${item.id}"
                DrawerMatrixRow(
                    label = item.name,
                    visible = key !in sidebar.hidden,
                    countVisible = !sidebar.isCountHidden(key),
                    canHide = true,
                    onVisible = { toggleHidden(key) },
                    onCount = { toggleCount(key) },
                )
            }
        }
    }
}

@Composable
private fun DrawerMatrixRow(
    label: String,
    visible: Boolean,
    countVisible: Boolean,
    canHide: Boolean,
    onVisible: () -> Unit,
    onCount: () -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
            color = if (visible) colors.ink else colors.faint,
            modifier = Modifier.weight(1f),
        )
        IconButton(
            onClick = onVisible,
            enabled = canHide,
            modifier = Modifier.size(36.dp),
        ) {
            Icon(
                imageVector = if (visible) Icons.Rounded.Visibility else Icons.Rounded.VisibilityOff,
                contentDescription = if (visible) "Hide $label" else "Show $label",
                tint = when {
                    !canHide -> colors.hairline
                    visible -> colors.accent
                    else -> colors.faint
                },
                modifier = Modifier.size(19.dp),
            )
        }
        IconButton(onClick = onCount, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = Icons.Rounded.Numbers,
                contentDescription = if (countVisible) "Hide $label count" else "Show $label count",
                tint = if (countVisible) colors.accent else colors.faint,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LibrarySettings(
    settings: SettingsDto,
    tags: List<TagDto>,
    onChange: (SettingsDto) -> Unit,
    attachmentTotal: Int,
    attachmentSaved: Int,
    savingAttachments: Boolean,
    saveAllAttachments: Boolean,
    onSaveAllPreference: (Boolean) -> Unit,
    onRemoveAllSaved: () -> Unit,
    hideEmptyViews: Boolean,
    onHideEmptyViews: (Boolean) -> Unit,
    local: Boolean,
    onExportLibrary: suspend (String) -> String?,
    onImportLibrary: suspend (String, String, Boolean) -> Boolean,
    onImportEmail: suspend (ByteArray) -> Boolean,
    cleanupProjectsDays: Int?,
    cleanupTasksDays: Int?,
    onCleanupProjectsDaysChange: (Int?) -> Unit,
    onCleanupTasksDaysChange: (Int?) -> Unit,
    onRunCleanup: suspend (Int?, Int?) -> Int,
) {
    var confirmRemove by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    var cleanupMessage by remember { mutableStateOf<String?>(null) }
    SettingsCard("Review") {
        SmallLabel("Default review interval")
        ChoiceRow {
            listOf(7, 14, 30).forEach { days ->
                Pill("${days}d", settings.defaultReviewDays == days) {
                    onChange(settings.copy(defaultReviewDays = days))
                }
            }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Saved views") {
        ToggleRow(
            title = "Hide empty views",
            detail = "Hide saved views that match nothing. Pinned views stay.",
            checked = hideEmptyViews,
        ) {
            onHideEmptyViews(it)
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Archive") {
        ToggleRow(
            title = "Archive closed projects",
            detail = "Move Done and Dropped projects out of the library automatically",
            checked = settings.autoArchiveClosedProjects,
        ) {
            onChange(settings.copy(autoArchiveClosedProjects = it))
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Forecast") {
        TagSingleSelectField(
            label = "Undated tag",
            tags = tags,
            selectedId = settings.forecastTag,
            anyLabel = "None",
            onSelect = { onChange(settings.copy(forecastTag = it)) },
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(10.dp))
        ToggleRow(
            title = "Show flagged undated tasks",
            detail = "Add the tagless flagged actions with no date to Forecast",
            checked = settings.forecastFlagged,
        ) {
            onChange(settings.copy(forecastFlagged = it))
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("History") {
        SmallLabel("Changed window")
        ChoiceRow {
            listOf(7, 14, 30).forEach { days ->
                Pill("${days}d", settings.changedDays == days) {
                    onChange(settings.copy(changedDays = days))
                }
            }
        }
        Spacer(modifier = Modifier.height(14.dp))
        SmallLabel("Keep completed tasks visible")
        ChoiceRow {
            listOf(30, 60, 90).forEach { days ->
                Pill("${days}d", settings.showCompletedDays == days) {
                    onChange(settings.copy(showCompletedDays = days))
                }
            }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Trash") {
        SmallLabel("Keep deleted tasks for")
        ChoiceRow {
            listOf(0, 7, 30, 90).forEach { days ->
                Pill(if (days == 0) "Forever" else "${days}d", settings.trashRetentionDays == days) {
                    onChange(settings.copy(trashRetentionDays = days))
                }
            }
        }
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = "These defaults live in the library, so every Flowlist surface sees them.",
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
        )
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Automatic cleanup") {
        Text(
            text = "Runs at launch and daily. Undo restores anything moved to Trash.",
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
        )
        Spacer(modifier = Modifier.height(8.dp))
        CleanupRuleSetting(
            title = "Archived projects",
            detail = "Move archived projects to Trash after",
            days = cleanupProjectsDays,
            onChange = onCleanupProjectsDaysChange,
        )
        Spacer(modifier = Modifier.height(10.dp))
        CleanupRuleSetting(
            title = "Completed tasks",
            detail = "Move completed tasks to Trash after",
            days = cleanupTasksDays,
            onChange = onCleanupTasksDaysChange,
        )
        Spacer(modifier = Modifier.height(12.dp))
        Button(
            onClick = {
                scope.launch {
                    val moved = onRunCleanup(cleanupProjectsDays, cleanupTasksDays)
                    cleanupMessage = if (moved == 0) {
                        "Nothing to clean up right now."
                    } else {
                        "Moved $moved ${if (moved == 1) "item" else "items"} to Trash."
                    }
                }
            },
            enabled = cleanupProjectsDays != null || cleanupTasksDays != null,
            colors = ButtonDefaults.buttonColors(
                containerColor = flow.field,
                contentColor = flow.ink,
                disabledContainerColor = flow.field,
                disabledContentColor = flow.faint,
            ),
        ) {
            Text("Run now")
        }
        cleanupMessage?.let {
            Spacer(modifier = Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.labelSmall, color = flow.faint)
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Offline files") {
        ToggleRow(
            title = "Save all attachments",
            detail = "Keep every attachment available offline",
            checked = saveAllAttachments,
        ) {
            onSaveAllPreference(it)
        }
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = when {
                savingAttachments -> "Saving attachments…"
                attachmentTotal == 0 -> "No attachments in the library yet."
                attachmentSaved >= attachmentTotal -> "All $attachmentTotal attachments are saved on this phone."
                else -> "$attachmentSaved of $attachmentTotal attachments saved on this phone."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = flow.faint,
        )
        Spacer(modifier = Modifier.height(12.dp))
        Button(
            onClick = { confirmRemove = true },
            enabled = attachmentSaved > 0 && !savingAttachments,
            colors = ButtonDefaults.buttonColors(
                containerColor = flow.danger.copy(alpha = 0.12f),
                contentColor = flow.danger,
                disabledContainerColor = flow.field,
                disabledContentColor = flow.faint,
            ),
        ) {
            Text("Remove all offline copies")
        }
    }

    if (local) {
        Spacer(modifier = Modifier.height(14.dp))
        BackupSettings(onExportLibrary, onImportLibrary, onImportEmail)
    }

    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            title = { Text("Remove all offline copies?") },
            text = {
                Text(
                    "Every saved offline copy is deleted from this phone. " +
                        "Original attachment files are not touched.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmRemove = false
                        onRemoveAllSaved()
                    },
                ) {
                    Text("Remove", color = flow.danger)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemove = false }) {
                    Text("Cancel", color = flow.faint)
                }
            },
            containerColor = flow.background,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun NotificationSettings(
    theme: ThemeSettings,
    preferences: AppPreferences,
    onPreferencesChange: (AppPreferences) -> Unit,
    librarySettings: SettingsDto,
    onLibrarySettings: (SettingsDto) -> Unit,
) {
    val context = LocalContext.current
    var enabled by remember { mutableStateOf(DueNotifications.enabled(context)) }
    var denied by remember { mutableStateOf(false) }
    var itemEnabled by remember { mutableStateOf(ItemNotifications.enabled(context)) }
    var itemDenied by remember { mutableStateOf(false) }
    val itemPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) {
            ItemNotifications.setEnabled(context, true)
            itemEnabled = true
            itemDenied = false
        } else {
            itemDenied = true
        }
    }
    var fullScreen by remember(preferences.fullScreenReminders) {
        mutableStateOf(preferences.fullScreenReminders)
    }
    var snoozeMinutes by remember(preferences.snoozeMinutes) {
        mutableStateOf(preferences.snoozeMinutes)
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) {
            DueNotifications.setEnabled(context, true)
            enabled = true
            denied = false
        } else {
            denied = true
        }
    }
    fun offerOverlayAccess() {
        if (!Settings.canDrawOverlays(context)) {
            runCatching {
                context.startActivity(
                    Intent(
                        Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                        Uri.parse("package:${context.packageName}"),
                    ),
                )
            }
        }
    }
    val fullPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) {
            fullScreen = true
            onPreferencesChange(preferences.copy(fullScreenReminders = true))
            TaskReminders.setEnabled(context, true)
            offerOverlayAccess()
        }
    }
    fun needsNotificationPermissionNow(): Boolean =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
            android.content.pm.PackageManager.PERMISSION_GRANTED
    fun fullScreenAllowedNow(): Boolean =
        Build.VERSION.SDK_INT < 34 ||
            context.getSystemService(NotificationManager::class.java).canUseFullScreenIntent()
    fun exactAlarmsAllowedNow(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            context.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()
    var needsNotificationPermission by remember {
        mutableStateOf(needsNotificationPermissionNow())
    }
    var canFullScreen by remember { mutableStateOf(fullScreenAllowedNow()) }
    var canExactAlarms by remember { mutableStateOf(exactAlarmsAllowedNow()) }
    var canDrawOverlays by remember { mutableStateOf(Settings.canDrawOverlays(context)) }
    // Permission screens are separate activities. Refresh when returning so a
    // granted permission removes its action button without restarting the app.
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        enabled = DueNotifications.enabled(context)
        itemEnabled = ItemNotifications.enabled(context)
        needsNotificationPermission = needsNotificationPermissionNow()
        canFullScreen = fullScreenAllowedNow()
        canExactAlarms = exactAlarmsAllowedNow()
        canDrawOverlays = Settings.canDrawOverlays(context)
    }
    SettingsCard("Item notifications") {
        ToggleRow(
            title = "Item notifications",
            detail = when {
                itemDenied -> "Allow notifications in Android settings"
                itemEnabled -> "Per-item reminders for tasks and projects"
                else -> "Off"
            },
            checked = itemEnabled,
            danger = itemDenied,
        ) {
            if (itemEnabled) {
                ItemNotifications.setEnabled(context, false)
                itemEnabled = false
            } else if (needsNotificationPermission) {
                itemPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                ItemNotifications.setEnabled(context, true)
                itemEnabled = true
                itemDenied = false
            }
        }
        if (itemEnabled) {
            Spacer(modifier = Modifier.height(4.dp))
            SmallLabel("Default notifications")
            NotificationDefaultToggle(
                title = "Defer",
                detail = "When a task becomes available",
                checked = librarySettings.defaultDeferNotification,
            ) { onLibrarySettings(librarySettings.copy(defaultDeferNotification = it)) }
            NotificationDefaultToggle(
                title = "Planned",
                detail = "On the planned date",
                checked = librarySettings.defaultPlannedNotification,
            ) { onLibrarySettings(librarySettings.copy(defaultPlannedNotification = it)) }
            NotificationDefaultToggle(
                title = "Latest start",
                detail = "Due date minus the task estimate",
                checked = librarySettings.defaultLatestStartNotification,
            ) { onLibrarySettings(librarySettings.copy(defaultLatestStartNotification = it)) }
            NotificationDefaultToggle(
                title = "Due",
                detail = "On the due date",
                checked = librarySettings.defaultDueNotification,
            ) { onLibrarySettings(librarySettings.copy(defaultDueNotification = it)) }
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Each task and project can turn these off, add relative alerts or set custom notification times.",
                style = MaterialTheme.typography.labelSmall,
                color = flow.faint,
                lineHeight = 17.sp,
            )
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Full-screen reminders") {
        ToggleRow(
            title = "Full-screen reminders",
            detail = when {
                fullScreen && !canFullScreen -> "Allow full-screen notifications in Android settings"
                fullScreen -> "Only marked tasks, projects and folders"
                else -> "Off"
            },
            checked = fullScreen,
            danger = fullScreen && !canFullScreen,
        ) {
            if (fullScreen) {
                fullScreen = false
                onPreferencesChange(preferences.copy(fullScreenReminders = false))
                TaskReminders.setEnabled(context, false)
            } else if (needsNotificationPermission) {
                fullPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                fullScreen = true
                onPreferencesChange(preferences.copy(fullScreenReminders = true))
                TaskReminders.setEnabled(context, true)
                offerOverlayAccess()
            }
        }
        if (fullScreen) {
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = "Only tasks, projects and folders marked for full-screen reminders take over the screen. Exact alarms and full-screen notifications both need permission on recent Android versions.",
                style = MaterialTheme.typography.labelSmall,
                color = flow.faint,
            )
            if (!canFullScreen) {
                TextButton(onClick = {
                    if (Build.VERSION.SDK_INT >= 34) {
                        runCatching {
                            context.startActivity(
                                Intent(
                                    Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT,
                                    Uri.parse("package:${context.packageName}"),
                                ),
                            )
                        }
                    }
                }) {
                    Text("Allow full-screen notifications", color = flow.accent)
                }
            }
            if (!canExactAlarms) {
                TextButton(onClick = {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        runCatching {
                            context.startActivity(
                                Intent(
                                    Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
                                    Uri.parse("package:${context.packageName}"),
                                ),
                            )
                        }
                    }
                }) {
                    Text("Allow exact alarms", color = flow.accent)
                }
            }
            if (!canDrawOverlays) {
                TextButton(onClick = {
                    runCatching {
                        context.startActivity(
                            Intent(
                                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                                Uri.parse("package:${context.packageName}"),
                            ),
                        )
                    }
                }) {
                    Text("Allow display over other apps", color = flow.accent)
                }
            }
            TextButton(onClick = { TaskReminders.preview(context) }) {
                Text("Preview a full-screen reminder", color = flow.accent)
            }
            ToggleRow(
                title = "Pause media",
                detail = "Pause audio and video while a reminder is on screen",
                checked = preferences.pauseMediaOnReminder,
            ) {
                onPreferencesChange(preferences.copy(pauseMediaOnReminder = it))
            }
            Spacer(modifier = Modifier.height(8.dp))
            SmallLabel("Snooze length")
            ChoiceRow {
                listOf(15, 30, 60).forEach { minutes ->
                    Pill(
                        label = if (minutes == 60) "1 hour" else "$minutes min",
                        selected = snoozeMinutes == minutes,
                    ) {
                        snoozeMinutes = minutes
                        onPreferencesChange(preferences.copy(snoozeMinutes = minutes))
                    }
                }
            }
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Reminder background") {
        ToggleRow(
            title = "Match theme",
            detail = "Use the ambient gradient for the current theme",
            checked = preferences.matchThemeBackground,
        ) {
            onPreferencesChange(
                preferences.copy(
                    matchThemeBackground = it,
                    reminderUseWallpaper = if (it) false else preferences.reminderUseWallpaper,
                ),
            )
        }
        Spacer(modifier = Modifier.height(10.dp))
        SmallLabel("Ambient")
        AmbientPicker(theme, preferences, onPreferencesChange)
        val reminderWallpaper = preferences.wallpaperPath(flow.dark)
        if (reminderWallpaper != null) {
            Spacer(modifier = Modifier.height(10.dp))
            ToggleRow(
                title = "Use custom background",
                detail = if (preferences.wallpaperSeparate) {
                    "Show this appearance's photo from Appearance"
                } else {
                    "Show the photo chosen in Appearance"
                },
                checked = preferences.reminderUseWallpaper,
            ) {
                onPreferencesChange(preferences.copy(reminderUseWallpaper = it))
            }
            if (preferences.reminderUseWallpaper) {
                SmallLabel("Background opacity")
                Slider(
                    value = preferences.reminderWallpaperOpacity.coerceIn(0.05f, 0.95f),
                    onValueChange = {
                        onPreferencesChange(preferences.copy(reminderWallpaperOpacity = it))
                    },
                    valueRange = 0.05f..0.95f,
                    colors = SliderDefaults.colors(
                        thumbColor = flow.accent,
                        activeTrackColor = flow.accent,
                        inactiveTrackColor = flow.hairline,
                    ),
                )
                Text(
                    "${(preferences.reminderWallpaperOpacity * 100).roundToInt()}%",
                    style = MaterialTheme.typography.labelSmall,
                    color = flow.faint,
                )
            }
        }
        if (reminderWallpaper != null && preferences.reminderUseWallpaper) {
            Spacer(modifier = Modifier.height(8.dp))
            AsyncImage(
                model = File(reminderWallpaper),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .size(width = 96.dp, height = 64.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .alpha(preferences.reminderWallpaperOpacity.coerceIn(0.05f, 0.95f))
                    .border(1.dp, flow.hairline, RoundedCornerShape(14.dp)),
            )
        }
        Text(
            text = "These backgrounds appear on the full-screen reminder. The app itself uses the background from Appearance.",
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
        )
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Due reminders") {
        ToggleRow(
            title = "Due reminders",
            detail = when {
                denied -> "Allow notifications in Android settings"
                enabled -> "A summary when tasks are due today"
                else -> "Off"
            },
            checked = enabled,
            danger = denied,
        ) {
            if (enabled) {
                DueNotifications.setEnabled(context, false)
                enabled = false
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
                android.content.pm.PackageManager.PERMISSION_GRANTED
            ) {
                permission.launch(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                DueNotifications.setEnabled(context, true)
                enabled = true
            }
        }
        if (enabled) {
            Spacer(modifier = Modifier.height(8.dp))
            TextButton(onClick = { DueNotifications.sendTest(context) }) {
                Text("Send a test notification", color = flow.accent)
            }
        }
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = "Android may delay a summary to save battery.",
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
        )
    }
    if (dev.flowlist.android.BuildConfig.ARRIVAL_REMINDERS) {
        Spacer(modifier = Modifier.height(14.dp))
        GeotagSettings(preferences, onPreferencesChange)
    }
}

@Composable
private fun CleanupRuleSetting(
    title: String,
    detail: String,
    days: Int?,
    onChange: (Int?) -> Unit,
) {
    ToggleRow(
        title = title,
        detail = detail,
        checked = days != null,
    ) { enabled ->
        onChange(if (enabled) 30 else null)
    }
    if (days != null) {
        Spacer(modifier = Modifier.height(4.dp))
        ChoiceRow {
            listOf(7, 30, 90, 180).forEach { option ->
                Pill("${option}d", days == option) { onChange(option) }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BackupSettings(
    onExportLibrary: suspend (String) -> String?,
    onImportLibrary: suspend (String, String, Boolean) -> Boolean,
    onImportEmail: suspend (ByteArray) -> Boolean,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var message by remember { mutableStateOf<String?>(null) }
    var importDialog by remember { mutableStateOf(false) }
    var pendingMerge by remember { mutableStateOf(true) }

    fun export(uri: Uri?, format: String, label: String) {
        if (uri == null) return
        scope.launch {
            val text = onExportLibrary(format)
            if (text == null) {
                message = "Could not export the library."
                return@launch
            }
            val saved = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(uri)?.use {
                        it.write(text.toByteArray())
                    } ?: error("Could not open the file")
                }.isSuccess
            }
            message = if (saved) "Library exported as $label." else "Could not write that file."
        }
    }

    val jsonExporter = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/json"),
    ) { uri -> export(uri, "json", "Flowlist JSON") }
    val taskPaperExporter = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("text/plain"),
    ) { uri -> export(uri, "taskpaper", "TaskPaper") }

    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val merge = pendingMerge
            scope.launch {
                val name = context.displayName(uri)
                val mime = context.contentResolver.getType(uri).orEmpty()
                val email = name.endsWith(".eml", ignoreCase = true) || mime == "message/rfc822"
                if (email) {
                    val bytes = withContext(Dispatchers.IO) {
                        runCatching {
                            context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        }.getOrNull()
                    }
                    if (bytes == null) {
                        message = "Could not read that file."
                        return@launch
                    }
                    val ok = onImportEmail(bytes)
                    message = if (ok) "Email added as a task." else "That email could not be imported."
                } else {
                    val text = withContext(Dispatchers.IO) {
                        runCatching {
                            context.contentResolver.openInputStream(uri)?.bufferedReader()?.use {
                                it.readText()
                            }
                        }.getOrNull()
                    }
                    if (text == null) {
                        message = "Could not read that file."
                        return@launch
                    }
                    val ok = onImportLibrary(text, "auto", merge)
                    message = when {
                        !ok -> "That file could not be imported."
                        merge -> "Library merged."
                        else -> "Library replaced."
                    }
                }
            }
        }
    }

    SettingsCard("Backup") {
        Text(
            text = "Export this phone's library as Flowlist JSON or TaskPaper. Import a backup or Mac export (merge or replace), TaskPaper, or a .eml message as a new task.",
            style = MaterialTheme.typography.bodySmall,
            color = flow.faint,
            lineHeight = 18.sp,
        )
        Spacer(modifier = Modifier.height(12.dp))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                onClick = { jsonExporter.launch("flowlist-backup.json") },
                colors = ButtonDefaults.buttonColors(
                    containerColor = flow.accent,
                    contentColor = flow.onAccent,
                ),
            ) {
                Text("Export JSON")
            }
            Button(
                onClick = { taskPaperExporter.launch("flowlist-backup.taskpaper") },
                colors = ButtonDefaults.buttonColors(
                    containerColor = flow.field,
                    contentColor = flow.ink,
                ),
            ) {
                Text("Export TaskPaper")
            }
            Button(
                onClick = { importDialog = true },
                colors = ButtonDefaults.buttonColors(
                    containerColor = flow.field,
                    contentColor = flow.ink,
                ),
            ) {
                Text("Import")
            }
        }
        message?.let {
            Spacer(modifier = Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.labelSmall, color = flow.faint)
        }
    }

    if (importDialog) {
        AlertDialog(
            onDismissRequest = { importDialog = false },
            title = { Text("Import into this phone?") },
            text = {
                Text(
                    "Merge keeps your current tasks and adds the file's items. Replace clears this phone's library first. Email (.eml) files always add one task.",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    importDialog = false
                    pendingMerge = true
                    importer.launch(arrayOf("*/*"))
                }) { Text("Merge", color = flow.accent) }
            },
            dismissButton = {
                Row {
                    TextButton(onClick = {
                        importDialog = false
                        pendingMerge = false
                        importer.launch(arrayOf("*/*"))
                    }) { Text("Replace", color = flow.danger) }
                    TextButton(onClick = { importDialog = false }) { Text("Cancel", color = flow.faint) }
                }
            },
            containerColor = flow.background,
        )
    }
}

private fun Context.displayName(uri: Uri): String {
    runCatching {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) return it.getString(0).orEmpty()
        }
    }
    return uri.lastPathSegment.orEmpty()
}

@Composable
private fun VaultSettings(
    vault: VaultInfoDto,
    onUnlock: suspend (String) -> String?,
    onUnlockRecovery: suspend (String) -> String?,
    onLockNow: suspend () -> String?,
    onRemoveLock: suspend () -> String?,
    onSetup: () -> Unit,
    biometricEnabled: Boolean,
    onBiometricChange: (Boolean) -> Unit,
    onGetKey: suspend () -> String?,
    onUnlockWithKey: suspend (String) -> String?,
    hideLockedItems: Boolean,
    onHideLockedItemsChange: (Boolean) -> Unit,
) {
    val colors = flow
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val biometricAvailable = remember { VaultBiometric.isAvailable(context) }
    var biometricSaved by remember { mutableStateOf(VaultBiometric.hasSavedKey(context)) }
    var secret by remember { mutableStateOf("") }
    var useRecovery by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var confirmRemove by remember { mutableStateOf(false) }

    if (!vault.exists) {
        SettingsCard("Vault") {
            Text(
                text = "Set up a passphrase once, then lock any folder or project from its action menu in Library without being asked again. You get a one-time recovery key.",
                style = MaterialTheme.typography.bodyMedium,
                color = colors.faint,
                lineHeight = 21.sp,
            )
            Spacer(modifier = Modifier.height(12.dp))
            Button(
                onClick = onSetup,
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.accent,
                    contentColor = colors.onAccent,
                ),
            ) { Text("Set up vault") }
        }
    } else {
        SettingsCard("Locked items") {
            if (vault.locked.isEmpty()) {
                Text("No items are locked right now.", style = MaterialTheme.typography.bodyMedium, color = colors.faint)
            } else {
                vault.locked.forEach { item ->
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Lock,
                            contentDescription = null,
                            tint = colors.faint,
                            modifier = Modifier.size(17.dp),
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = item.name?.takeIf { it.isNotBlank() }
                                ?: if (item.kind == "folder") "Locked folder" else "Locked project",
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.ink,
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = if (vault.unlocked) {
                    "Locked items stay open while Flowlist is in use and lock when you leave the app."
                } else {
                    "Locked items are encrypted until you unlock the vault."
                },
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
            )
            Spacer(modifier = Modifier.height(4.dp))
            ToggleRow(
                title = "Hide locked folders and projects",
                detail = "Off leaves a locked placeholder where each item sits in Library",
                checked = hideLockedItems,
            ) { hidden -> onHideLockedItemsChange(hidden) }
        }
        Spacer(modifier = Modifier.height(14.dp))
        if (!vault.unlocked) {
            SettingsCard("Unlock") {
                if (biometricEnabled && biometricSaved && biometricAvailable) {
                    Button(
                        onClick = {
                            message = null
                            VaultBiometric.unlock(
                                context = context,
                                onKey = { key ->
                                    scope.launch {
                                        busy = true
                                        val error = onUnlockWithKey(key)
                                        busy = false
                                        if (error == null) {
                                            secret = ""
                                            message = null
                                        } else {
                                            message = error
                                        }
                                    }
                                },
                                onError = { error -> message = error },
                            )
                        },
                        enabled = !busy,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = colors.accent,
                            contentColor = colors.onAccent,
                        ),
                    ) { Text("Unlock with biometrics") }
                    Spacer(modifier = Modifier.height(10.dp))
                }
                OutlinedTextField(
                    value = secret,
                    onValueChange = { secret = it; message = null },
                    label = { Text(if (useRecovery) "Recovery key" else "Passphrase") },
                    singleLine = true,
                    visualTransformation = if (useRecovery) {
                        androidx.compose.ui.text.input.VisualTransformation.None
                    } else {
                        PasswordVisualTransformation()
                    },
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(modifier = Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Button(
                        onClick = {
                            if (secret.isBlank()) return@Button
                            busy = true
                            message = null
                            scope.launch {
                                val error = if (useRecovery) {
                                    onUnlockRecovery(secret.trim())
                                } else {
                                    onUnlock(secret)
                                }
                                busy = false
                                if (error == null) {
                                    secret = ""
                                    message = null
                                } else {
                                    message = error
                                }
                            }
                        },
                        enabled = !busy && secret.isNotBlank(),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = colors.accent,
                            contentColor = colors.onAccent,
                        ),
                    ) { Text("Unlock") }
                    Spacer(modifier = Modifier.width(10.dp))
                    TextButton(
                        onClick = {
                            useRecovery = !useRecovery
                            secret = ""
                            message = null
                        },
                    ) {
                        Text(
                            if (useRecovery) "Use passphrase" else "Use recovery key",
                            color = colors.accent,
                        )
                    }
                }
                message?.let {
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.labelMedium, color = colors.danger)
                }
            }
        } else {
            SettingsCard("Vault") {
                Text(
                    text = "Locking now forgets the key until you unlock again. Removing the lock permanently decrypts everything.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.faint,
                    lineHeight = 18.sp,
                )
                Spacer(modifier = Modifier.height(6.dp))
                if (biometricAvailable) {
                    ToggleRow(
                        title = "Biometric unlock",
                        detail = if (biometricEnabled && biometricSaved) {
                            "Unlock next time with fingerprint or face"
                        } else {
                            "Save the vault key behind fingerprint or face"
                        },
                        checked = biometricEnabled && biometricSaved,
                    ) { enabled ->
                        if (!enabled) {
                            VaultBiometric.clear(context)
                            biometricSaved = false
                            onBiometricChange(false)
                            message = "Biometric unlock is off."
                        } else {
                            scope.launch {
                                val key = onGetKey()
                                if (key == null) {
                                    biometricSaved = false
                                    onBiometricChange(false)
                                    message = "Unlock with your passphrase before turning on biometric unlock."
                                    return@launch
                                }
                                busy = true
                                VaultBiometric.save(
                                    context = context,
                                    vaultKeyBase64 = key,
                                ) { ok, error ->
                                    busy = false
                                    biometricSaved = ok
                                    onBiometricChange(ok)
                                    message = if (ok) {
                                        "Biometric unlock is on."
                                    } else {
                                        error ?: "Could not turn on biometric unlock."
                                    }
                                }
                            }
                        }
                    }
                } else {
                    Text(
                        text = "Set a screen lock and enroll a fingerprint or face to use biometric unlock.",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
                Spacer(modifier = Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Button(
                        onClick = {
                            busy = true
                            message = null
                            scope.launch {
                                val error = onLockNow()
                                busy = false
                                message = error
                            }
                        },
                        enabled = !busy,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = colors.accent,
                            contentColor = colors.onAccent,
                        ),
                    ) { Text("Lock now") }
                    Spacer(modifier = Modifier.width(10.dp))
                    TextButton(
                        onClick = { confirmRemove = true },
                        enabled = !busy,
                    ) { Text("Remove lock", color = colors.danger) }
                }
                message?.let {
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.labelMedium, color = colors.danger)
                }
            }
        }
    }

    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            title = { Text("Remove lock?") },
            text = {
                Text("All locked folders and projects are decrypted and become visible again. This is one undo step.")
            },
            confirmButton = {
                TextButton(onClick = {
                    confirmRemove = false
                    busy = true
                    message = null
                    scope.launch {
                        val error = onRemoveLock()
                        busy = false
                        message = error
                    }
                }) { Text("Remove lock", color = colors.danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemove = false }) { Text("Cancel", color = colors.faint) }
            },
            containerColor = colors.sheet,
        )
    }
}

@Composable
private fun ConnectionSettings(
    state: AppState,
    onSync: () -> Unit,
    onDisconnectMac: () -> Unit,
    onConnect: (String, String) -> Unit,
    onConnectAny: (List<String>, String) -> Unit,
    onMultiSyncInit: () -> Unit,
    onMultiSyncRun: (String, String, String, String) -> Unit,
    onMultiSyncCompact: () -> Unit,
    onMultiSyncCompactStore: (String, String, String, String) -> Unit,
) {
    val colors = flow
    var confirmDisconnect by remember { mutableStateOf(false) }
    if (state.local) {
        SettingsCard("This phone") {
            Text("Local library", style = MaterialTheme.typography.labelLarge, color = colors.ink)
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Stored on this phone",
                style = MaterialTheme.typography.labelMedium,
                color = colors.success,
            )
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "Your tasks and projects live in this app's private storage. The phone works on its own; syncing with a Mac is optional.",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                lineHeight = 17.sp,
            )
        }
        Spacer(modifier = Modifier.height(14.dp))
        if (state.macPaired) {
            val syncPaused = state.snapshot?.vault.blocksMacSync() == true
            SettingsCard("Mac sync") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            state.server.ifEmpty { "Mac" },
                            style = MaterialTheme.typography.labelLarge,
                            color = colors.ink,
                        )
                        Text(
                            text = when {
                                syncPaused -> "Sync paused · locked items stay on this phone"
                                state.syncing -> "Syncing…"
                                state.online -> "Synced with Mac"
                                else -> "Mac offline · changes sync later"
                            },
                            style = MaterialTheme.typography.labelMedium,
                            color = if (!syncPaused && state.online) colors.success else colors.warning,
                        )
                    }
                    TextButton(onClick = onSync) { Text("Sync now", color = colors.accent) }
                }
                Spacer(modifier = Modifier.height(4.dp))
                Text(lastSync(state), style = MaterialTheme.typography.labelSmall, color = colors.faint)
                if (syncPaused) {
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "Locked folders and projects stay encrypted on this phone. Unlock the vault and choose Remove lock to resume Mac sync.",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                        lineHeight = 17.sp,
                    )
                }
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = "Changes made on either device are combined when the Mac is reachable. This phone always keeps its own copy.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    lineHeight = 17.sp,
                )
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = "Disconnect Mac",
                    style = MaterialTheme.typography.labelLarge,
                    color = colors.danger,
                    modifier = Modifier.fillMaxWidth().clickable { confirmDisconnect = true }.padding(vertical = 8.dp),
                )
            }
            if (confirmDisconnect) {
                AlertDialog(
                    onDismissRequest = { confirmDisconnect = false },
                    title = { Text("Disconnect from Mac?") },
                    text = {
                        Text(
                            "Your library stays on this phone and keeps working offline. Changes not yet synced stay on this phone. You can reconnect later with a new pairing code from the Mac.",
                        )
                    },
                    confirmButton = {
                        TextButton(onClick = { confirmDisconnect = false; onDisconnectMac() }) {
                            Text("Disconnect", color = colors.danger)
                        }
                    },
                    dismissButton = { TextButton(onClick = { confirmDisconnect = false }) { Text("Cancel") } },
                    containerColor = colors.sheet,
                )
            }
        } else {
            SettingsCard("Sync with a Mac") {
                Text("Optional", style = MaterialTheme.typography.labelLarge, color = colors.ink)
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Connect Flowlist on your Mac to sync this library across both devices. The phone keeps working when the Mac is offline.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    lineHeight = 17.sp,
                )
                Spacer(modifier = Modifier.height(12.dp))
                MacPairingForm(
                    busy = state.syncing,
                    error = state.error,
                    onPair = onConnect,
                    onPairBases = onConnectAny,
                )
            }
        }
        Spacer(modifier = Modifier.height(14.dp))
        MultiSyncCard(
            state = state,
            onInit = onMultiSyncInit,
            onRun = onMultiSyncRun,
            onCompact = onMultiSyncCompact,
            onCompactStore = onMultiSyncCompactStore,
        )
        return
    }
    // Older companion session that has not migrated yet (normally converted
    // on launch before this screen is reachable).
    SettingsCard("This Mac") {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(state.server.ifEmpty { "Not paired" }, style = MaterialTheme.typography.labelLarge, color = colors.ink)
                Text(
                    text = if (state.online) "Connected" else "Offline",
                    style = MaterialTheme.typography.labelMedium,
                    color = if (state.online) colors.success else colors.danger,
                )
            }
            TextButton(onClick = onSync) { Text("Sync now", color = colors.accent) }
        }
        Spacer(modifier = Modifier.height(4.dp))
        Text(lastSync(state), style = MaterialTheme.typography.labelSmall, color = colors.faint)
    }
}

@Composable
private fun MultiSyncCard(
    state: AppState,
    onInit: () -> Unit,
    onRun: (String, String, String, String) -> Unit,
    onCompact: () -> Unit,
    onCompactStore: (String, String, String, String) -> Unit,
) {
    val colors = flow
    var target by remember(state.syncTarget) { mutableStateOf(state.syncTarget) }
    var token by remember(state.syncToken) { mutableStateOf(state.syncToken) }
    var caCert by remember(state.syncCaCert) { mutableStateOf(state.syncCaCert) }
    var fingerprint by remember(state.syncFingerprint) { mutableStateOf(state.syncFingerprint) }
    SettingsCard("Multi-replica sync") {
        Text(
            if (state.multiSyncEnabled) {
                val replica = state.multiSyncReplica?.takeLast(8) ?: "—"
                buildString {
                    append("Replica $replica · ${state.multiSyncLocalOps} local operation")
                    if (state.multiSyncLocalOps != 1) append("s")
                    if (state.multiSyncPrunedThrough > 0) append(" · pruned through ${state.multiSyncPrunedThrough}")
                }
            } else {
                "Not enabled on this library"
            },
            style = MaterialTheme.typography.labelMedium,
            color = if (state.multiSyncEnabled) colors.success else colors.faint,
        )
        state.multiSyncStore?.let { store ->
            Spacer(modifier = Modifier.height(2.dp))
            Text(store, style = MaterialTheme.typography.labelSmall, color = colors.faint)
        }
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            "Sync this phone's clear library with a shared folder or an HTTPS Flowlist sync server. Locked items stay on this device.",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
            lineHeight = 17.sp,
        )
        Spacer(modifier = Modifier.height(10.dp))
        OutlinedTextField(
            value = target,
            onValueChange = { target = it },
            label = { Text("Target folder or https:// URL") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(6.dp))
        OutlinedTextField(
            value = token,
            onValueChange = { token = it },
            label = { Text("Bearer token") },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(6.dp))
        OutlinedTextField(
            value = caCert,
            onValueChange = { caCert = it },
            label = { Text("CA certificate PEM (or path)") },
            maxLines = 4,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(6.dp))
        OutlinedTextField(
            value = fingerprint,
            onValueChange = { fingerprint = it },
            label = { Text("CA SHA-256 fingerprint (optional)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onInit, enabled = !state.multiSyncBusy) {
                Text(if (state.multiSyncEnabled) "Enabled" else "Enable", color = colors.accent)
            }
            TextButton(
                onClick = { onRun(target, token, caCert, fingerprint) },
                enabled = !state.multiSyncBusy,
            ) { Text(if (state.multiSyncBusy) "Syncing…" else "Sync now", color = colors.accent) }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onCompact, enabled = !state.multiSyncBusy) {
                Text("Compact log", color = colors.accent)
            }
            TextButton(
                onClick = { onCompactStore(target, token, caCert, fingerprint) },
                enabled = !state.multiSyncBusy,
            ) { Text("Compact store", color = colors.accent) }
        }
        state.multiSyncMessage?.let { message ->
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                message,
                style = MaterialTheme.typography.labelSmall,
                color = if (message.startsWith("Synced") || message.startsWith("Enabled") ||
                    message.startsWith("Sync enabled") || message.startsWith("Compacted")
                ) colors.success else colors.warning,
                lineHeight = 17.sp,
            )
        }
    }
}

@Composable
private fun SupportSettings() {
    val colors = flow
    val context = LocalContext.current
    SettingsCard("Support Flowlist") {
        Text(
            text = "Flowlist is free and open source.",
            style = MaterialTheme.typography.titleMedium,
            color = colors.ink,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "If it saves you time, you can support ongoing development through GitHub Sponsors.",
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
            lineHeight = 18.sp,
        )
        Spacer(modifier = Modifier.height(12.dp))
        Button(
            onClick = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(SPONSORS_URL)))
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = colors.accent,
                contentColor = colors.onAccent,
            ),
        ) {
            Icon(
                imageVector = Icons.Rounded.Favorite,
                contentDescription = null,
                modifier = Modifier.size(16.dp),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text("Sponsor on GitHub")
        }
    }
    Spacer(modifier = Modifier.height(14.dp))
    SettingsCard("Get help") {
        Text(
            text = "Questions, bug reports and feature requests are welcome on GitHub.",
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
            lineHeight = 18.sp,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            TextButton(onClick = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(ISSUES_URL)))
            }) { Text("Report an issue", color = colors.accent) }
            TextButton(onClick = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(WIKI_URL)))
            }) { Text("Wiki", color = colors.accent) }
        }
    }
}

@Composable
private fun AboutSettings(state: AppState) {
    val context = LocalContext.current
    var checking by remember { mutableStateOf(false) }
    var update by remember { mutableStateOf<UpdateInfo?>(null) }
    var message by remember { mutableStateOf("Check for a newer APK") }
    val scope = rememberCoroutineScope()
    SettingsCard("Flowlist") {
        Text(
            text = "Version ${dev.flowlist.android.BuildConfig.VERSION_NAME}",
            style = MaterialTheme.typography.titleMedium,
            color = flow.ink,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = if (state.macPaired) {
                "Local-first. Your tasks live on this phone and sync with your Mac when connected. No account, no cloud."
            } else if (state.local) {
                "Local-first. Your tasks live only on this phone. No account, no cloud."
            } else {
                "Local-first. Your tasks live on your Mac; this app talks to it directly. No account, no cloud."
            },
            style = MaterialTheme.typography.labelMedium,
            color = flow.faint,
            lineHeight = 18.sp,
        )
        Spacer(modifier = Modifier.height(12.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(message, style = MaterialTheme.typography.labelMedium, color = if (update != null) flow.success else flow.faint, modifier = Modifier.weight(1f))
            TextButton(
                onClick = {
                    if (update != null) {
                        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(update!!.downloadUrl)))
                    } else {
                        checking = true
                        message = "Checking…"
                        scope.launch {
                            UpdateChecker.check().fold(
                                onSuccess = { found ->
                                    checking = false
                                    update = found
                                    message = if (found == null) "Up to date" else "v${found.latest} is available"
                                },
                                onFailure = {
                                    checking = false
                                    message = "Could not check · tap to retry"
                                },
                            )
                        }
                    }
                },
                enabled = !checking,
            ) {
                Text(if (update != null) "Download" else "Check for updates", color = flow.accent)
            }
        }
        Spacer(modifier = Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            TextButton(onClick = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/Vulkan1125/flowlist")))
            }) { Text("GitHub", color = flow.accent) }
            TextButton(onClick = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/Vulkan1125/flowlist/wiki")))
            }) { Text("Wiki", color = flow.accent) }
            TextButton(onClick = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(PRIVACY_POLICY_URL)))
            }) { Text("Privacy", color = flow.accent) }
        }
    }
}

// ---------------------------------------------------------------------------
// Shared controls

@Composable
private fun WallpaperSlot(
    title: String,
    hint: String,
    path: String?,
    opacity: Float,
    onChoose: () -> Unit,
    onRemove: () -> Unit,
) {
    val colors = flow
    Column {
        Text(title, style = MaterialTheme.typography.labelLarge, color = colors.ink)
        Text(hint, style = MaterialTheme.typography.labelMedium, color = colors.faint)
        Spacer(modifier = Modifier.height(2.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = onChoose) {
                Text(
                    if (path == null) "Choose background" else "Replace background",
                    color = colors.accent,
                )
            }
            if (path != null) {
                TextButton(onClick = onRemove) {
                    Text("Remove", color = colors.danger)
                }
            }
        }
        if (path != null && File(path).exists()) {
            AsyncImage(
                model = File(path),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .size(width = 96.dp, height = 64.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .alpha(opacity.coerceIn(0.05f, 0.95f))
                    .border(1.dp, colors.hairline, RoundedCornerShape(14.dp)),
            )
        }
    }
}

@Composable
private fun SettingsCard(title: String, content: @Composable ColumnScope.() -> Unit) {
    val colors = flow
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            color = colors.ink,
            modifier = Modifier.padding(start = 4.dp, bottom = 8.dp),
        )
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .shadow(if (colors.dark) 0.dp else 1.5.dp, FlowCardShape)
                .clip(FlowCardShape)
                .background(colors.card)
                .border(1.dp, colors.hairline.copy(alpha = 0.55f), FlowCardShape)
                .padding(18.dp),
        ) {
            content()
        }
    }
}

@Composable
private fun ChoiceRow(content: @Composable () -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) { content() }
}

@Composable
private fun SmallLabel(text: String) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.6.sp,
        color = flow.faint,
        modifier = Modifier.padding(bottom = 8.dp),
    )
}

@Composable
private fun NotificationDefaultToggle(
    title: String,
    detail: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier.fillMaxWidth().clickable { onChange(!checked) }.padding(vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                title,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
            )
            Text(detail, style = MaterialTheme.typography.labelMedium, color = colors.faint)
        }
        Spacer(modifier = Modifier.width(12.dp))
        Switch(
            checked = checked,
            onCheckedChange = null,
            colors = SwitchDefaults.colors(
                checkedThumbColor = colors.onAccent,
                checkedTrackColor = colors.accent,
                uncheckedThumbColor = colors.faint,
                uncheckedTrackColor = colors.field,
                uncheckedBorderColor = colors.hairline,
            ),
        )
    }
}

@Composable
private fun ToggleRow(
    title: String,
    detail: String,
    checked: Boolean,
    danger: Boolean = false,
    onChange: (Boolean) -> Unit,
) {
    val colors = flow
    Row(
        modifier = Modifier.fillMaxWidth().clickable { onChange(!checked) }.padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                title,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
            )
            Spacer(modifier = Modifier.height(1.dp))
            Text(
                detail,
                style = MaterialTheme.typography.labelMedium,
                color = if (danger) colors.danger else colors.faint,
            )
        }
        Spacer(modifier = Modifier.width(12.dp))
        Switch(
            checked = checked,
            onCheckedChange = null,
            colors = SwitchDefaults.colors(
                checkedThumbColor = colors.onAccent,
                checkedTrackColor = colors.accent,
                uncheckedThumbColor = colors.faint,
                uncheckedTrackColor = colors.field,
                uncheckedBorderColor = colors.hairline,
            ),
        )
    }
}

@Composable
private fun Pill(label: String, selected: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(
                when {
                    selected -> colors.accent
                    else -> colors.sheet
                },
            )
            .border(
                1.dp,
                if (selected) Color.Transparent else colors.hairline.copy(alpha = 0.8f),
                CircleShape,
            )
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 15.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = when {
                !enabled -> colors.faint.copy(alpha = 0.45f)
                selected -> colors.onAccent
                else -> colors.ink
            },
        )
    }
}

@Composable
private fun BottomBarSettings(
    preferences: AppPreferences,
    onPreferencesChange: (AppPreferences) -> Unit,
) {
    val colors = flow
    val slots = resolveBottomBar(preferences.bottomBar)
    var editing by remember { mutableStateOf<Int?>(null) }

    SettingsCard("Bottom bar") {
        Text(
            text = "Pick the four perspectives on the bottom bar. Settings always stays at the far right.",
            style = MaterialTheme.typography.bodySmall,
            color = colors.faint,
        )
        ToggleRow(
            title = "Show labels",
            detail = "Names under the bottom bar icons",
            checked = preferences.bottomBarLabels,
        ) {
            onPreferencesChange(preferences.copy(bottomBarLabels = it))
        }
        Spacer(modifier = Modifier.height(2.dp))
        slots.forEachIndexed { index, item ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .clickable { editing = index }
                    .padding(vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "${index + 1}",
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.faint,
                    modifier = Modifier.width(22.dp),
                )
                Icon(
                    imageVector = item.icon,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(18.dp),
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = item.label,
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                Icon(
                    imageVector = Icons.Rounded.ChevronRight,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(17.dp),
                )
            }
        }
    }

    if (editing != null) {
        val slot = editing!!
        AlertDialog(
            onDismissRequest = { editing = null },
            title = { Text("Slot ${slot + 1}") },
            text = {
                Column(
                    modifier = Modifier
                        .heightIn(max = 420.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Perspective.entries.forEach { item ->
                        val selected = slots[slot] == item
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(9.dp))
                                .clickable {
                                    val keys = slots.map { it.key }.toMutableList()
                                    val previous = slots[slot].key
                                    val existing = keys.indexOf(item.key)
                                    keys[slot] = item.key
                                    if (existing >= 0 && existing != slot) keys[existing] = previous
                                    onPreferencesChange(preferences.copy(bottomBar = keys))
                                    editing = null
                                }
                                .padding(vertical = 11.dp, horizontal = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                imageVector = item.icon,
                                contentDescription = null,
                                tint = if (selected) colors.accent else colors.faint,
                                modifier = Modifier.size(18.dp),
                            )
                            Spacer(modifier = Modifier.width(12.dp))
                            Text(
                                text = item.label,
                                style = MaterialTheme.typography.bodyMedium,
                                color = if (selected) colors.accent else colors.ink,
                                modifier = Modifier.weight(1f),
                            )
                            if (selected) {
                                Icon(
                                    imageVector = Icons.Rounded.Check,
                                    contentDescription = null,
                                    tint = colors.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                }
            },
            confirmButton = {},
            dismissButton = {
                TextButton(onClick = { editing = null }) {
                    Text("Cancel", color = colors.accent)
                }
            },
            containerColor = colors.sheet,
        )
    }
}

@Composable
private fun ThemeCard(family: Family, selected: Boolean, dark: Boolean, onClick: () -> Unit) {
    val colors = flow
    val preview = themePreview(family, dark)
    Column(
        modifier = Modifier
            .width(140.dp)
            .clip(FlowSmallCardShape)
            .background(preview.background)
            .border(
                if (selected) 2.5.dp else 1.dp,
                if (selected) colors.accent else colors.hairline,
                FlowSmallCardShape,
            )
            .clickable(onClick = onClick)
            .padding(14.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            Box(Modifier.size(14.dp).clip(CircleShape).background(preview.ink))
            Box(Modifier.size(14.dp).clip(CircleShape).background(preview.accent))
            Box(Modifier.size(14.dp).clip(CircleShape).border(1.dp, preview.ink.copy(alpha = 0.25f), CircleShape))
        }
        Spacer(modifier = Modifier.height(10.dp))
        Text(family.label, style = MaterialTheme.typography.labelLarge, color = preview.ink, maxLines = 1)
        Text(family.hint, style = MaterialTheme.typography.labelSmall, color = preview.ink.copy(alpha = 0.55f), maxLines = 1)
    }
}

private fun lastSync(state: AppState): String {
    val at = state.lastSyncAt ?: return "Not synced yet"
    val minutes = (System.currentTimeMillis() - at) / 60_000
    return when {
        minutes < 1 -> "Synced just now"
        minutes < 60 -> "Synced ${minutes}m ago"
        else -> {
            val time = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault())
                .format(DateTimeFormatter.ofPattern("HH:mm", Locale.getDefault()))
            "Synced at $time"
        }
    }
}

@Composable
private fun IconPickerItem(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    preview: @Composable () -> Unit,
) {
    val colors = flow
    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(16.dp))
                .border(
                    if (selected) 2.dp else 1.dp,
                    if (selected) colors.accent else colors.hairline,
                    RoundedCornerShape(16.dp),
                )
                .clickable(onClick = onClick),
            contentAlignment = Alignment.Center,
        ) {
            preview()
        }
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = if (selected) colors.ink else colors.faint,
            textAlign = TextAlign.Center,
            maxLines = 2,
        )
    }
}

@Composable
private fun ColorSwatchPreview(
    tone: IconTone,
    size: androidx.compose.ui.unit.Dp,
) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(15.dp))
            .background(
                Brush.verticalGradient(
                    listOf(Color(tone.bgTop), Color(tone.bgBottom)),
                ),
            ),
    )
}

@Composable
private fun IconTilePreview(
    shape: IconShape,
    tone: IconTone,
    size: androidx.compose.ui.unit.Dp,
) {
    val context = LocalContext.current
    val resId = remember(shape, tone) {
        AppIcons.foregroundResId(context, shape, tone)
    }
    Box(
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(15.dp))
            .background(
                Brush.verticalGradient(
                    listOf(Color(tone.bgTop), Color(tone.bgBottom)),
                ),
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (resId != 0) {
            Image(
                painter = painterResource(resId),
                contentDescription = null,
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxSize()
                    .scale(1.12f),
            )
        }
    }
}
