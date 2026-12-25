package dev.flowlist.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.ViewKanban
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.zIndex
import kotlinx.coroutines.isActive
import kotlin.math.abs
import kotlin.math.roundToInt
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.flowlist.android.data.BoardCardView
import dev.flowlist.android.data.BoardColumnDto
import dev.flowlist.android.data.BoardDto
import dev.flowlist.android.data.BoardView
import dev.flowlist.android.data.Db
import dev.flowlist.android.data.FolderDto
import dev.flowlist.android.data.ProjectDto
import dev.flowlist.android.data.Repository
import dev.flowlist.android.data.TaskDto
import dev.flowlist.android.data.TaskView
import dev.flowlist.android.data.Ulid
import dev.flowlist.android.data.boardCandidates
import dev.flowlist.android.data.boardView
import dev.flowlist.android.data.projectFilterJson
import dev.flowlist.android.data.allTasksFilterJson
import dev.flowlist.android.data.label
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

private val boardPalette = mapOf(
    "red" to Color(0xFFE5484D),
    "orange" to Color(0xFFF76B15),
    "amber" to Color(0xFFF5A524),
    "green" to Color(0xFF30A46C),
    "teal" to Color(0xFF12A594),
    "blue" to Color(0xFF0090FF),
    "indigo" to Color(0xFF3E63DD),
    "purple" to Color(0xFF8E4EC6),
    "pink" to Color(0xFFE93D82),
    "gray" to Color(0xFF8B8D98),
)

private val boardColorChoices = listOf(
    "red", "orange", "amber", "green", "teal", "blue", "indigo", "purple", "pink", "gray",
)

fun boardColor(token: String?): Color? {
    val raw = token?.trim()?.lowercase().orEmpty()
    if (raw.isEmpty()) return null
    boardPalette[raw]?.let { return it }
    if (raw.startsWith("#") && raw.length == 7) {
        return raw.drop(1).toLongOrNull(16)?.let { Color(it or 0xFF000000) }
    }
    return boardPalette.entries.firstOrNull { raw.contains(it.key) }?.value
}

private fun JsonObject.boardText(key: String): String? =
    (this[key] as? JsonPrimitive)?.contentOrNull

fun boardFilterProjectId(filter: JsonElement?): String? {
    val root = filter as? JsonObject ?: return null
    if (root.boardText("type") != "any") return null
    val nodes = root["nodes"] as? JsonArray ?: return null
    val active = nodes.filterNot { node ->
        val obj = node as? JsonObject
        obj?.boardText("type") == "comment" || obj?.boardText("type") == "disabled"
    }
    if (active.size != 1) return null
    val node = active.first() as? JsonObject ?: return null
    if (node.boardText("type") != "condition") return null
    val condition = node["condition"] as? JsonObject ?: return null
    return if (condition.boardText("type") == "project") condition.boardText("id") else null
}

fun boardFilterIsAll(filter: JsonElement?): Boolean {
    val root = filter as? JsonObject ?: return true
    if (root.boardText("type") != "all") return false
    val nodes = root["nodes"] as? JsonArray ?: return true
    return nodes.all { node ->
        val obj = node as? JsonObject
        obj?.boardText("type") == "comment" || obj?.boardText("type") == "disabled"
    }
}

private data class BoardCardDrag(
    val task: TaskView,
    val fromColumnId: String,
    val grabOffset: Offset,
    val pointer: Offset,
)

private data class BoardDropTarget(
    val columnId: String,
    val position: JsonElement,
)

private fun boardCardStripe(task: TaskView, placementColor: String?, colors: dev.flowlist.android.ui.FlowColors): Color =
    boardColor(placementColor) ?: when (task.priority) {
        "high" -> colors.danger
        "medium" -> colors.warning
        "low" -> LowPriorityBlue
        else -> colors.accent.copy(alpha = 0.35f)
    }

private fun computeBoardDropTarget(
    pointer: Offset,
    draggedTaskId: String,
    view: BoardView,
    db: Db?,
    board: BoardDto,
    columnBounds: Map<String, Rect>,
    cardBounds: Map<String, Rect>,
): BoardDropTarget? {
    val bounds = view.columns.mapNotNull { column ->
        columnBounds[column.column.id]?.let { column to it }
    }
    if (bounds.isEmpty()) return null
    val top = bounds.minOf { it.second.top }
    val bottom = bounds.maxOf { it.second.bottom }
    if (pointer.y < top - 24f || pointer.y > bottom + 72f) return null
    val target = bounds.firstOrNull { (_, rect) -> rect.contains(pointer) }?.first
        ?: bounds.minByOrNull { (_, rect) ->
            when {
                pointer.x < rect.left -> rect.left - pointer.x
                pointer.x > rect.right -> pointer.x - rect.right
                else -> 0f
            }
        }?.first
        ?: return null
    val others = boardVisualOrder(db, board, target).filter { it.id != draggedTaskId }
    val before = others.firstOrNull { task ->
        cardBounds[task.id]?.let { rect -> pointer.y < rect.center.y } == true
    }
    val last = others.lastOrNull { cardBounds.containsKey(it.id) }
    val position: JsonElement = when {
        before != null -> buildJsonObject { put("before", before.id) }
        last != null -> buildJsonObject { put("after", last.id) }
        else -> JsonPrimitive("bottom")
    }
    return BoardDropTarget(target.column.id, position)
}

private val boardCardFieldOrder = listOf(
    "project", "tags", "due", "defer", "planned", "priority", "flag",
    "estimate", "checklist", "attachments", "description", "created", "changed", "urgency",
)

private val boardSwimlaneChoices = listOf(
    null to "None",
    "project" to "Project",
    "folder" to "Folder",
    "tag" to "Tag",
    "priority" to "Priority",
    "flag" to "Flag",
)

private fun boardCardFieldLabel(field: String): String = when (field) {
    "project" -> "Project"
    "tags" -> "Tags"
    "due" -> "Due"
    "defer" -> "Defer"
    "planned" -> "Planned"
    "priority" -> "Priority"
    "flag" -> "Flag"
    "estimate" -> "Estimate"
    "checklist" -> "Checklist"
    "attachments" -> "Attachments"
    "description" -> "Description"
    "created" -> "Created"
    "changed" -> "Changed"
    "urgency" -> "Urgency"
    else -> field
}

private fun boardFolderPath(db: Db?, folderId: String?): String {
    if (folderId == null) return ""
    val folders = db?.folders.orEmpty()
    val parts = mutableListOf<String>()
    var current: String? = folderId
    var guard = 0
    while (current != null && guard++ < 16) {
        val folder = folders[current] ?: break
        parts.add(0, folder.name)
        current = folder.parent
    }
    return parts.joinToString(" / ")
}

private fun boardCardMeta(db: Db?, board: BoardDto, task: TaskView): String {
    val fields = board.cardFields
    if (fields.isEmpty()) return ""
    val parts = mutableListOf<String>()
    if ("project" in fields) task.projectName?.takeIf { it.isNotBlank() }?.let { parts.add(it) }
    if ("tags" in fields && task.tags.isNotEmpty()) {
        parts.add(task.tags.take(2).joinToString(" ") { "#$it" })
    }
    if ("due" in fields) task.due?.let { parts.add(it.label()) }
    if ("defer" in fields) task.defer?.let { parts.add("Defer ${it.label()}") }
    if ("planned" in fields) task.planned?.let { parts.add("Plan ${it.label()}") }
    if ("priority" in fields && task.priority != null) {
        parts.add(task.priority.replaceFirstChar { it.uppercase() })
    }
    if ("flag" in fields && task.flagged) parts.add("Flagged")
    if ("estimate" in fields) task.estimateMin?.let { minutes ->
        if (minutes > 0) parts.add(formatEstimate(minutes))
    }
    if ("checklist" in fields && task.checklistTotal > 0) {
        parts.add("${task.checklistDone}/${task.checklistTotal}")
    }
    if ("attachments" in fields && task.attachments.isNotEmpty()) {
        parts.add("${task.attachments.size} ${if (task.attachments.size == 1) "attachment" else "attachments"}")
    }
    if ("description" in fields && task.notes.isNotBlank()) parts.add("Notes")
    if ("created" in fields) task.createdAt.takeIf { it.length >= 10 }?.let { parts.add(it.take(10)) }
    if ("changed" in fields) task.modifiedAt.takeIf { it.length >= 10 }?.let { parts.add(it.take(10)) }
    return parts.joinToString("  ·  ")
}

private fun boardLaneLabel(db: Db?, board: BoardDto, card: BoardCardView): String {
    val task = card.task
    return when (board.swimlaneBy) {
        "project" -> task.projectName?.takeIf { it.isNotBlank() } ?: "Inbox"
        "folder" -> boardFolderPath(db, task.projectId?.let { db?.projects?.get(it)?.folder }).ifBlank { "No folder" }
        "tag" -> task.tags.firstOrNull() ?: "No tag"
        "priority" -> when (task.priority) {
            "high" -> "High priority"
            "medium" -> "Medium priority"
            "low" -> "Low priority"
            else -> "No priority"
        }
        "flag" -> if (task.flagged) "Flagged" else "Not flagged"
        else -> ""
    }
}

private fun boardLaneGroups(
    db: Db?,
    board: BoardDto,
    cards: List<BoardCardView>,
): List<Pair<String?, List<BoardCardView>>> {
    if (board.swimlaneBy == null) return listOf(null to cards)
    val groups = LinkedHashMap<String, MutableList<BoardCardView>>()
    cards.forEach { card ->
        groups.getOrPut(boardLaneLabel(db, board, card)) { mutableListOf() }.add(card)
    }
    return groups.map { (label, laneCards) -> label to laneCards.toList() }
}

private fun boardVisualOrder(
    db: Db?,
    board: BoardDto,
    column: dev.flowlist.android.data.BoardColumnView,
): List<TaskView> =
    boardLaneGroups(db, board, column.cards)
        .flatMap { it.second }
        .map { it.task }

@Composable
fun BoardPage(
    board: BoardDto,
    db: Db?,
    repository: Repository,
    onOpenTask: (TaskView) -> Unit,
    onToggleTask: (TaskView) -> Unit,
    onDeleted: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val scope = rememberCoroutineScope()
    var showEdit by remember { mutableStateOf(false) }
    var showDelete by remember { mutableStateOf(false) }
    var addColumnOpen by remember { mutableStateOf(false) }
    var editColumn by remember { mutableStateOf<BoardColumnDto?>(null) }
    var removeColumn by remember { mutableStateOf<BoardColumnDto?>(null) }
    var quickAddColumn by remember { mutableStateOf<BoardColumnDto?>(null) }
    var addExistingColumn by remember { mutableStateOf<BoardColumnDto?>(null) }
    var moveCard by remember { mutableStateOf<TaskView?>(null) }
    var colorCard by remember { mutableStateOf<TaskView?>(null) }
    var boardMenu by remember { mutableStateOf(false) }
    val view = remember(db, board) {
        if (db != null) boardView(db, board) else BoardView(board, emptyList())
    }
    val counts = remember(view) { view.columns.associate { it.column.id to it.count } }
    val totalCards = view.columns.sumOf { it.count }
    val columnScroll = rememberScrollState()
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val hapticsEnabled = LocalHapticsEnabled.current
    val rootOrigin = remember { mutableStateOf(Offset.Zero) }
    val rootSize = remember { mutableStateOf(IntSize.Zero) }
    val columnBounds = remember { mutableStateMapOf<String, Rect>() }
    val cardBounds = remember { mutableStateMapOf<String, Rect>() }
    var dragState by remember { mutableStateOf<BoardCardDrag?>(null) }
    val dropTarget = dragState?.let { state ->
        computeBoardDropTarget(state.pointer, state.task.id, view, db, board, columnBounds, cardBounds)
    }
    val dropObject = dropTarget?.position as? JsonObject
    val dropBeforeId = (dropObject?.get("before") as? JsonPrimitive)?.contentOrNull
    val dropAfterId = (dropObject?.get("after") as? JsonPrimitive)?.contentOrNull
    val dropBottomColumn = if ((dropTarget?.position as? JsonPrimitive)?.contentOrNull == "bottom") {
        dropTarget?.columnId
    } else {
        null
    }

    fun finishDrag() {
        val state = dragState ?: return
        val target = computeBoardDropTarget(
            state.pointer,
            state.task.id,
            view,
            db,
            board,
            columnBounds,
            cardBounds,
        )
        dragState = null
        if (target == null) return
        val column = view.columns.firstOrNull { it.column.id == target.columnId }?.column ?: return
        scope.launch {
            repository.moveCard(board, state.task, column, target.position)
        }
    }

    LaunchedEffect(dragState != null) {
        if (dragState == null) return@LaunchedEffect
        while (isActive) {
            val state = dragState ?: break
            val size = rootSize.value
            if (size.width > 0) {
                val origin = rootOrigin.value
                val edge = with(density) { 60.dp.toPx() }
                val leftEdge = origin.x + edge
                val rightEdge = origin.x + size.width - edge
                val px = state.pointer.x
                val amount = when {
                    px < leftEdge -> -((leftEdge - px) / edge).coerceIn(0.18f, 1f)
                    px > rightEdge -> ((px - rightEdge) / edge).coerceIn(0.18f, 1f)
                    else -> 0f
                }
                if (amount != 0f) {
                    columnScroll.scrollBy(amount * with(density) { 12.dp.toPx() })
                }
            }
            withFrameNanos { }
        }
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .onGloballyPositioned { coordinates ->
                rootOrigin.value = coordinates.boundsInWindow().topLeft
                rootSize.value = coordinates.size
            },
    ) {
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Surface(
                onClick = {
                    addExistingColumn = view.columns.firstOrNull()?.column
                },
                enabled = view.columns.isNotEmpty(),
                shape = CircleShape,
                color = colors.card,
                contentColor = colors.ink,
                border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.85f)),
                tonalElevation = 0.dp,
                modifier = Modifier.height(38.dp),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Rounded.Add, null, tint = colors.accent, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(5.dp))
                    Text("Add existing", style = MaterialTheme.typography.labelMedium, color = colors.ink)
                }
            }
            Text(
                text = "${view.columns.size} columns · $totalCards cards",
                style = MaterialTheme.typography.labelSmall,
                color = colors.faint,
                maxLines = 1,
                modifier = Modifier.weight(1f),
            )
            Box {
                IconButton(onClick = { boardMenu = true }, modifier = Modifier.size(36.dp)) {
                    Icon(
                        Icons.Rounded.MoreVert,
                        contentDescription = "Board actions",
                        tint = colors.faint,
                        modifier = Modifier.size(19.dp),
                    )
                }
                DropdownMenu(
                    expanded = boardMenu,
                    onDismissRequest = { boardMenu = false },
                    containerColor = colors.raised,
                    shape = RoundedCornerShape(20.dp),
                ) {
                    DropdownMenuItem(
                        text = { Text("Edit board") },
                        onClick = { boardMenu = false; showEdit = true },
                    )
                    DropdownMenuItem(
                        text = { Text("Add column") },
                        onClick = { boardMenu = false; addColumnOpen = true },
                    )
                    DropdownMenuItem(
                        text = { Text("Delete board", color = colors.danger) },
                        onClick = { boardMenu = false; showDelete = true },
                    )
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .horizontalScroll(columnScroll)
                .padding(horizontal = 12.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            view.columns.forEach { columnView ->
                val column = columnView.column
                val columnTint = boardColor(column.color)
                val columnColor = columnTint ?: colors.accent
                val columnDrop = dropTarget?.columnId == column.id
                var columnMenu by remember(column.id) { mutableStateOf(false) }
                val columnBackground = if (columnTint != null) {
                    columnTint.copy(alpha = 0.08f).compositeOver(colors.field)
                } else {
                    colors.field
                }
                DisposableEffect(column.id) {
                    onDispose { columnBounds.remove(column.id) }
                }
                Column(
                    modifier = Modifier
                        .width(280.dp)
                        .fillMaxHeight()
                        .padding(bottom = 6.dp)
                        .onGloballyPositioned { coordinates ->
                            columnBounds[column.id] = coordinates.boundsInWindow()
                        }
                        .clip(RoundedCornerShape(22.dp))
                        .background(
                            if (columnDrop) {
                                colors.accent.copy(alpha = 0.06f).compositeOver(columnBackground)
                            } else {
                                columnBackground
                            },
                        )
                        .border(
                            if (columnDrop) 1.5.dp else 1.dp,
                            when {
                                columnDrop -> colors.accent.copy(alpha = 0.7f)
                                columnTint != null -> columnTint.copy(alpha = 0.38f)
                                else -> colors.hairline.copy(alpha = 0.7f)
                            },
                            RoundedCornerShape(22.dp),
                        ),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(
                                columnColor.copy(alpha = if (columnTint != null) 0.14f else 0.06f),
                            ),
                    ) {
                        Box(modifier = Modifier.fillMaxWidth()) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .pointerInput(column.id) {
                                        detectTapGestures(
                                            onLongPress = {
                                                if (hapticsEnabled) {
                                                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                                }
                                                columnMenu = true
                                            },
                                        )
                                    }
                                    .semantics {
                                        onLongClick(label = "Column options") {
                                            columnMenu = true
                                            true
                                        }
                                    }
                                    .padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = column.name,
                                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                                    color = colors.ink,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                if (column.kind == "done") {
                                    Icon(
                                        Icons.Rounded.Check,
                                        contentDescription = "Done column",
                                        tint = colors.success,
                                        modifier = Modifier.size(16.dp),
                                    )
                                    Spacer(Modifier.width(4.dp))
                                }
                                val wip = column.wipLimit
                                val countText = if (wip != null) "${columnView.count}/$wip" else "${columnView.count}"
                                Text(
                                    text = countText,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = if (columnView.overWip) colors.danger else colors.faint,
                                )
                            }
                            ColumnHeaderMenu(
                                expanded = columnMenu,
                                onDismiss = { columnMenu = false },
                                canRemove = view.columns.size > 1,
                                onAddCard = { quickAddColumn = column },
                                onAddExisting = { addExistingColumn = column },
                                onEdit = { editColumn = column },
                                onRemove = { removeColumn = column },
                            )
                        }
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(1.dp)
                                .background(colors.hairline.copy(alpha = 0.55f)),
                        )
                    }
                    if (columnView.cards.isEmpty()) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 14.dp, vertical = 22.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = if (column.kind == "done") "Completed cards land here." else "No cards yet.",
                                style = MaterialTheme.typography.labelMedium,
                                color = colors.faint,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                    val laneGroups = remember(db, board, columnView.cards) {
                        boardLaneGroups(db, board, columnView.cards)
                    }
                    LazyColumn(
                        modifier = Modifier.fillMaxWidth().weight(1f),
                        contentPadding = PaddingValues(top = 8.dp, bottom = 96.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        laneGroups.forEach { (lane, laneCards) ->
                            if (lane != null) {
                                item(key = "lane-${column.id}-$lane") {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(horizontal = 12.dp, vertical = 2.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(6.dp)
                                                .clip(CircleShape)
                                                .background(columnColor),
                                        )
                                        Spacer(Modifier.width(6.dp))
                                        Text(
                                            text = lane,
                                            style = MaterialTheme.typography.labelSmall.copy(
                                                fontWeight = FontWeight.SemiBold,
                                            ),
                                            color = colors.faint,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                            items(laneCards, key = { it.task.id }) { card ->
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    if (dropBeforeId == card.task.id) {
                                        DropIndicatorLine()
                                    }
                                    BoardCard(
                                        card = card,
                                        column = column,
                                        metaLine = boardCardMeta(db, board, card.task),
                                        dragging = dragState?.task?.id == card.task.id,
                                        onClick = { onOpenTask(card.task) },
                                        onToggle = { onToggleTask(card.task) },
                                        onMove = { moveCard = card.task },
                                        onColor = { colorCard = card.task },
                                        onRemove = {
                                            scope.launch {
                                                repository.removeCardFromBoard(board, card.task)
                                            }
                                        },
                                        onBounds = { rect -> cardBounds[card.task.id] = rect },
                                        onDragStart = { rect, local ->
                                            if (hapticsEnabled) {
                                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                            }
                                            dragState = BoardCardDrag(
                                                task = card.task,
                                                fromColumnId = column.id,
                                                grabOffset = local,
                                                pointer = rect.topLeft + local,
                                            )
                                        },
                                        onDrag = { delta ->
                                            dragState = dragState?.let { it.copy(pointer = it.pointer + delta) }
                                        },
                                        onDragEnd = { finishDrag() },
                                    )
                                    if (dropAfterId == card.task.id) {
                                        DropIndicatorLine()
                                    }
                                }
                            }
                        }
                        if (dropBottomColumn == column.id && columnView.cards.isNotEmpty()) {
                            item(key = "drop-bottom-${column.id}") {
                                DropIndicatorLine()
                            }
                        }
                        item(key = "add-card-${column.id}") {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 10.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable { quickAddColumn = column }
                                    .padding(horizontal = 10.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(Icons.Rounded.Add, null, tint = colors.faint, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text(
                                    "Add card",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = colors.faint,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
    dragState?.let { state ->
        val placement = view.columns
            .flatMap { it.cards }
            .firstOrNull { it.task.id == state.task.id }
            ?.placement
        val stripe = boardCardStripe(state.task, placement?.color, colors)
        val x = state.pointer.x - rootOrigin.value.x - state.grabOffset.x
        val y = state.pointer.y - rootOrigin.value.y - state.grabOffset.y
        BoardDragPreview(
            task = state.task,
            stripe = stripe,
            modifier = Modifier
                .offset { IntOffset(x.roundToInt(), y.roundToInt()) }
                .width(250.dp)
                .zIndex(20f),
        )
    }
    }

    if (showEdit) {
        BoardEditSheet(
            board = board,
            db = db,
            onDismiss = { showEdit = false },
            onSave = { name, description, filter, swimlaneBy, cardFields ->
                showEdit = false
                scope.launch {
                    repository.updateBoard(
                        board,
                        name,
                        description,
                        filter,
                        swimlaneBy,
                        cardFields,
                    )
                }
            },
        )
    }
    if (addColumnOpen) {
        BoardColumnEditSheet(
            column = null,
            onDismiss = { addColumnOpen = false },
            onSave = { column ->
                addColumnOpen = false
                scope.launch { repository.addBoardColumn(board.id, column) }
            },
        )
    }
    editColumn?.let { column ->
        BoardColumnEditSheet(
            column = column,
            onDismiss = { editColumn = null },
            onSave = { updated ->
                editColumn = null
                scope.launch { repository.updateBoardColumn(board.id, updated) }
            },
        )
    }
    removeColumn?.let { column ->
        AlertDialog(
            onDismissRequest = { removeColumn = null },
            title = { Text("Remove column?") },
            text = {
                Text("Cards in “${column.name}” move to another column. Undo restores the column.")
            },
            confirmButton = {
                TextButton(onClick = {
                    val target = view.columns.firstOrNull { it.column.id != column.id }?.column
                    removeColumn = null
                    scope.launch {
                        repository.removeBoardColumn(board.id, column, target?.id)
                    }
                }) { Text("Remove", color = colors.danger) }
            },
            dismissButton = {
                TextButton(onClick = { removeColumn = null }) { Text("Cancel", color = colors.faint) }
            },
            containerColor = colors.sheet,
        )
    }
    if (showDelete) {
        AlertDialog(
            onDismissRequest = { showDelete = false },
            title = { Text("Delete board?") },
            text = { Text("Tasks stay in your library. Only this board and its placements are removed.") },
            confirmButton = {
                TextButton(onClick = {
                    showDelete = false
                    scope.launch {
                        repository.deleteBoard(board)
                        onDeleted()
                    }
                }) { Text("Delete", color = colors.danger) }
            },
            dismissButton = {
                TextButton(onClick = { showDelete = false }) { Text("Cancel", color = colors.faint) }
            },
            containerColor = colors.sheet,
        )
    }
    addExistingColumn?.let { column ->
        BoardTaskPickerSheet(
            board = board,
            column = column,
            db = db,
            onDismiss = { addExistingColumn = null },
            onPick = { task ->
                addExistingColumn = null
                scope.launch { repository.addTaskToBoard(board, task, column) }
            },
        )
    }
    moveCard?.let { task ->
        BoardColumnPickerSheet(
            title = "Move “${task.title}” to",
            columns = view.columns.map { it.column },
            selectedId = view.columns.firstOrNull { column -> column.cards.any { it.task.id == task.id } }?.column?.id,
            onDismiss = { moveCard = null },
            onPick = { column ->
                moveCard = null
                scope.launch { repository.moveCard(board, task, column) }
            },
        )
    }
    colorCard?.let { task ->
        val current = board.placements[task.id]?.color
        BoardColorSheet(
            title = "Card colour",
            current = current,
            onDismiss = { colorCard = null },
            onPick = { color ->
                colorCard = null
                scope.launch { repository.setCardColor(board, task, color) }
            },
        )
    }
    quickAddColumn?.let { column ->
        CaptureSheet(
            destination = "${board.name} → ${column.name}",
            onDismiss = { quickAddColumn = null },
            onAdd = { text, _ ->
                quickAddColumn = null
                scope.launch {
                    val task = repository.capture(text)
                    if (task != null) repository.addTaskToBoard(board, task, column)
                }
            },
        )
    }
}

@Composable
private fun ColumnHeaderMenu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    canRemove: Boolean,
    onAddCard: () -> Unit,
    onAddExisting: () -> Unit,
    onEdit: () -> Unit,
    onRemove: () -> Unit,
) {
    val colors = flow
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        containerColor = colors.raised,
        shape = RoundedCornerShape(18.dp),
    ) {
        DropdownMenuItem(
            text = { Text("Add card") },
            onClick = { onDismiss(); onAddCard() },
        )
        DropdownMenuItem(
            text = { Text("Add existing task") },
            onClick = { onDismiss(); onAddExisting() },
        )
        DropdownMenuItem(
            text = { Text("Edit column") },
            onClick = { onDismiss(); onEdit() },
        )
        if (canRemove) {
            DropdownMenuItem(
                text = { Text("Remove column", color = colors.danger) },
                onClick = { onDismiss(); onRemove() },
            )
        }
    }
}

@Composable
private fun BoardCard(
    card: BoardCardView,
    column: BoardColumnDto,
    metaLine: String = "",
    dragging: Boolean = false,
    onClick: () -> Unit,
    onToggle: () -> Unit,
    onMove: () -> Unit,
    onColor: () -> Unit,
    onRemove: () -> Unit,
    onBounds: (Rect) -> Unit = {},
    onDragStart: (Rect, Offset) -> Unit = { _, _ -> },
    onDrag: (Offset) -> Unit = {},
    onDragEnd: () -> Unit = {},
) {
    val colors = flow
    val task = card.task
    val custom = boardColor(card.placement?.color)
    val stripe = boardCardStripe(task, card.placement?.color, colors)
    val shape = RoundedCornerShape(16.dp)
    var menu by remember { mutableStateOf(false) }
    var cardRect by remember { mutableStateOf<Rect?>(null) }
    val latestStart by rememberUpdatedState(onDragStart)
    val latestDrag by rememberUpdatedState(onDrag)
    val latestEnd by rememberUpdatedState(onDragEnd)
    val meta = metaLine
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp)
            .alpha(if (dragging) 0.25f else 1f)
            .shadow(if (colors.dark) 0.dp else 1.5.dp, shape)
            .onGloballyPositioned { coordinates ->
                val rect = coordinates.boundsInWindow()
                cardRect = rect
                onBounds(rect)
            }
            .clip(shape)
            .background(
                if (custom != null) {
                    custom.copy(alpha = 0.10f).compositeOver(colors.field)
                } else {
                    colors.card
                },
            )
            .border(
                1.dp,
                custom?.copy(alpha = 0.4f) ?: colors.hairline.copy(alpha = 0.7f),
                shape,
            )
            .clickable(onClick = onClick)
            .pointerInput(task.id, column.id) {
                detectDragGesturesAfterLongPress(
                    onDragStart = { local ->
                        cardRect?.let { rect -> latestStart(rect, local) }
                    },
                    onDrag = { change, dragAmount ->
                        change.consume()
                        latestDrag(dragAmount)
                    },
                    onDragEnd = { latestEnd() },
                    onDragCancel = { latestEnd() },
                )
            }
            .padding(start = 8.dp, end = 2.dp, top = 8.dp, bottom = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Box(
                modifier = Modifier
                    .padding(top = 3.dp)
                    .width(3.dp)
                    .height(20.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(stripe),
            )
            Spacer(Modifier.width(7.dp))
            CheckCircle(
                checked = task.completed,
                onClick = onToggle,
                priority = task.priority,
            )
            Spacer(Modifier.width(8.dp))
            Column(modifier = Modifier.weight(1f).padding(top = 1.dp)) {
                Text(
                    text = task.title,
                    style = MaterialTheme.typography.bodyMedium.copy(
                        fontWeight = FontWeight.Medium,
                        lineHeight = 19.sp,
                    ),
                    color = if (task.completed) colors.faint else colors.ink,
                    textDecoration = if (task.completed) {
                        androidx.compose.ui.text.style.TextDecoration.LineThrough
                    } else {
                        null
                    },
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (meta.isNotEmpty()) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = meta,
                        style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.5.sp),
                        color = colors.faint,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Box {
                IconButton(onClick = { menu = true }, modifier = Modifier.size(30.dp)) {
                    Icon(
                        Icons.Rounded.MoreVert,
                        contentDescription = "Card actions",
                        tint = colors.faint,
                        modifier = Modifier.size(17.dp),
                    )
                }
                DropdownMenu(
                    expanded = menu,
                    onDismissRequest = { menu = false },
                    containerColor = colors.raised,
                    shape = RoundedCornerShape(18.dp),
                ) {
                    DropdownMenuItem(
                        text = { Text("Move to…") },
                        onClick = { menu = false; onMove() },
                    )
                    DropdownMenuItem(
                        text = { Text("Card colour…") },
                        onClick = { menu = false; onColor() },
                    )
                    if (card.placement != null) {
                        DropdownMenuItem(
                            text = { Text("Remove from board", color = colors.danger) },
                            onClick = { menu = false; onRemove() },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun DropIndicatorLine() {
    val colors = flow
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 2.dp)
            .height(3.dp)
            .clip(CircleShape)
            .background(colors.accent),
    )
}

@Composable
private fun BoardDragPreview(
    task: TaskView,
    stripe: Color,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    val shape = RoundedCornerShape(16.dp)
    Row(
        modifier = modifier
            .shadow(8.dp, shape)
            .clip(shape)
            .background(colors.card)
            .border(1.dp, colors.hairline.copy(alpha = 0.8f), shape)
            .padding(start = 8.dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .padding(top = 3.dp)
                .width(3.dp)
                .height(20.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(stripe),
        )
        Spacer(Modifier.width(8.dp))
        Box(
            modifier = Modifier
                .padding(top = 2.dp)
                .size(20.dp)
                .clip(CircleShape)
                .border(2.dp, colors.accent, CircleShape),
        )
        Spacer(Modifier.width(8.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = task.title,
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            task.projectName?.takeIf { it.isNotBlank() }?.let { project ->
                Text(
                    text = project,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                    maxLines = 1,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BoardTaskPickerSheet(
    board: BoardDto,
    column: BoardColumnDto,
    db: Db?,
    onDismiss: () -> Unit,
    onPick: (TaskDto) -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by remember { mutableStateOf("") }
    val candidates = remember(db, board, query) {
        db?.boardCandidates(board, query).orEmpty()
    }
    val projects = remember(db) { db?.projects.orEmpty() }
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
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 18.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Add existing task",
                        style = MaterialTheme.typography.titleLarge,
                        color = colors.ink,
                    )
                    Text(
                        text = "Into “${board.name}” → ${column.name}",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                    )
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(40.dp)) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                }
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("Search tasks", color = colors.faint) },
                leadingIcon = { Icon(Icons.Rounded.Search, null, tint = colors.faint) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
            if (candidates.isEmpty()) {
                Text(
                    text = if (query.isBlank()) "No other open tasks to add." else "No matching open tasks.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                    modifier = Modifier.padding(vertical = 20.dp),
                )
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().heightIn(max = 420.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    items(candidates, key = { it.id }) { task ->
                        val project = task.project?.let { projects[it]?.name } ?: "Inbox"
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(16.dp))
                                .background(colors.field)
                                .clickable { onPick(task) }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(32.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(colors.card),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(Icons.Rounded.ViewKanban, null, tint = colors.accent, modifier = Modifier.size(16.dp))
                            }
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = task.title,
                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                    color = colors.ink,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = project,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.faint,
                                    maxLines = 1,
                                )
                            }
                            Icon(Icons.Rounded.Add, null, tint = colors.accent, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BoardColumnPickerSheet(
    title: String,
    columns: List<BoardColumnDto>,
    selectedId: String? = null,
    counts: Map<String, Int> = emptyMap(),
    onDismiss: () -> Unit,
    onPick: (BoardColumnDto) -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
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
                .navigationBarsPadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 18.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = onDismiss, modifier = Modifier.size(40.dp)) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                }
            }
            Spacer(Modifier.height(8.dp))
            LazyColumn(
                modifier = Modifier.fillMaxWidth().heightIn(max = 420.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                items(columns, key = { it.id }) { column ->
                    val active = column.id == selectedId
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .background(if (active) colors.accent.copy(alpha = 0.12f) else colors.field)
                            .clickable { onPick(column) }
                            .padding(horizontal = 14.dp, vertical = 11.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(boardColor(column.color) ?: colors.accent),
                        )
                        Spacer(Modifier.width(10.dp))
                        Text(
                            text = column.name,
                            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                            color = colors.ink,
                            modifier = Modifier.weight(1f),
                        )
                        column.wipLimit?.let { limit ->
                            Text(
                                text = "${counts[column.id] ?: 0}/$limit",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.faint,
                            )
                            Spacer(Modifier.width(8.dp))
                        }
                        if (active) {
                            Icon(Icons.Rounded.Check, "Current column", tint = colors.accent, modifier = Modifier.size(17.dp))
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BoardPickerSheet(
    boards: List<BoardDto>,
    title: String = "Add to board",
    onDismiss: () -> Unit,
    onPick: (BoardDto) -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by remember { mutableStateOf("") }
    val needle = query.trim().lowercase()
    val filtered = remember(boards, needle) {
        boards.filter { !it.archived }
            .filter { needle.isEmpty() || it.name.lowercase().contains(needle) || it.description.lowercase().contains(needle) }
            .sortedBy { it.name.lowercase() }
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
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 18.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge,
                    color = colors.ink,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = onDismiss, modifier = Modifier.size(40.dp)) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                }
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("Search boards", color = colors.faint) },
                leadingIcon = { Icon(Icons.Rounded.Search, null, tint = colors.faint) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
            if (filtered.isEmpty()) {
                Text(
                    text = if (boards.isEmpty()) "No boards yet." else "No matching boards.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.faint,
                    modifier = Modifier.padding(vertical = 20.dp),
                )
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().heightIn(max = 420.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    items(filtered, key = { it.id }) { board ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(16.dp))
                                .background(colors.field)
                                .clickable { onPick(board) }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(32.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(colors.card),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(Icons.Rounded.ViewKanban, null, tint = colors.accent, modifier = Modifier.size(16.dp))
                            }
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = board.name,
                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                    color = colors.ink,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = "${board.columns.size} columns",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.faint,
                                    maxLines = 1,
                                )
                            }
                            Text(
                                text = "Add",
                                style = MaterialTheme.typography.labelMedium,
                                color = colors.accent,
                            )
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BoardColorSheet(
    title: String,
    current: String?,
    onDismiss: () -> Unit,
    onPick: (String?) -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val canonical = current?.trim()?.lowercase()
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
                .navigationBarsPadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 20.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(title, style = MaterialTheme.typography.titleLarge, color = colors.ink, modifier = Modifier.weight(1f))
                IconButton(onClick = onDismiss, modifier = Modifier.size(40.dp)) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                }
            }
            Spacer(Modifier.height(12.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val autoActive = canonical.isNullOrBlank()
                Surface(
                    onClick = { onPick(null) },
                    shape = CircleShape,
                    color = if (autoActive) colors.accent.copy(alpha = 0.16f) else colors.field,
                    border = BorderStroke(1.dp, if (autoActive) colors.accent else colors.hairline),
                    tonalElevation = 0.dp,
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Close, null, tint = colors.faint, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("Automatic", style = MaterialTheme.typography.labelMedium, color = colors.ink)
                    }
                }
                Text(
                    text = boardColorChoices.firstOrNull { it == canonical }?.replaceFirstChar { it.uppercase() } ?: "",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                )
            }
            Spacer(Modifier.height(14.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(9.dp),
            ) {
                boardColorChoices.forEach { token ->
                    val active = canonical == token
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(colors.field)
                            .border(
                                if (active) 2.dp else 1.dp,
                                if (active) colors.ink else colors.hairline,
                                CircleShape,
                            )
                            .clickable { onPick(token) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(18.dp)
                                .clip(CircleShape)
                                .background(boardPalette.getValue(token)),
                        )
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun BoardEditSheet(
    board: BoardDto?,
    db: Db?,
    onDismiss: () -> Unit,
    onSave: (
        name: String,
        description: String,
        filter: JsonElement,
        swimlaneBy: String?,
        cardFields: List<String>,
    ) -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val initialProject = remember(board?.id) { boardFilterProjectId(board?.filter) }
    val initialAll = remember(board?.id) { board == null || boardFilterIsAll(board.filter) }
    val initialCustom = !initialAll && initialProject == null
    var name by remember(board?.id) { mutableStateOf(board?.name.orEmpty()) }
    var description by remember(board?.id) { mutableStateOf(board?.description.orEmpty()) }
    var filterMode by remember(board?.id) {
        mutableStateOf(
            when {
                initialProject != null -> "project"
                initialCustom -> "custom"
                else -> "all"
            },
        )
    }
    var projectId by remember(board?.id) { mutableStateOf(initialProject) }
    var swimlaneBy by remember(board?.id) { mutableStateOf(board?.swimlaneBy) }
    var cardFields by remember(board?.id) {
        mutableStateOf(board?.cardFields ?: listOf("project", "tags", "due", "priority"))
    }
    var showProjectPicker by remember { mutableStateOf(false) }
    val projects = remember(db) { db?.projects?.values?.filter { !it.archived }.orEmpty().sortedBy { it.name.lowercase() } }
    val folders = remember(db) { db?.folders?.values?.toList().orEmpty() }
    val folderMap = remember(folders) { folders.associateBy { it.id } }
    val chosenProject = projects.firstOrNull { it.id == projectId }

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
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 30.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = if (board == null) "New board" else "Edit board",
                        style = MaterialTheme.typography.headlineMedium,
                        color = colors.ink,
                    )
                    Text(
                        text = if (board == null) "Starts with Backlog, Doing and Done." else "Name, filter, swimlanes and card fields.",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                    )
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(40.dp)) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                }
            }
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                placeholder = { Text("Board name", color = colors.faint) },
                singleLine = true,
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = description,
                onValueChange = { description = it },
                placeholder = { Text("Description (optional)", color = colors.faint) },
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(16.dp))
            Text(
                text = "FILTER",
                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.8.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                BoardFilterPill("All tasks", filterMode == "all") { filterMode = "all" }
                BoardFilterPill("Project", filterMode == "project") { filterMode = "project" }
                if (initialCustom) {
                    BoardFilterPill("Custom", filterMode == "custom") { filterMode = "custom" }
                }
            }
            if (filterMode == "project") {
                Spacer(Modifier.height(10.dp))
                Surface(
                    onClick = { showProjectPicker = true },
                    shape = RoundedCornerShape(16.dp),
                    color = colors.field,
                    contentColor = colors.ink,
                    border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.75f)),
                    tonalElevation = 0.dp,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = chosenProject?.let { projectPathLabel(it, folderMap) } ?: "Choose a project",
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (chosenProject == null) colors.faint else colors.ink,
                            modifier = Modifier.weight(1f),
                        )
                        Text("Choose", style = MaterialTheme.typography.labelMedium, color = colors.accent)
                    }
                }
            } else if (filterMode == "custom") {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "The board's existing custom filter is kept as-is.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                )
            }
            Spacer(Modifier.height(16.dp))
            Text(
                text = "SWIMLANES",
                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.8.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
            )
            Spacer(Modifier.height(8.dp))
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                boardSwimlaneChoices.forEach { (value, label) ->
                    BoardFilterPill(label, swimlaneBy == value) { swimlaneBy = value }
                }
            }
            Spacer(Modifier.height(16.dp))
            Text(
                text = "CARD FIELDS",
                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.8.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
            )
            Spacer(Modifier.height(8.dp))
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                boardCardFieldOrder.forEach { field ->
                    val active = field in cardFields
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(if (active) colors.accent.copy(alpha = 0.14f) else colors.card)
                            .border(
                                1.dp,
                                if (active) colors.accent.copy(alpha = 0.6f) else colors.hairline.copy(alpha = 0.85f),
                                CircleShape,
                            )
                            .clickable {
                                cardFields = if (active) cardFields - field else cardFields + field
                            }
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (active) {
                            Icon(
                                Icons.Rounded.Check,
                                contentDescription = null,
                                tint = colors.accent,
                                modifier = Modifier.size(12.dp),
                            )
                            Spacer(Modifier.width(3.dp))
                        }
                        Text(
                            text = boardCardFieldLabel(field),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (active) colors.accent else colors.ink,
                        )
                    }
                }
            }
            if (board == null) {
                Spacer(Modifier.height(14.dp))
                Text(
                    text = "Cards are tasks matching the filter. You can also add tasks from Inbox or other boards directly; they stay on the board as explicit cards even when they do not match the filter.",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.faint,
                )
            }
            Spacer(Modifier.height(20.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                TextButton(onClick = onDismiss, modifier = Modifier.weight(1f)) {
                    Text("Cancel", color = colors.faint)
                }
                Surface(
                    onClick = {
                        val trimmed = name.trim()
                        if (trimmed.isEmpty()) return@Surface
                        val filter = when (filterMode) {
                            "project" -> projectId?.let { projectFilterJson(it) } ?: allTasksFilterJson()
                            "custom" -> board?.filter ?: allTasksFilterJson()
                            else -> allTasksFilterJson()
                        }
                        onSave(
                            trimmed,
                            description.trim(),
                            filter,
                            swimlaneBy,
                            boardCardFieldOrder.filter { it in cardFields },
                        )
                    },
                    enabled = name.isNotBlank() && (filterMode != "project" || projectId != null),
                    shape = CircleShape,
                    color = colors.accent,
                    contentColor = colors.onAccent,
                    tonalElevation = 0.dp,
                    modifier = Modifier.weight(1.3f).height(50.dp),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text("Save", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }
    }
    if (showProjectPicker) {
        ProjectPickerSheet(
            title = "Filter by project",
            projects = projects,
            folders = folders,
            selectedId = projectId,
            showClear = false,
            onDismiss = { showProjectPicker = false },
            onPick = {
                projectId = it
                showProjectPicker = false
            },
        )
    }
}

@Composable
private fun BoardFilterPill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = flow
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) colors.accent else colors.card)
            .border(
                1.dp,
                if (selected) Color.Transparent else colors.hairline.copy(alpha = 0.85f),
                CircleShape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            color = if (selected) colors.onAccent else colors.ink,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun BoardColumnEditSheet(
    column: BoardColumnDto?,
    onDismiss: () -> Unit,
    onSave: (BoardColumnDto) -> Unit,
) {
    val colors = flow
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var name by remember(column?.id) { mutableStateOf(column?.name.orEmpty()) }
    var wipLimit by remember(column?.id) { mutableStateOf(column?.wipLimit?.toString().orEmpty()) }
    var wipPolicy by remember(column?.id) { mutableStateOf(column?.wipPolicy ?: "block") }
    var color by remember(column?.id) {
        mutableStateOf(column?.color?.trim()?.lowercase()?.takeIf { it.isNotBlank() })
    }
    var description by remember(column?.id) { mutableStateOf(column?.description.orEmpty()) }
    val wipValid = wipLimit.isBlank() || (wipLimit.toIntOrNull()?.let { it > 0 } == true)
    val canSave = name.isNotBlank() && wipValid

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
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 30.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = if (column == null) "New column" else "Edit column",
                        style = MaterialTheme.typography.headlineMedium,
                        color = colors.ink,
                    )
                    Text(
                        text = "Name, WIP limit, policy, colour and description.",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.faint,
                    )
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(40.dp)) {
                    Icon(Icons.Rounded.Close, "Close", tint = colors.ink, modifier = Modifier.size(20.dp))
                }
            }
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                placeholder = { Text("Column name", color = colors.faint) },
                singleLine = true,
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = wipLimit,
                    onValueChange = { value ->
                        if (value.all { it.isDigit() }) wipLimit = value
                    },
                    placeholder = { Text("Unlimited", color = colors.faint) },
                    label = { Text("WIP limit", color = colors.faint) },
                    singleLine = true,
                    isError = !wipValid,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = androidx.compose.ui.text.input.KeyboardType.Number,
                        imeAction = ImeAction.Next,
                    ),
                    shape = FlowFieldShape,
                    modifier = Modifier.weight(1f),
                )
            }
            Spacer(Modifier.height(12.dp))
            Text(
                text = "WHEN FULL",
                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.8.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                BoardFilterPill("Block", wipPolicy == "block") { wipPolicy = "block" }
                BoardFilterPill("Warn", wipPolicy == "warn") { wipPolicy = "warn" }
            }
            Spacer(Modifier.height(16.dp))
            Text(
                text = "COLOUR",
                style = MaterialTheme.typography.labelSmall.copy(letterSpacing = 0.8.sp),
                fontWeight = FontWeight.Bold,
                color = colors.faint,
            )
            Spacer(Modifier.height(8.dp))
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val auto = color == null
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (auto) colors.accent.copy(alpha = 0.14f) else colors.field)
                        .border(
                            1.dp,
                            if (auto) colors.accent else colors.hairline.copy(alpha = 0.85f),
                            CircleShape,
                        )
                        .clickable { color = null }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Rounded.Close, null, tint = colors.faint, modifier = Modifier.size(12.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Automatic", style = MaterialTheme.typography.labelSmall, color = colors.ink)
                }
                boardColorChoices.forEach { token ->
                    val active = color == token
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(CircleShape)
                            .background(colors.card)
                            .border(
                                if (active) 2.dp else 1.dp,
                                if (active) colors.ink else colors.hairline,
                                CircleShape,
                            )
                            .clickable { color = token },
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(17.dp)
                                .clip(CircleShape)
                                .background(boardPalette.getValue(token)),
                        )
                    }
                }
            }
            Spacer(Modifier.height(14.dp))
            OutlinedTextField(
                value = description,
                onValueChange = { description = it },
                placeholder = { Text("Description (optional)", color = colors.faint) },
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(20.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                TextButton(onClick = onDismiss, modifier = Modifier.weight(1f)) {
                    Text("Cancel", color = colors.faint)
                }
                Surface(
                    onClick = {
                        val limit = wipLimit.toIntOrNull()?.takeIf { it > 0 }
                        onSave(
                            BoardColumnDto(
                                id = column?.id ?: Ulid.next(),
                                name = name.trim(),
                                kind = column?.kind ?: "normal",
                                wipLimit = limit,
                                wipPolicy = wipPolicy,
                                color = color,
                                description = description.trim(),
                            ),
                        )
                    },
                    enabled = canSave,
                    shape = CircleShape,
                    color = colors.accent,
                    contentColor = colors.onAccent,
                    tonalElevation = 0.dp,
                    modifier = Modifier.weight(1.3f).height(50.dp),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(if (column == null) "Add column" else "Save", style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }
    }
}
