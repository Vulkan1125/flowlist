package dev.flowlist.android.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AttachFile
import androidx.compose.material3.Icon
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CaptureSheet(
    onDismiss: () -> Unit,
    onAdd: (String, Boolean, String) -> Unit,
    initialText: String = "",
    initialNotes: String = "",
    attachmentLabel: String? = null,
    destination: String = "Inbox",
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var fullscreenReminder by rememberSaveable { mutableStateOf(false) }
    var text by rememberSaveable(initialText, stateSaver = TextFieldValue.Saver) {
        mutableStateOf(
            TextFieldValue(
                text = initialText,
                selection = TextRange(initialText.length),
            ),
        )
    }
    var notes by rememberSaveable(initialNotes) { mutableStateOf(initialNotes) }
    val showNotes = initialNotes.isNotBlank()
    val focus = remember { FocusRequester() }

    LaunchedEffect(Unit) {
        delay(220)
        focus.requestFocus()
    }

    // Chips append at the end and keep the keyboard open, so tapping one
    // first and typing the title second still produces a parseable line.
    fun append(chip: String) {
        val joined = (text.text.trimEnd() + " " + chip + " ").trimStart()
        text = TextFieldValue(joined, selection = TextRange(joined.length))
        focus.requestFocus()
    }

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
                .verticalScroll(rememberScrollState())
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 26.dp),
        ) {
            Text(
                text = "New task",
                style = MaterialTheme.typography.titleLarge,
                color = colors.ink,
            )
            Spacer(modifier = Modifier.height(14.dp))
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                placeholder = {
                    Text(
                        "What needs doing?",
                        style = TextStyle(fontSize = 18.sp),
                        color = colors.faint,
                    )
                },
                textStyle = TextStyle(fontSize = 18.sp, lineHeight = 25.sp, color = colors.ink),
                minLines = 1,
                maxLines = 4,
                shape = FlowFieldShape,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = colors.accent,
                    unfocusedBorderColor = Color.Transparent,
                    cursorColor = colors.accent,
                    focusedContainerColor = colors.field,
                    unfocusedContainerColor = colors.field,
                    focusedTextColor = colors.ink,
                    unfocusedTextColor = colors.ink,
                    focusedPlaceholderColor = colors.faint,
                    unfocusedPlaceholderColor = colors.faint,
                ),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(
                    onDone = {
                        if (text.text.isNotBlank()) {
                            onAdd(text.text, fullscreenReminder, notes.trim())
                        }
                    },
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .focusRequester(focus),
            )
            if (showNotes) {
                Spacer(modifier = Modifier.height(10.dp))
                OutlinedTextField(
                    value = notes,
                    onValueChange = { notes = it },
                    label = { Text("Email body", color = colors.faint) },
                    textStyle = TextStyle(fontSize = 14.sp, lineHeight = 20.sp, color = colors.ink),
                    minLines = 3,
                    maxLines = 8,
                    shape = FlowFieldShape,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = colors.accent,
                        unfocusedBorderColor = colors.hairline.copy(alpha = 0.75f),
                        cursorColor = colors.accent,
                        focusedContainerColor = colors.field,
                        unfocusedContainerColor = colors.field,
                        focusedTextColor = colors.ink,
                        unfocusedTextColor = colors.ink,
                        focusedLabelColor = colors.accent,
                        unfocusedLabelColor = colors.faint,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (attachmentLabel != null) {
                Spacer(modifier = Modifier.height(10.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(colors.field)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.AttachFile,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = attachmentLabel,
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            Spacer(modifier = Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Full-screen reminder",
                        style = MaterialTheme.typography.labelLarge,
                        color = colors.ink,
                    )
                    Text(
                        text = "Take over the screen when this task is due.",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
                androidx.compose.material3.Switch(
                    checked = fullscreenReminder,
                    onCheckedChange = { fullscreenReminder = it },
                    colors = androidx.compose.material3.SwitchDefaults.colors(
                        checkedThumbColor = colors.onAccent,
                        checkedTrackColor = colors.accent,
                        uncheckedThumbColor = colors.faint,
                        uncheckedTrackColor = colors.field,
                        uncheckedBorderColor = colors.hairline,
                    ),
                )
            }
            Spacer(modifier = Modifier.height(12.dp))
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(
                    "@1" to "@1 high",
                    "due:today" to "due:today",
                    "est:30m" to "est:30m",
                    "#errand" to "#errand",
                    "::Project" to "::Project",
                ).forEach { (token, label) ->
                    AssistChip(
                        onClick = { append(token) },
                        label = {
                            Text(
                                label,
                                style = MaterialTheme.typography.labelMedium,
                                color = colors.ink,
                            )
                        },
                        shape = CircleShape,
                        border = AssistChipDefaults.assistChipBorder(
                            enabled = true,
                            borderColor = colors.hairline,
                        ),
                        colors = AssistChipDefaults.assistChipColors(
                            containerColor = colors.field,
                            labelColor = colors.ink,
                        ),
                    )
                }
            }
            Spacer(modifier = Modifier.height(18.dp))
            Button(
                onClick = {
                    if (text.text.isNotBlank()) {
                        onAdd(text.text, fullscreenReminder, notes.trim())
                    }
                },
                enabled = text.text.isNotBlank(),
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.accent,
                    contentColor = colors.onAccent,
                    disabledContainerColor = colors.field,
                    disabledContentColor = colors.faint,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp),
            ) {
                Text("Add to $destination")
            }
            Spacer(modifier = Modifier.height(10.dp))
            Text(
                text = if (destination == "Inbox") {
                    "It stays in the Inbox unless you add a date or project. Flowlist parses every chip, so nothing is lost."
                } else {
                    "It goes into $destination. Flowlist parses every chip, so nothing is lost."
                },
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
                lineHeight = 17.sp,
            )
        }
    }
}
