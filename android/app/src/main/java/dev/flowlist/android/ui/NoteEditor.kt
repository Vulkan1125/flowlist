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
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.FormatBold
import androidx.compose.material.icons.rounded.FormatItalic
import androidx.compose.material.icons.rounded.FormatListBulleted
import androidx.compose.material.icons.rounded.FormatQuote
import androidx.compose.material.icons.rounded.FormatStrikethrough
import androidx.compose.material.icons.rounded.Title
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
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
) {
    val colors = flow
    var field by remember {
        mutableStateOf(TextFieldValue(value, TextRange(value.length)))
    }
    val focusRequester = remember { FocusRequester() }
    var focusOnOpen by remember { mutableStateOf(false) }
    LaunchedEffect(value) {
        if (value != field.text) {
            field = TextFieldValue(value, TextRange(value.length))
        }
    }
    LaunchedEffect(editing, focusOnOpen) {
        if (editing && focusOnOpen) {
            delay(90)
            runCatching { focusRequester.requestFocus() }
            focusOnOpen = false
        }
    }

    fun update(text: String, selection: TextRange) {
        field = TextFieldValue(text, selection)
        onValueChange(text)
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
            if (value.isNotBlank()) {
                NoteModeToggle(editing = editing, onChange = onEditingChange)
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
            return@Column
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(20.dp))
                .background(colors.field)
                .padding(horizontal = 14.dp, vertical = 12.dp),
        ) {
            if (editing) {
                BasicTextField(
                    value = field,
                    onValueChange = { next ->
                        field = next
                        onValueChange(next.text)
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(focusRequester)
                        .heightIn(min = 86.dp),
                    textStyle = MaterialTheme.typography.bodyLarge.copy(
                        fontSize = 15.sp,
                        lineHeight = 23.sp,
                        color = colors.ink,
                    ),
                    cursorBrush = SolidColor(colors.accent),
                    maxLines = 10,
                    decorationBox = { inner ->
                        Box {
                            if (field.text.isEmpty()) {
                                Text(
                                    text = placeholder,
                                    style = MaterialTheme.typography.bodyLarge.copy(
                                        fontSize = 15.sp,
                                        lineHeight = 23.sp,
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
                ) {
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
                    baseSize = 15.sp,
                    baseLineHeight = 23.sp,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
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
private fun NoteFormatButton(
    icon: ImageVector,
    description: String,
    onClick: () -> Unit,
) {
    val colors = flow
    Surface(
        onClick = onClick,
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
                tint = colors.ink,
                modifier = Modifier.size(17.dp),
            )
        }
    }
}
