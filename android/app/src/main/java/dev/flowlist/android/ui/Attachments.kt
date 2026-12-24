package dev.flowlist.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AttachFile
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.FaviconLoader
import dev.flowlist.android.data.attachmentDisplayName
import dev.flowlist.android.data.attachmentUrl
import java.net.URI

/**
 * Shared attachments section used by the task inspector and project editor.
 * Rows read as one calm card: icon tile, name, type/offline status and a single
 * overflow menu for secondary actions. Adding a file or link uses two explicit
 * buttons instead of a hidden dropdown.
 */
@Composable
fun AttachmentSection(
    attachments: List<String>,
    savedAttachments: Set<String> = emptySet(),
    showSaveState: Boolean = false,
    onOpen: (String) -> Unit,
    onToggleSaved: ((String, Boolean) -> Unit)? = null,
    onRenameLink: ((String) -> Unit)? = null,
    onRemove: ((String) -> Unit)? = null,
    onChooseFile: (() -> Unit)? = null,
    onAddLink: (() -> Unit)? = null,
    error: String? = null,
    modifier: Modifier = Modifier,
    emptyTitle: String = "No attachments yet",
    emptyBody: String = "Add a file or link to keep it with this item.",
) {
    val colors = flow
    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "ATTACHMENTS",
                style = MaterialTheme.typography.labelMedium.copy(letterSpacing = 0.7.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
            )
            if (attachments.isNotEmpty()) {
                Spacer(modifier = Modifier.width(7.dp))
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(colors.accent.copy(alpha = 0.12f))
                        .padding(horizontal = 7.dp, vertical = 1.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "${attachments.size}",
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontWeight = FontWeight.SemiBold,
                        ),
                        color = colors.accent,
                    )
                }
            }
        }
        Spacer(modifier = Modifier.height(8.dp))
        if (attachments.isEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(18.dp))
                    .padding(horizontal = 14.dp, vertical = 13.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(RoundedCornerShape(11.dp))
                        .background(colors.card),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.AttachFile,
                        contentDescription = null,
                        tint = colors.faint,
                        modifier = Modifier.size(18.dp),
                    )
                }
                Spacer(modifier = Modifier.width(11.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = emptyTitle,
                        style = MaterialTheme.typography.bodyMedium.copy(
                            fontWeight = FontWeight.Medium,
                        ),
                        color = colors.ink,
                    )
                    Spacer(modifier = Modifier.height(1.dp))
                    Text(
                        text = emptyBody,
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                    )
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(18.dp)),
            ) {
                attachments.forEachIndexed { index, path ->
                    if (index > 0) {
                        HorizontalDivider(
                            color = colors.hairline.copy(alpha = 0.55f),
                            modifier = Modifier.padding(start = 60.dp),
                        )
                    }
                    AttachmentRow(
                        path = path,
                        saved = path in savedAttachments,
                        showSaveState = showSaveState,
                        onOpen = { onOpen(path) },
                        onToggleSaved = onToggleSaved,
                        onRenameLink = onRenameLink,
                        onRemove = onRemove,
                    )
                }
            }
        }
        if (error != null) {
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = error,
                style = MaterialTheme.typography.labelSmall,
                color = colors.danger,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
        }
        if (onChooseFile != null || onAddLink != null) {
            Spacer(modifier = Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (onChooseFile != null) {
                    AttachmentAddButton(
                        label = "Choose file",
                        icon = Icons.Rounded.AttachFile,
                        onClick = onChooseFile,
                        modifier = Modifier.weight(1f),
                    )
                }
                if (onAddLink != null) {
                    AttachmentAddButton(
                        label = "Add link",
                        icon = Icons.Rounded.Link,
                        onClick = onAddLink,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }
}

@Composable
private fun AttachmentRow(
    path: String,
    saved: Boolean,
    showSaveState: Boolean,
    onOpen: () -> Unit,
    onToggleSaved: ((String, Boolean) -> Unit)?,
    onRenameLink: ((String) -> Unit)?,
    onRemove: ((String) -> Unit)?,
) {
    val colors = flow
    val isLink = path.startsWith("http://") || path.startsWith("https://")
    val display = attachmentDisplayName(path)
    val subtitle = attachmentSubtitle(path)
    val hasActions = (isLink && onRenameLink != null) ||
        (!isLink && onToggleSaved != null) ||
        onRemove != null
    var menu by remember(path) { mutableStateOf(false) }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onOpen)
            .padding(start = 12.dp, end = 6.dp, top = 9.dp, bottom = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(36.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(colors.card)
                .border(1.dp, colors.hairline.copy(alpha = 0.65f), RoundedCornerShape(12.dp)),
            contentAlignment = Alignment.Center,
        ) {
            if (isLink) {
                AttachmentFavicon(path, colors.accent)
            } else {
                Icon(
                    imageVector = Icons.Rounded.AttachFile,
                    contentDescription = null,
                    tint = colors.accent,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        Spacer(modifier = Modifier.width(11.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = display,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontWeight = FontWeight.Medium,
                ),
                color = colors.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(1.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (showSaveState && !isLink) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(if (saved) colors.success else colors.faint.copy(alpha = 0.55f)),
                    )
                    Spacer(modifier = Modifier.width(5.dp))
                    Text(
                        text = if (saved) "Saved offline" else "Online only",
                        style = MaterialTheme.typography.labelSmall,
                        color = if (saved) colors.success else colors.faint,
                        maxLines = 1,
                    )
                    Text(
                        text = "  ·  ",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.faint,
                        maxLines = 1,
                    )
                }
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        if (hasActions) {
            Box {
                IconButton(
                    onClick = { menu = true },
                    modifier = Modifier.size(34.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.MoreVert,
                        contentDescription = "Attachment actions",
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
                    if (isLink && onRenameLink != null) {
                        DropdownMenuItem(
                            text = { Text("Rename link", color = colors.ink) },
                            onClick = {
                                menu = false
                                onRenameLink(path)
                            },
                        )
                    }
                    if (!isLink && onToggleSaved != null) {
                        DropdownMenuItem(
                            text = {
                                Text(
                                    if (saved) "Remove offline copy" else "Save for offline",
                                    color = colors.ink,
                                )
                            },
                            onClick = {
                                menu = false
                                onToggleSaved(path, !saved)
                            },
                        )
                    }
                    if (onRemove != null) {
                        DropdownMenuItem(
                            text = { Text("Remove attachment", color = colors.danger) },
                            onClick = {
                                menu = false
                                onRemove(path)
                            },
                        )
                    }
                }
            }
        } else {
            Spacer(modifier = Modifier.width(6.dp))
        }
    }
}

@Composable
private fun AttachmentAddButton(
    label: String,
    icon: ImageVector,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    Surface(
        onClick = onClick,
        modifier = modifier.height(42.dp),
        shape = RoundedCornerShape(14.dp),
        color = colors.card,
        contentColor = colors.ink,
        border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
        tonalElevation = 0.dp,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = colors.accent,
                modifier = Modifier.size(16.dp),
            )
            Spacer(modifier = Modifier.width(6.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                color = colors.ink,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun AttachmentFavicon(path: String, tint: Color) {
    var bitmap by remember(path) { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
    LaunchedEffect(path) {
        bitmap = FaviconLoader.load(path)?.asImageBitmap()
    }
    val image = bitmap
    if (image != null) {
        Image(
            bitmap = image,
            contentDescription = null,
            modifier = Modifier
                .size(18.dp)
                .clip(RoundedCornerShape(4.dp)),
        )
    } else {
        Icon(
            imageVector = Icons.Rounded.Link,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(18.dp),
        )
    }
}

private fun attachmentSubtitle(path: String): String {
    val isLink = path.startsWith("http://") || path.startsWith("https://")
    if (isLink) {
        val url = attachmentUrl(path)
        val host = runCatching { URI(url).host }.getOrNull()
            ?.removePrefix("www.")
            ?.takeIf { it.isNotBlank() }
        return host ?: url
    }
    val extension = path.substringAfterLast('/').substringAfterLast('.', "")
        .substringBefore('\t')
        .uppercase()
    return if (extension.isNotBlank() && extension.length <= 5) {
        "$extension file"
    } else {
        "File"
    }
}
