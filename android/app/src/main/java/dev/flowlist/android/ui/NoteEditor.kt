package dev.flowlist.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.delay

/**
 * One notes surface for task and project editors. Existing notes open as a
 * rendered card; writing and previewing are explicit modes instead of showing
 * the raw Markdown and its rendered copy at the same time.
 */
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
        if (editing && focusOnOpen) {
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

    val content: @Composable (Modifier, Boolean) -> Unit = { frameModifier, isExpanded ->
        Column(modifier = frameModifier) {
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
                if (value.isNotBlank() || editing || isExpanded) {
                    NoteModeToggle(editing = editing, onChange = onEditingChange)
                    Spacer(modifier = Modifier.width(4.dp))
                    NoteIconButton(
                        icon = if (isExpanded) Icons.Rounded.Close else Icons.Rounded.OpenInFull,
                        description = if (isExpanded) "Close full view" else "Open full view",
                    ) {
                        expanded = !isExpanded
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
                        .then(if (isExpanded) Modifier.weight(1f) else Modifier)
                        .clip(RoundedCornerShape(20.dp))
                        .background(colors.field)
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                ) {
                    if (editing) {
                        BasicTextField(
                            value = field,
                            onValueChange = { next -> setField(next) },
                            modifier = Modifier
                                .fillMaxWidth()
                                .then(if (isExpanded) Modifier.weight(1f) else Modifier)
                                .focusRequester(focusRequester)
                                .heightIn(min = if (isExpanded) 180.dp else 86.dp),
                            textStyle = MaterialTheme.typography.bodyLarge.copy(
                                fontSize = baseSize,
                                lineHeight = baseLineHeight,
                                color = colors.ink,
                            ),
                            cursorBrush = SolidColor(colors.accent),
                            maxLines = if (isExpanded) Int.MAX_VALUE else 10,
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
                        Spacer(modifier = Modifier.height(10.dp))
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            NoteFormatButton(
                                icon = Icons.AutoMirrored.Rounded.Undo,
                                description = "Undo note typing",
                                enabled = undoStack.isNotEmpty(),
                                onClick = { undo() },
                            )
                            NoteFormatButton(
                                icon = Icons.AutoMirrored.Rounded.Redo,
                                description = "Redo note typing",
                                enabled = redoStack.isNotEmpty(),
                                onClick = { redo() },
                            )
                            Spacer(modifier = Modifier.width(2.dp))
                            NoteTextButton(
                                label = "A−",
                                description = "Smaller note text",
                                enabled = onTextSizeChange != null && size > 12,
                                onClick = { onTextSizeChange?.invoke((size - 1).coerceAtLeast(12)) },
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
                                enabled = onTextSizeChange != null && size < 22,
                                onClick = { onTextSizeChange?.invoke((size + 1).coerceAtMost(22)) },
                            )
                            Spacer(modifier = Modifier.width(2.dp))
                            NoteFormatButton(Icons.Rounded.FormatBold, "Bold") { wrap("**") }
                            NoteFormatButton(Icons.Rounded.FormatItalic, "Italic") { wrap("*") }
                            NoteFormatButton(Icons.Rounded.Title, "Heading") { prefix("## ") }
                            NoteFormatButton(Icons.Rounded.FormatListBulleted, "Bulleted list") { prefix("- ") }
                            NoteFormatButton(Icons.Rounded.FormatQuote, "Quote") { prefix("> ") }
                            NoteFormatButton(Icons.Rounded.Code, "Inline code") { wrap("`") }
                            NoteFormatButton(Icons.Rounded.FormatStrikethrough, "Strikethrough") { wrap("~~") }
                        }
                    } else {
                        RichNotes(
                            notes = value,
                            color = colors.ink,
                            baseSize = baseSize,
                            baseLineHeight = baseLineHeight,
                            colored = colored,
                            modifier = Modifier
                                .fillMaxWidth()
                                .then(if (isExpanded) Modifier.weight(1f) else Modifier),
                        )
                    }
                }
                stats?.let { (words, chars, minutes) ->
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "$words ${if (words == 1) "word" else "words"} · " +
                            "$chars ${if (chars == 1) "character" else "characters"} · " +
                            "$minutes min read",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                        modifier = Modifier.padding(horizontal = 4.dp),
                    )
                }
            }
        }
    }

    if (expanded) {
        Dialog(
            onDismissRequest = { expanded = false },
            properties = DialogProperties(usePlatformDefaultWidth = false),
        ) {
            Surface(
                modifier = Modifier.fillMaxSize(),
                color = colors.background,
            ) {
                content(
                    Modifier
                        .fillMaxSize()
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .padding(16.dp),
                    true,
                )
            }
        }
    } else {
        content(modifier, false)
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
            .background(if (selected) colors.accent else androidx.compose.ui.graphics.Color.Transparent)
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
