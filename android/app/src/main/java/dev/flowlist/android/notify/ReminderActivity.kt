package dev.flowlist.android.notify

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.lifecycle.lifecycleScope
import dev.flowlist.android.FlowlistApplication
import dev.flowlist.android.MainActivity
import dev.flowlist.android.data.PreferencesStore
import dev.flowlist.android.data.ThemeStore
import dev.flowlist.android.ui.AppearanceMode
import dev.flowlist.android.ui.AppBackground
import dev.flowlist.android.ui.CurrentAppIconBadge
import dev.flowlist.android.ui.FlowlistTheme
import dev.flowlist.android.ui.flow
import dev.flowlist.android.ui.reminderBackgroundFor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlin.math.roundToInt

/** The alarm-style task reminder. Shown over the lock screen by a full-screen intent. */
class ReminderActivity : ComponentActivity() {
    private var audioFocusRequest: AudioFocusRequest? = null
    private var closeReceiver: BroadcastReceiver? = null
    private var activeTaskId = ""

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        // A second alarm reuses this single-task activity; rebuild the screen
        // with the new task instead of showing the first one again.
        recreate()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(
                WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or
                    WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON,
            )
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

        val taskId = intent.getStringExtra("task_id") ?: run {
            finish()
            return
        }
        activeTaskId = taskId
        val title = intent.getStringExtra("title") ?: "Task due"
        val project = intent.getStringExtra("project")
        val dueAt = intent.getLongExtra("due_at", System.currentTimeMillis())
        // The notification's Dismiss and Snooze buttons close this window.
        val close = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                if (intent?.getStringExtra("task_id") == taskId) finish()
            }
        }
        closeReceiver = close
        ContextCompat.registerReceiver(
            this,
            close,
            IntentFilter(ReminderActionReceiver.ACTION_CLOSE),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        TaskReminders.markFired(this, taskId)
        // Keep the alarm notification while the reminder is open: cancelling
        // it here cuts the alarm tone off before it can ring. It is removed in
        // onDestroy once the reminder closes.
        // The alarm is scheduled from the last synced snapshot. If the Mac
        // already completed or snoozed this reminder, stand down before the
        // screen is taken over.
        val repository = (application as FlowlistApplication).repository
        if (isPreviewReminder(taskId)) {
            present(taskId, title, project, dueAt)
        } else {
            lifecycleScope.launch {
                if (reminderAlreadyHandled(repository, taskId)) {
                    finish()
                    return@launch
                }
                if (isFinishing || isDestroyed) return@launch
                present(taskId, title, project, dueAt)
            }
        }
    }

    /// Builds the reminder once it is known to be current, or straight away
    /// for the Settings preview.
    private fun present(taskId: String, title: String, project: String?, dueAt: Long) {
        val preview = isPreviewReminder(taskId)
        val theme = ThemeStore(this).load()
        val systemDark = (resources.configuration.uiMode and
            Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        val darkMode = when (theme.mode) {
            AppearanceMode.Dark -> true
            AppearanceMode.Light -> false
            AppearanceMode.System -> systemDark
        }
        val preferences = PreferencesStore(this).load()
        val repository = (application as FlowlistApplication).repository
        if (preferences.pauseMediaOnReminder) {
            requestMediaPause()
        }
        val reminderBackground = preferences.reminderBackgroundFor(theme, darkMode)
        // Ambient presets carry their own light/dark variants. A photo is
        // always veiled, so white type stays readable there.
        val lightContent = darkMode || reminderBackground is AppBackground.Custom
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = !lightContent
            isAppearanceLightNavigationBars = !lightContent
        }

        setContent {
            FlowlistTheme(
                theme,
                background = reminderBackground,
                // Theme presets stay untouched; a photo still gets a veil so
                // the reminder type remains readable.
                backgroundScrim = if (reminderBackground is AppBackground.Custom) {
                    Color.Black.copy(alpha = 0.45f)
                } else {
                    Color.Transparent
                },
            ) {
                ReminderScreen(
                    title = title,
                    project = project,
                    dueAt = dueAt,
                    initialSnoozeMinutes = preferences.snoozeMinutes,
                    lightContent = lightContent,
                    onComplete = {
                        if (preview) {
                            finish()
                        } else {
                            CoroutineScope(Dispatchers.IO).launch {
                                repository.dismissReminder(taskId)
                            }
                            lifecycleScope.launch {
                                runCatching { repository.complete(taskId, true) }
                                finish()
                            }
                        }
                    },
                    onSnooze = { minutes ->
                        if (preview) {
                            finish()
                        } else {
                            CoroutineScope(Dispatchers.IO).launch {
                                repository.dismissReminder(taskId)
                            }
                            TaskReminders.snooze(
                                this,
                                taskId,
                                title,
                                project,
                                minutes,
                            )
                            finish()
                        }
                    },
                    onOpen = {
                        startActivity(
                            Intent(this, MainActivity::class.java).apply {
                                flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                                    Intent.FLAG_ACTIVITY_CLEAR_TOP
                                putExtra("tab", "today")
                            },
                        )
                        finish()
                    },
                    onDismiss = {
                        if (!preview) {
                            CoroutineScope(Dispatchers.IO).launch {
                                repository.dismissReminder(taskId)
                            }
                        }
                        finish()
                    },
                )
            }
        }

        // While the alarm is on screen, watch for the Mac dismissing the same
        // reminder so this window can stand down too. The Settings preview is
        // not a real task and must stay up until the user closes it.
        if (!preview) {
            lifecycleScope.launch {
                while (isActive) {
                    delay(1500)
                    val dismissed = runCatching { repository.dismissedReminders() }
                        .getOrDefault(emptySet())
                    if (taskId in dismissed) {
                        finish()
                        break
                    }
                }
            }
        }
        onBackPressedDispatcher.addCallback(this) {
            if (!preview) {
                CoroutineScope(Dispatchers.IO).launch {
                    repository.dismissReminder(taskId)
                }
            }
            finish()
        }
    }

    /// Hold transient audio focus so a playing video or song pauses while the
    /// reminder owns the screen. Releasing it on close lets the app resume.
    private fun requestMediaPause() {
        val manager = getSystemService(AudioManager::class.java) ?: return
        val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setOnAudioFocusChangeListener { }
            .build()
        if (manager.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            audioFocusRequest = request
        }
    }

    override fun onDestroy() {
        getSystemService(android.app.NotificationManager::class.java)
            ?.cancel(activeTaskId.hashCode())
        activeTaskId = ""
        closeReceiver?.let { runCatching { unregisterReceiver(it) } }
        closeReceiver = null
        audioFocusRequest?.let {
            getSystemService(AudioManager::class.java)?.abandonAudioFocusRequest(it)
        }
        audioFocusRequest = null
        super.onDestroy()
    }
}

private val reminderGreen = Color(0xFF18C66B)
private val LocalReminderInk = staticCompositionLocalOf { Color.White }
private val reminderInk: Color @Composable get() = LocalReminderInk.current

@Composable
internal fun ReminderScreen(
    title: String,
    project: String?,
    dueAt: Long,
    initialSnoozeMinutes: Int,
    lightContent: Boolean,
    onComplete: () -> Unit,
    onSnooze: (Int) -> Unit,
    onOpen: () -> Unit,
    onDismiss: () -> Unit,
) {
    val dueInstant = remember(dueAt) {
        Instant.ofEpochMilli(dueAt).atZone(ZoneId.systemDefault())
    }
    val whenText = remember(dueInstant) {
        dueInstant.format(DateTimeFormatter.ofPattern("HH:mm"))
    }
    val ink = if (lightContent) Color.White else flow.ink
    CompositionLocalProvider(LocalReminderInk provides ink) {
    Box(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 18.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                DismissLink(onDismiss = onDismiss)
            }
            Spacer(modifier = Modifier.weight(1.15f))
            ReminderHero(
                title = title,
                project = project,
                whenText = whenText,
            )
            Spacer(modifier = Modifier.weight(0.85f))
            ReminderControls(
                initialSnoozeMinutes = initialSnoozeMinutes,
                onComplete = onComplete,
                onSnooze = onSnooze,
                onOpen = onOpen,
            )
        }
    }
    }
}

@Composable
private fun DismissLink(onDismiss: () -> Unit) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(percent = 50))
            .clickable(role = Role.Button, onClick = onDismiss)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.Close,
            contentDescription = null,
            tint = reminderInk.copy(alpha = 0.78f),
            modifier = Modifier.size(17.dp),
        )
        Spacer(modifier = Modifier.width(5.dp))
        Text(
            text = "Dismiss",
            color = reminderInk.copy(alpha = 0.78f),
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun ReminderHero(
    title: String,
    project: String?,
    whenText: String,
) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        CurrentAppIconBadge(size = 46.dp)
        Spacer(modifier = Modifier.height(16.dp))
        Text(
            text = title,
            color = reminderInk,
            fontSize = 38.sp,
            lineHeight = 42.sp,
            fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(modifier = Modifier.height(12.dp))
        Text(
            text = whenText,
            color = reminderInk.copy(alpha = 0.82f),
            fontSize = 20.sp,
            fontWeight = FontWeight.Medium,
        )
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = project?.takeIf { it.isNotBlank() } ?: "Inbox",
            color = reminderInk.copy(alpha = 0.58f),
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun ReminderControls(
    initialSnoozeMinutes: Int,
    onComplete: () -> Unit,
    onSnooze: (Int) -> Unit,
    onOpen: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .widthIn(max = 440.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SlideToComplete(
            onComplete = onComplete,
            modifier = Modifier
                .widthIn(max = 280.dp)
                .fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(22.dp))
        SnoozeRow(
            initialMinutes = initialSnoozeMinutes,
            onSnooze = onSnooze,
        )
        Spacer(modifier = Modifier.height(6.dp))
        TextButton(
            onClick = onOpen,
            colors = ButtonDefaults.textButtonColors(
                contentColor = reminderInk.copy(alpha = 0.68f),
            ),
        ) {
            Text("Open Flowlist", fontWeight = FontWeight.Medium)
        }
    }
}

@Composable
private fun SlideToComplete(
    onComplete: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val thumbSize = 48.dp
    val thumbSizePx = with(density) { thumbSize.toPx() }
    val insetPx = with(density) { 4.dp.toPx() }
    val thumb = remember { Animatable(0f) }
    var trackWidth by remember { mutableFloatStateOf(0f) }
    var completed by remember { mutableStateOf(false) }
    val maxOffset = (trackWidth - thumbSizePx - insetPx * 2f).coerceAtLeast(0f)
    val progress = if (maxOffset > 0f) (thumb.value / maxOffset).coerceIn(0f, 1f) else 0f
    val labelAlpha = (1f - progress * 1.55f).coerceIn(0f, 1f)

    Box(
        modifier = modifier
            .height(56.dp)
            .clip(RoundedCornerShape(percent = 50))
            .background(reminderInk.copy(alpha = 0.10f))
            .border(1.dp, reminderGreen.copy(alpha = 0.45f), RoundedCornerShape(percent = 50))
            .onSizeChanged { trackWidth = it.width.toFloat() }
            .semantics(mergeDescendants = true) {
                role = Role.Button
                contentDescription = "Slide to complete"
                onClick(label = "Complete") {
                    if (!completed) {
                        completed = true
                        onComplete()
                    }
                    true
                }
            }
            .pointerInput(maxOffset) {
                detectHorizontalDragGestures(
                    onDragStart = {
                        if (!completed) {
                            scope.launch { thumb.stop() }
                        }
                    },
                    onHorizontalDrag = { change, dragAmount ->
                        if (!completed) {
                            change.consume()
                            scope.launch {
                                thumb.snapTo((thumb.value + dragAmount).coerceIn(0f, maxOffset))
                            }
                        }
                    },
                    onDragEnd = {
                        if (!completed) {
                            if (maxOffset > 0f && thumb.value >= maxOffset * 0.82f) {
                                completed = true
                                scope.launch {
                                    thumb.animateTo(maxOffset, tween(120))
                                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                    delay(120)
                                    onComplete()
                                }
                            } else {
                                scope.launch {
                                    thumb.animateTo(
                                        targetValue = 0f,
                                        animationSpec = spring(
                                            dampingRatio = Spring.DampingRatioMediumBouncy,
                                            stiffness = Spring.StiffnessMedium,
                                        ),
                                    )
                                }
                            }
                        }
                    },
                    onDragCancel = {
                        if (!completed) {
                            scope.launch { thumb.animateTo(0f, tween(160)) }
                        }
                    },
                )
            },
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(4.dp),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxHeight()
                    .width(
                        with(density) {
                            (thumb.value + thumbSizePx)
                                .coerceAtLeast(thumbSizePx)
                                .toDp()
                        },
                    )
                    .clip(RoundedCornerShape(percent = 50))
                    .background(reminderGreen),
            )
            Text(
                text = if (completed) "Completed" else "Slide to complete",
                color = reminderInk.copy(alpha = labelAlpha * 0.95f),
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.align(Alignment.Center),
            )
            Box(
                modifier = Modifier
                    .offset { IntOffset(thumb.value.roundToInt(), 0) }
                    .size(thumbSize)
                    .shadow(2.dp, CircleShape)
                    .clip(CircleShape)
                    .background(Color.White),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Check,
                    contentDescription = null,
                    tint = reminderGreen,
                    modifier = Modifier.size(22.dp),
                )
            }
        }
    }
}

@Composable
private fun SnoozeRow(
    initialMinutes: Int,
    onSnooze: (Int) -> Unit,
) {
    var minutes by remember(initialMinutes) {
        mutableIntStateOf(initialMinutes.coerceIn(5, 180))
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(54.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RoundControl(
            icon = Icons.Rounded.Remove,
            description = "Less snooze time",
            onClick = { minutes = (minutes - 5).coerceAtLeast(5) },
        )
        Spacer(modifier = Modifier.width(10.dp))
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .clip(RoundedCornerShape(percent = 50))
                .background(reminderInk.copy(alpha = 0.10f))
                .clickable(role = Role.Button) { onSnooze(minutes) },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = snoozeLabel(minutes),
                color = reminderInk,
                fontSize = 16.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
        Spacer(modifier = Modifier.width(10.dp))
        RoundControl(
            icon = Icons.Rounded.Add,
            description = "More snooze time",
            onClick = { minutes = (minutes + 5).coerceAtMost(180) },
        )
    }
}

@Composable
private fun RoundControl(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    description: String,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(52.dp)
            .clip(CircleShape)
            .background(reminderInk.copy(alpha = 0.10f))
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = reminderInk.copy(alpha = 0.9f),
            modifier = Modifier.size(24.dp),
        )
    }
}

private fun snoozeLabel(minutes: Int): String = when {
    minutes == 60 -> "Snooze 1 hour"
    minutes > 60 && minutes % 60 == 0 -> "Snooze ${minutes / 60} hours"
    minutes > 60 -> "Snooze ${minutes / 60} hr ${minutes % 60} min"
    else -> "Snooze $minutes mins"
}
