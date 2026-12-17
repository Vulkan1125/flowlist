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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** One choice inside a calm single-row selector or menu. */
data class FlowDropdownOption(
    val label: String,
    val selected: Boolean = false,
    val tone: Color? = null,
    val showSelection: Boolean = true,
    val onClick: () -> Unit = {},
)

private val SelectorRowShape = RoundedCornerShape(14.dp)

@Composable
private fun FlowDropdownMenuItem(option: FlowDropdownOption, onClick: () -> Unit) {
    val colors = flow
    DropdownMenuItem(
        text = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                option.tone?.let { tone ->
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(tone),
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                }
                Text(
                    text = option.label,
                    style = MaterialTheme.typography.bodyMedium,
                    color = when {
                        option.tone != null -> option.tone
                        option.selected -> colors.accent
                        else -> colors.ink
                    },
                    fontWeight = if (option.selected) FontWeight.SemiBold else FontWeight.Normal,
                )
            }
        },
        trailingIcon = if (option.selected && option.showSelection) {
            {
                Icon(
                    imageVector = Icons.Rounded.Check,
                    contentDescription = "Selected",
                    tint = colors.accent,
                    modifier = Modifier.size(18.dp),
                )
            }
        } else {
            null
        },
        onClick = onClick,
    )
}

/**
 * Single-row selector shaped like the date fields: a quiet label, the current
 * value and a chevron that opens a menu. Keeps long option lists out of the
 * sheet until the user needs them.
 */
@Composable
fun FlowDropdownField(
    label: String,
    value: String,
    options: List<FlowDropdownOption>,
    modifier: Modifier = Modifier,
    valueColor: Color = Color.Unspecified,
    enabled: Boolean = true,
    labelWidth: Dp = 78.dp,
) {
    val colors = flow
    var expanded by remember { mutableStateOf(false) }
    var rowWidth by remember { mutableStateOf(0.dp) }
    val density = LocalDensity.current
    Box(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .onSizeChanged { rowWidth = with(density) { it.width.toDp() } }
                .padding(vertical = 3.dp)
                .clip(SelectorRowShape)
                .background(colors.field)
                .clickable(enabled = enabled) { expanded = true }
                .padding(horizontal = 12.dp, vertical = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
                maxLines = 1,
                modifier = Modifier.width(labelWidth),
            )
            Text(
                text = value,
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                color = if (valueColor == Color.Unspecified) colors.ink else valueColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Icon(
                imageVector = Icons.Rounded.ExpandMore,
                contentDescription = null,
                tint = colors.faint,
                modifier = Modifier.size(18.dp),
            )
        }
        DropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            modifier = if (rowWidth > 0.dp) {
                Modifier.width(rowWidth).heightIn(max = 360.dp)
            } else {
                Modifier
            },
            containerColor = colors.raised,
            shape = RoundedCornerShape(18.dp),
        ) {
            options.forEach { option ->
                FlowDropdownMenuItem(option) {
                    expanded = false
                    option.onClick()
                }
            }
        }
    }
}

/**
 * A quiet add/action row whose menu holds occasional choices, replacing rows
 * of stacked text buttons.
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
    var rowWidth by remember { mutableStateOf(0.dp) }
    val density = LocalDensity.current
    Box(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .onSizeChanged { rowWidth = with(density) { it.width.toDp() } }
                .padding(vertical = 3.dp)
                .clip(SelectorRowShape)
                .background(colors.field)
                .clickable(enabled = enabled) { expanded = true }
                .padding(horizontal = 12.dp, vertical = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = if (enabled) colors.accent else colors.faint,
                modifier = Modifier.size(17.dp),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = text,
                style = MaterialTheme.typography.labelLarge,
                color = if (enabled) colors.ink else colors.faint,
                modifier = Modifier.weight(1f),
            )
            Icon(
                imageVector = Icons.Rounded.ExpandMore,
                contentDescription = null,
                tint = colors.faint,
                modifier = Modifier.size(18.dp),
            )
        }
        DropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            modifier = if (rowWidth > 0.dp) {
                Modifier.width(rowWidth).heightIn(max = 360.dp)
            } else {
                Modifier
            },
            containerColor = colors.raised,
            shape = RoundedCornerShape(18.dp),
        ) {
            options.forEach { option ->
                FlowDropdownMenuItem(option) {
                    expanded = false
                    option.onClick()
                }
            }
        }
    }
}
