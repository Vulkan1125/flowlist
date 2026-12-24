package dev.flowlist.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.FormatListBulleted
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.FormatBold
import androidx.compose.material.icons.rounded.FormatItalic
import androidx.compose.material.icons.rounded.FormatListBulleted
import androidx.compose.material.icons.rounded.FormatQuote
import androidx.compose.material.icons.rounded.FormatStrikethrough
import androidx.compose.material.icons.rounded.OpenInFull
import androidx.compose.material.icons.rounded.Title
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.delay

/**
 * One notes surface for task and project editors. Existing notes open as a
 * rendered card; writing and previewing are explicit modes. The full-screen
 * view has its own writing canvas, top bar and docked formatting panel so it
 * no longer looks like a stretched copy of the inspector card.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun NoteEditor(
    value: String,
    onValueChange: (String) -> Unit,
    editing: Boolean,
    onEditingChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "Add a note…",
    textSize: Int = 15,
    onTextSizeChange: ((Int) -> Unit)? = null,
    colored: Boolean = true,
) {
    val colors = flow
    val size = textSize.coerceIn(12, 22)
    val baseSize = size.sp
    val baseLineHeight = (size * 1.5f).sp
    var field by remember {
        mutableStateOf(TextFieldValue(value, TextRange(value.length)))
    }
    val undoStack = remember { mutableStateListOf<TextFieldValue>() }
    val redoStack = remember { mutableStateListOf<TextFieldValue>() }
    val focusRequester = remember { FocusRequester() }
    var focusOnOpen by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(false) }
    LaunchedEffect(value) {
        if (value != field.text) {
            field = TextFieldValue(value, TextRange(value.length))
            undoStack.clear()
            redoStack.clear()
        }
    }
    LaunchedEffect(editing, focusOnOpen, expanded) {
        if (editing && (focusOnOpen || expanded)) {
            delay(90)
            runCatching { focusRequester.requestFocus() }
            focusOnOpen = false
        }
    }

    fun setField(next: TextFieldValue) {
        if (next.text != field.text) {
            undoStack.add(field)
            if (undoStack.size > 100) undoStack.removeAt(0)
            redoStack.clear()
            field = next
            onValueChange(next.text)
        } else {
            field = next
        }
    }

    fun update(text: String, selection: TextRange) {
        setField(TextFieldValue(text, selection))
    }

    fun undo() {
        val previous = undoStack.removeLastOrNull() ?: return
        redoStack.add(field)
        field = previous
        onValueChange(previous.text)
    }

    fun redo() {
        val next = redoStack.removeLastOrNull() ?: return
        undoStack.add(field)
        field = next
        onValueChange(next.text)
    }

    fun wrap(marker: String) {
        val text = field.text
        val start = field.selection.min.coerceIn(0, text.length)
        val end = field.selection.max.coerceIn(start, text.length)
        val chosen = text.substring(start, end)
        val replacement = marker + chosen + marker
        val newText = text.replaceRange(start, end, replacement)
        val cursor = if (chosen.isEmpty()) {
            start + marker.length
        } else {
            start + replacement.length
        }
        update(newText, TextRange(cursor))
    }

    fun prefix(marker: String) {
        val text = field.text
        val caret = field.selection.min.coerceIn(0, text.length)
        val lineStart = if (caret == 0) {
            0
        } else {
            val previousBreak = text.lastIndexOf('\n', caret - 1)
            if (previousBreak < 0) 0 else previousBreak + 1
        }
        val lineEnd = text.indexOf('\n', caret).let { if (it < 0) text.length else it }
        val line = text.substring(lineStart, lineEnd)
        val nextLine = if (line.startsWith(marker)) line.removePrefix(marker) else marker + line
        val newText = text.replaceRange(lineStart, lineEnd, nextLine)
        val delta = nextLine.length - line.length
        val selection = field.selection
        update(
            newText,
            TextRange(
                (selection.start + delta).coerceIn(0, newText.length),
                (selection.end + delta).coerceIn(0, newText.length),
            ),
        )
    }

    val stats = remember(value) {
        val trimmed = value.trim()
        if (trimmed.isEmpty()) {
            null
        } else {
            val words = trimmed.split(Regex("\\s+")).size
            val chars = value.length
            val minutes = ((words + 199) / 200).coerceAtLeast(1)
            Triple(words, chars, minutes)
        }
    }
    val statsText = stats?.let { (words, chars, minutes) ->
        "$words ${if (words == 1) "word" else "words"} · " +
            "$chars ${if (chars == 1) "character" else "characters"} · " +
            "$minutes min read"
    }
    val compactStatsText = stats?.let { (words, _, minutes) ->
        "$words ${if (words == 1) "word" else "words"} · $minutes min"
    }

    @Composable
    fun EditorField(modifier: Modifier) {
        BasicTextField(
            value = field,
            onValueChange = { next -> setField(next) },
            modifier = modifier
                .focusRequester(focusRequester),
            textStyle = MaterialTheme.typography.bodyLarge.copy(
                fontSize = baseSize,
                lineHeight = baseLineHeight,
                color = colors.ink,
            ),
            cursorBrush = SolidColor(colors.accent),
            maxLines = Int.MAX_VALUE,
            decorationBox = { inner ->
                Box {
                    if (field.text.isEmpty()) {
                        Text(
                            text = placeholder,
                            style = MaterialTheme.typography.bodyLarge.copy(
                                fontSize = baseSize,
                                lineHeight = baseLineHeight,
                            ),
                            color = colors.faint,
                        )
                    }
                    inner()
                }
            },
        )
    }

    @Composable
    fun Toolbar(modifier: Modifier = Modifier) {
        NoteToolbar(
            undoEnabled = undoStack.isNotEmpty(),
            onUndo = { undo() },
            redoEnabled = redoStack.isNotEmpty(),
            onRedo = { redo() },
            size = size,
            onSmaller = { onTextSizeChange?.invoke((size - 1).coerceAtLeast(12)) },
            onLarger = { onTextSizeChange?.invoke((size + 1).coerceAtMost(22)) },
            sizeEnabled = onTextSizeChange != null,
            onWrap = { marker -> wrap(marker) },
            onPrefix = { marker -> prefix(marker) },
            modifier = modifier,
        )
    }

    if (expanded) {
        Dialog(
            onDismissRequest = { expanded = false },
            properties = DialogProperties(
                usePlatformDefaultWidth = false,
                decorFitsSystemWindows = false,
            ),
        ) {
            Surface(
                modifier = Modifier.fillMaxSize(),
                color = colors.background,
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .imePadding(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Surface(
                            onClick = { expanded = false },
                            modifier = Modifier.size(40.dp),
                            shape = CircleShape,
                            color = colors.card,
                            contentColor = colors.ink,
                            border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.8f)),
                            tonalElevation = 0.dp,
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    imageVector = Icons.Rounded.Close,
                                    contentDescription = "Close full view",
                                    tint = colors.ink,
                                    modifier = Modifier.size(19.dp),
                                )
                            }
                        }
                        Spacer(modifier = Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Notes",
                                style = MaterialTheme.typography.titleLarge,
                                fontWeight = FontWeight.SemiBold,
                                color = colors.ink,
                            )
                            Text(
                                text = compactStatsText ?: if (editing) "Write a note" else "Preview",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.faint,
                                maxLines = 1,
                                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                            )
                        }
                        NoteModeToggle(editing = editing, onChange = onEditingChange)
                    }
                    if (editing) {
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp)
                                .padding(top = 4.dp, bottom = 6.dp),
                            shape = RoundedCornerShape(20.dp),
                            color = colors.card,
                            border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                            tonalElevation = 0.dp,
                        ) {
                            Toolbar(
                                Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 8.dp)
                            .clip(RoundedCornerShape(24.dp))
                            .background(colors.field)
                            .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(24.dp)),
                    ) {
                        if (editing) {
                            EditorField(
                                Modifier
                                    .fillMaxSize()
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                            )
                        } else if (value.isBlank()) {
                            Text(
                                text = "Nothing to preview yet.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.faint,
                                modifier = Modifier.padding(18.dp),
                            )
                        } else {
                            RichNotes(
                                notes = value,
                                color = colors.ink,
                                baseSize = baseSize,
                                baseLineHeight = baseLineHeight,
                                colored = colored,
                                modifier = Modifier
                                    .fillMaxSize()
                                    .verticalScroll(rememberScrollState())
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                            )
                        }
                    }
                }
            }
        }
        return
    }

    Column(modifier = modifier) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "NOTES",
                style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 0.7.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
                modifier = Modifier.weight(1f),
            )
            if (value.isNotBlank() || editing) {
                NoteModeToggle(editing = editing, onChange = onEditingChange)
                Spacer(modifier = Modifier.width(4.dp))
                NoteIconButton(
                    icon = Icons.Rounded.OpenInFull,
                    description = "Open full view",
                ) {
                    focusOnOpen = editing
                    expanded = true
                }
            }
        }
        Spacer(modifier = Modifier.height(8.dp))
        if (!editing && value.isBlank()) {
            Surface(
                onClick = {
                    focusOnOpen = true
                    onEditingChange(true)
                },
                shape = CircleShape,
                color = colors.field,
                contentColor = colors.ink,
                border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.7f)),
                tonalElevation = 0.dp,
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = null,
                        tint = colors.accent,
                        modifier = Modifier.size(17.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = "Add note",
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.ink,
                    )
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(20.dp))
                    .background(colors.field)
                    .padding(horizontal = 14.dp, vertical = 12.dp),
            ) {
                if (editing) {
                    EditorField(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 86.dp),
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Toolbar(Modifier.fillMaxWidth())
                } else {
                    RichNotes(
                        notes = value,
                        color = colors.ink,
                        baseSize = baseSize,
                        baseLineHeight = baseLineHeight,
                        colored = colored,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            statsText?.let { text ->
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = text,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
            }
        }
    }
}

/**
 * Formatting controls in two explicit rows so no icon is hidden off the right
 * edge on a phone. The top row handles history and text size; the second row
 * wraps Markdown formatting.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NoteToolbar(
    undoEnabled: Boolean,
    onUndo: () -> Unit,
    redoEnabled: Boolean,
    onRedo: () -> Unit,
    size: Int,
    onSmaller: () -> Unit,
    onLarger: () -> Unit,
    sizeEnabled: Boolean,
    onWrap: (String) -> Unit,
    onPrefix: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            NoteFormatButton(
                icon = Icons.AutoMirrored.Rounded.Undo,
                description = "Undo note typing",
                enabled = undoEnabled,
                onClick = onUndo,
            )
            NoteFormatButton(
                icon = Icons.AutoMirrored.Rounded.Redo,
                description = "Redo note typing",
                enabled = redoEnabled,
                onClick = onRedo,
            )
            Box(
                modifier = Modifier
                    .padding(horizontal = 4.dp)
                    .width(1.dp)
                    .height(20.dp)
                    .background(colors.hairline),
            )
            NoteTextButton(
                label = "A−",
                description = "Smaller note text",
                enabled = sizeEnabled && size > 12,
                onClick = onSmaller,
            )
            Text(
                text = "$size",
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
                modifier = Modifier.padding(horizontal = 2.dp),
            )
            NoteTextButton(
                label = "A+",
                description = "Larger note text",
                enabled = sizeEnabled && size < 22,
                onClick = onLarger,
            )
        }
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            NoteFormatButton(Icons.Rounded.FormatBold, "Bold") { onWrap("**") }
            NoteFormatButton(Icons.Rounded.FormatItalic, "Italic") { onWrap("*") }
            NoteFormatButton(Icons.Rounded.Title, "Heading") { onPrefix("## ") }
            NoteFormatButton(Icons.AutoMirrored.Rounded.FormatListBulleted, "Bulleted list") { onPrefix("- ") }
            NoteFormatButton(Icons.Rounded.FormatQuote, "Quote") { onPrefix("> ") }
            NoteFormatButton(Icons.Rounded.Code, "Inline code") { onWrap("`") }
            NoteFormatButton(Icons.Rounded.FormatStrikethrough, "Strikethrough") { onWrap("~~") }
        }
    }
}

@Composable
private fun NoteModeToggle(editing: Boolean, onChange: (Boolean) -> Unit) {
    val colors = flow
    Surface(
        shape = CircleShape,
        color = colors.card,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
        tonalElevation = 0.dp,
    ) {
        Row(
            modifier = Modifier.padding(2.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            NoteModeSegment("Write", selected = editing) { onChange(true) }
            NoteModeSegment("Preview", selected = !editing) { onChange(false) }
        }
    }
}

@Composable
private fun NoteModeSegment(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) colors.accent else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 5.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = if (selected) colors.onAccent else colors.faint,
        )
    }
}

@Composable
private fun NoteIconButton(
    icon: ImageVector,
    description: String,
    onClick: () -> Unit,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        modifier = Modifier.size(30.dp),
        shape = CircleShape,
        color = colors.card,
        contentColor = colors.ink,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.8f)),
        tonalElevation = 0.dp,
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(
                imageVector = icon,
                contentDescription = description,
                tint = colors.ink,
                modifier = Modifier.size(16.dp),
            )
        }
    }
}

@Composable
private fun NoteFormatButton(
    icon: ImageVector,
    description: String,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier.size(32.dp),
        shape = CircleShape,
        color = colors.card,
        contentColor = colors.ink,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.8f)),
        tonalElevation = 0.dp,
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(
                imageVector = icon,
                contentDescription = description,
                tint = if (enabled) colors.ink else colors.faint.copy(alpha = 0.45f),
                modifier = Modifier.size(17.dp),
            )
        }
    }
}

@Composable
private fun NoteTextButton(
    label: String,
    description: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier.height(32.dp),
        shape = CircleShape,
        color = colors.card,
        contentColor = colors.ink,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.8f)),
        tonalElevation = 0.dp,
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.padding(horizontal = 8.dp),
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = if (enabled) colors.ink else colors.faint.copy(alpha = 0.45f),
            )
        }
    }
}
