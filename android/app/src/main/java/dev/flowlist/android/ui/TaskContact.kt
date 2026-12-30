package dev.flowlist.android.ui

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.ContactsContract
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Phone
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.TaskContactDto

private data class PickedContact(val name: String, val phone: String)

/** Open the dialer with the number prefilled. No CALL_PHONE permission needed. */
fun dialPhone(context: Context, phone: String): Boolean {
    val number = phone.trim()
    if (number.isEmpty()) return false
    return try {
        val intent = Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", number, null))
        context.startActivity(intent)
        true
    } catch (_: Exception) {
        Toast.makeText(context, "No dialer app found", Toast.LENGTH_SHORT).show()
        false
    }
}

/**
 * Read the phone number the user just picked from the system contacts picker.
 * The picker grants temporary read access to the returned URI, so Flowlist
 * never needs READ_CONTACTS or a full address-book import.
 */
private fun readPickedContact(context: Context, uri: Uri): PickedContact? {
    val resolver = context.contentResolver
    val phoneColumns = arrayOf(
        ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME,
        ContactsContract.CommonDataKinds.Phone.NUMBER,
    )
    val cursor = runCatching {
        resolver.query(uri, phoneColumns, null, null, null)
    }.getOrNull() ?: runCatching {
        resolver.query(uri, null, null, null, null)
    }.getOrNull() ?: return null
    cursor.use {
        if (!it.moveToFirst()) return null
        fun value(candidates: List<String>): String {
            for (name in candidates) {
                val index = it.getColumnIndex(name)
                if (index >= 0) {
                    val text = it.getString(index)
                    if (!text.isNullOrBlank()) return text.trim()
                }
            }
            return ""
        }
        val phone = value(
            listOf(
                ContactsContract.CommonDataKinds.Phone.NUMBER,
                "data1",
                "number",
            ),
        )
        if (phone.isEmpty()) return null
        val name = value(
            listOf(
                ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME,
                "display_name",
                ContactsContract.Contacts.DISPLAY_NAME,
            ),
        )
        return PickedContact(name, phone)
    }
}

/**
 * Edit-tab section for an optional phone number/contact on a task. Uses the
 * system phone picker once or manual entry; nothing is imported in the
 * background and no contacts permission is added to the manifest.
 */
@Composable
fun ContactEditorSection(
    contact: TaskContactDto?,
    onChange: (TaskContactDto?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val context = LocalContext.current
    var dialogOpen by remember { mutableStateOf(false) }
    var draftName by remember { mutableStateOf("") }
    var draftPhone by remember { mutableStateOf("") }
    var pickError by remember { mutableStateOf<String?>(null) }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        if (result.resultCode != Activity.RESULT_OK) return@rememberLauncherForActivityResult
        val uri = result.data?.data
        if (uri == null) {
            pickError = "Couldn't read that contact."
            return@rememberLauncherForActivityResult
        }
        val picked = readPickedContact(context, uri)
        if (picked != null) {
            pickError = null
            onChange(TaskContactDto(name = picked.name, phone = picked.phone))
        } else {
            pickError = "No phone number found for that contact. Enter it manually."
            draftName = ""
            draftPhone = ""
            dialogOpen = true
        }
    }

    fun openDialog() {
        draftName = contact?.name.orEmpty()
        draftPhone = contact?.phone.orEmpty()
        dialogOpen = true
    }

    val phone = contact?.phone?.trim().orEmpty()
    Column(modifier = modifier) {
        Text(
            text = "CONTACT / PHONE",
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.Bold,
            letterSpacing = 0.6.sp,
            color = colors.faint,
            modifier = Modifier.padding(bottom = 8.dp),
        )
        if (phone.isNotEmpty()) {
            Surface(
                shape = RoundedCornerShape(18.dp),
                color = colors.field,
                border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.6f)),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 12.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .background(colors.accent.copy(alpha = 0.14f), CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Phone,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Spacer(modifier = Modifier.width(10.dp))
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clickable { dialPhone(context, phone) },
                    ) {
                        if (!contact?.name.isNullOrBlank()) {
                            Text(
                                text = contact?.name.orEmpty(),
                                style = MaterialTheme.typography.bodyMedium.copy(
                                    fontWeight = FontWeight.SemiBold,
                                ),
                                color = colors.ink,
                            )
                        }
                        Text(
                            text = phone,
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (contact?.name.isNullOrBlank()) colors.ink else colors.ink.copy(alpha = 0.72f),
                        )
                        Text(
                            text = "Tap to call",
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.faint,
                        )
                    }
                    IconButton(onClick = { dialPhone(context, phone) }) {
                        Icon(
                            imageVector = Icons.Rounded.Phone,
                            contentDescription = "Call ${contact?.name?.takeIf { it.isNotBlank() } ?: phone}",
                            tint = colors.accent,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                    IconButton(onClick = { openDialog() }) {
                        Icon(
                            imageVector = Icons.Rounded.Edit,
                            contentDescription = "Edit contact",
                            tint = colors.faint,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    IconButton(onClick = { onChange(null) }) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Remove contact",
                            tint = colors.faint,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Surface(
                    onClick = {
                        pickError = null
                        try {
                            picker.launch(
                                Intent(
                                    Intent.ACTION_PICK,
                                    ContactsContract.CommonDataKinds.Phone.CONTENT_URI,
                                ),
                            )
                        } catch (_: Exception) {
                            pickError = "No contacts app found. Enter the number manually."
                            openDialog()
                        }
                    },
                    shape = RoundedCornerShape(14.dp),
                    color = colors.card,
                    contentColor = colors.ink,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                    modifier = Modifier
                        .weight(1f)
                        .height(42.dp),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Person,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = "Pick contact",
                            style = MaterialTheme.typography.labelLarge,
                            color = colors.ink,
                        )
                    }
                }
                Surface(
                    onClick = { pickError = null; openDialog() },
                    shape = RoundedCornerShape(14.dp),
                    color = colors.card,
                    contentColor = colors.ink,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                    modifier = Modifier
                        .weight(1f)
                        .height(42.dp),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Phone,
                            contentDescription = null,
                            tint = colors.accent,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = "Enter number",
                            style = MaterialTheme.typography.labelLarge,
                            color = colors.ink,
                        )
                    }
                }
            }
        }
        pickError?.let { message ->
            Text(
                text = message,
                style = MaterialTheme.typography.labelMedium,
                color = colors.danger,
                modifier = Modifier.padding(top = 6.dp),
            )
        }
    }

    if (dialogOpen) {
        AlertDialog(
            onDismissRequest = { dialogOpen = false },
            title = { Text(if (phone.isNotEmpty()) "Edit contact" else "Enter phone number") },
            text = {
                Column {
                    OutlinedTextField(
                        value = draftName,
                        onValueChange = { draftName = it },
                        placeholder = { Text("Name (optional)", color = colors.faint) },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        colors = contactFieldColors(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedTextField(
                        value = draftPhone,
                        onValueChange = { draftPhone = it },
                        placeholder = { Text("Phone number", color = colors.faint) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                        shape = RoundedCornerShape(14.dp),
                        colors = contactFieldColors(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val number = draftPhone.trim()
                        if (number.isNotEmpty()) {
                            onChange(
                                TaskContactDto(
                                    name = draftName.trim(),
                                    phone = number,
                                ),
                            )
                        }
                        dialogOpen = false
                    },
                    enabled = draftPhone.isNotBlank(),
                ) {
                    Text("Save", color = colors.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { dialogOpen = false }) {
                    Text("Cancel", color = colors.faint)
                }
            },
            containerColor = colors.sheet,
        )
    }
}

@Composable
private fun contactFieldColors() = OutlinedTextFieldDefaults.colors(
    focusedBorderColor = flow.accent,
    unfocusedBorderColor = Color.Transparent,
    focusedContainerColor = flow.field,
    unfocusedContainerColor = flow.field,
    focusedTextColor = flow.ink,
    unfocusedTextColor = flow.ink,
    cursorColor = flow.accent,
)

/** Read-only call card shown in the task Info tab. Tapping opens the dialer. */
@Composable
fun ContactCallCard(
    contact: TaskContactDto?,
    modifier: Modifier = Modifier,
) {
    val phone = contact?.phone?.trim().orEmpty()
    if (phone.isEmpty()) return
    val colors = flow
    val context = LocalContext.current
    val label = contact?.name?.trim().orEmpty().ifEmpty { "Contact" }
    Surface(
        onClick = { dialPhone(context, phone) },
        shape = RoundedCornerShape(18.dp),
        color = colors.field,
        contentColor = colors.ink,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.6f)),
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(36.dp)
                    .background(colors.accent.copy(alpha = 0.14f), CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Phone,
                    contentDescription = null,
                    tint = colors.accent,
                    modifier = Modifier.size(18.dp),
                )
            }
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.faint,
                )
                Text(
                    text = phone,
                    style = MaterialTheme.typography.bodyMedium.copy(
                        fontWeight = FontWeight.Medium,
                    ),
                    color = colors.ink,
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = Icons.Rounded.Phone,
                    contentDescription = null,
                    tint = colors.accent,
                    modifier = Modifier.size(16.dp),
                )
                Spacer(modifier = Modifier.width(5.dp))
                Text(
                    text = "Call",
                    style = MaterialTheme.typography.labelLarge,
                    color = colors.accent,
                )
            }
        }
    }
}
