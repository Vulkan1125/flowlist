package dev.flowlist.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** One choice inside a calm single-row selector or menu. */
data class FlowDropdownOption(
    val label: String,
    val selected: Boolean = false,
    val tone: Color? = null,
    val showSelection: Boolean = true,
    val onClick: () -> Unit = {},
)

private val SelectorRowShape = RoundedCornerShape(10.dp)
private val SelectorValueStyle
    @Composable get() = MaterialTheme.typography.bodyMedium.copy(
        fontSize = 14.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight.Medium,
    )
private val SelectorLabelStyle
    @Composable get() = MaterialTheme.typography.labelMedium.copy(
        fontSize = 12.sp,
        lineHeight = 16.sp,
    )

@Composable
private fun FlowDropdownMenuItem(option: FlowDropdownOption, onClick: () -> Unit) {
    val colors = flow
    Row(
        modifier = Modifier
            .heightIn(min = 36.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        option.tone?.let { tone ->
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(tone),
            )
            Spacer(modifier = Modifier.width(8.dp))
        }
        Text(
            text = option.label,
            style = SelectorValueStyle,
            color = when {
                option.tone != null -> option.tone
                option.selected -> colors.accent
                else -> colors.ink
            },
            fontWeight = if (option.selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
        if (option.selected && option.showSelection) {
            Spacer(modifier = Modifier.width(12.dp))
            Icon(
                imageVector = Icons.Rounded.Check,
                contentDescription = "Selected",
                tint = colors.accent,
                modifier = Modifier.size(15.dp),
            )
        }
    }
}

@Composable
private fun SelectorMenu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    options: List<FlowDropdownOption>,
) {
    val colors = flow
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        modifier = Modifier
            .widthIn(min = 168.dp, max = 224.dp)
            .heightIn(max = 320.dp),
        containerColor = colors.raised,
        shape = RoundedCornerShape(14.dp),
    ) {
        options.forEach { option ->
            FlowDropdownMenuItem(option) {
                onDismiss()
                option.onClick()
            }
        }
    }
}

/**
 * Compact single-row selector shaped like a quiet settings row: small label,
 * current value and chevron opening a content-width menu.
 */
@Composable
fun FlowDropdownField(
    label: String,
    value: String,
    options: List<FlowDropdownOption>,
    modifier: Modifier = Modifier,
    valueColor: Color = Color.Unspecified,
    enabled: Boolean = true,
    labelWidth: Dp = 68.dp,
) {
    val colors = flow
    var expanded by remember { mutableStateOf(false) }
    Box(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 2.dp)
                .clip(SelectorRowShape)
                .background(colors.field)
                .clickable(enabled = enabled) { expanded = true }
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = label,
                style = SelectorLabelStyle,
                color = colors.faint,
                maxLines = 1,
                modifier = Modifier.width(labelWidth),
            )
            Text(
                text = value,
                style = SelectorValueStyle,
                color = if (valueColor == Color.Unspecified) colors.ink else valueColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(modifier = Modifier.width(6.dp))
            Box {
                Icon(
                    imageVector = Icons.Rounded.ExpandMore,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(16.dp),
                )
                SelectorMenu(
                    expanded = expanded,
                    onDismiss = { expanded = false },
                    options = options,
                )
            }
        }
    }
}

/**
 * A quiet add/action row whose compact menu holds occasional choices,
 * replacing rows of stacked text buttons.
 */
@Composable
fun FlowMenuRow(
    text: String,
    options: List<FlowDropdownOption>,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    leadingIcon: ImageVector = Icons.Rounded.Add,
) {
    val colors = flow
    var expanded by remember { mutableStateOf(false) }
    Box(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 2.dp)
                .clip(SelectorRowShape)
                .background(colors.field)
                .clickable(enabled = enabled) { expanded = true }
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = if (enabled) colors.accent else colors.faint,
                modifier = Modifier.size(16.dp),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = text,
                style = SelectorValueStyle,
                color = if (enabled) colors.ink else colors.faint,
                modifier = Modifier.weight(1f),
            )
            Spacer(modifier = Modifier.width(6.dp))
            Box {
                Icon(
                    imageVector = Icons.Rounded.ExpandMore,
                    contentDescription = null,
                    tint = colors.faint,
                    modifier = Modifier.size(16.dp),
                )
                SelectorMenu(
                    expanded = expanded,
                    onDismiss = { expanded = false },
                    options = options,
                )
            }
        }
    }
}
