package dev.flowlist.android.ui

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import dev.flowlist.android.data.UpdateInfo

/** Shown once on launch when GitHub has a newer Android release. */
@Composable
fun UpdateDialog(
    info: UpdateInfo,
    currentVersion: String,
    onUpdate: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = flow
    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Text(
                text = "Update available",
                style = MaterialTheme.typography.titleLarge,
                color = colors.ink,
            )
        },
        text = {
            Text(
                text = "Flowlist v${info.latest} is available. You have v$currentVersion. " +
                    "Update to get the latest fixes and features.",
                style = MaterialTheme.typography.bodyMedium,
                color = colors.ink,
            )
        },
        confirmButton = {
            TextButton(onClick = onUpdate) {
                Text("Update", color = colors.accent)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", color = colors.faint)
            }
        },
        containerColor = colors.sheet,
    )
}
