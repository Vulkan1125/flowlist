package dev.flowlist.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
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

    Column(modifier = modifier.fillMaxSize()) {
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
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            view.columns.forEach { columnView ->
                val column = columnView.column
                val columnColor = boardColor(column.color) ?: colors.accent
                Column(
                    modifier = Modifier
                        .width(280.dp)
                        .fillMaxHeight()
                        .padding(bottom = 6.dp)
                        .clip(RoundedCornerShape(22.dp))
                        .background(colors.field)
                        .border(1.dp, colors.hairline.copy(alpha = 0.7f), RoundedCornerShape(22.dp)),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(columnColor.copy(alpha = 0.06f)),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(start = 12.dp, end = 4.dp, top = 8.dp, bottom = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .width(4.dp)
                                    .height(18.dp)
                                    .clip(RoundedCornerShape(2.dp))
                                    .background(columnColor),
                            )
                            Spacer(Modifier.width(8.dp))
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
                            ColumnHeaderMenu(
                                column = column,
                                canRemove = view.columns.size > 1,
                                onAddCard = { quickAddColumn = column },
                                onAddExisting = { addExistingColumn = column },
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
                    LazyColumn(
                        modifier = Modifier.fillMaxWidth().weight(1f),
                        contentPadding = PaddingValues(top = 8.dp, bottom = 96.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(columnView.cards, key = { it.task.id }) { card ->
                            BoardCard(
                                card = card,
                                column = column,
                                onClick = { onOpenTask(card.task) },
                                onToggle = { onToggleTask(card.task) },
                                onMove = { moveCard = card.task },
                                onColor = { colorCard = card.task },
                                onRemove = {
                                    scope.launch {
                                        repository.removeCardFromBoard(board, card.task)
                                    }
                                },
                            )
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

    if (showEdit) {
        BoardEditSheet(
            board = board,
            db = db,
            onDismiss = { showEdit = false },
            onSave = { name, description, filter ->
                showEdit = false
                scope.launch { repository.updateBoard(board, name, description, filter) }
            },
        )
    }
    if (addColumnOpen) {
        BoardColumnPromptDialog(
            title = "New column",
            initial = "",
            onDismiss = { addColumnOpen = false },
            onSave = { name ->
                addColumnOpen = false
                scope.launch { repository.addBoardColumn(board.id, name) }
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
    column: BoardColumnDto,
    canRemove: Boolean,
    onAddCard: () -> Unit,
    onAddExisting: () -> Unit,
    onRemove: () -> Unit,
) {
    val colors = flow
    var menu by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { menu = true }, modifier = Modifier.size(32.dp)) {
            Icon(
                Icons.Rounded.MoreVert,
                contentDescription = "Column actions",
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
            DropdownMenuItem(
                text = { Text("Add card") },
                onClick = { menu = false; onAddCard() },
            )
            DropdownMenuItem(
                text = { Text("Add existing task") },
                onClick = { menu = false; onAddExisting() },
            )
            if (canRemove) {
                DropdownMenuItem(
                    text = { Text("Remove column", color = colors.danger) },
                    onClick = { menu = false; onRemove() },
                )
            }
        }
    }
}

@Composable
private fun BoardCard(
    card: BoardCardView,
    column: BoardColumnDto,
    onClick: () -> Unit,
    onToggle: () -> Unit,
    onMove: () -> Unit,
    onColor: () -> Unit,
    onRemove: () -> Unit,
) {
    val colors = flow
    val task = card.task
    val custom = boardColor(card.placement?.color)
    val stripe = custom ?: when (task.priority) {
        "high" -> colors.danger
        "medium" -> colors.warning
        "low" -> LowPriorityBlue
        else -> colors.accent.copy(alpha = 0.35f)
    }
    val shape = RoundedCornerShape(16.dp)
    var menu by remember { mutableStateOf(false) }
    val meta = buildList {
        task.projectName?.takeIf { it.isNotBlank() }?.let { add(it) }
        task.due?.let { add(it.label()) }
        task.planned?.let { add("Plan ${it.label()}") }
        if (task.tags.isNotEmpty()) add(task.tags.take(2).joinToString(" ") { "#$it" })
    }.joinToString("  ·  ")
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp)
            .clip(shape)
            .background(if (custom != null) custom.copy(alpha = 0.10f) else colors.card)
            .border(
                1.dp,
                custom?.copy(alpha = 0.4f) ?: colors.hairline.copy(alpha = 0.7f),
                shape,
            )
            .clickable(onClick = onClick)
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BoardEditSheet(
    board: BoardDto?,
    db: Db?,
    onDismiss: () -> Unit,
    onSave: (name: String, description: String, filter: JsonElement) -> Unit,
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
                        text = if (board == null) "Starts with Backlog, Doing and Done." else "Name, description and task filter.",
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
                        onSave(trimmed, description.trim(), filter)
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

@Composable
private fun BoardColumnPromptDialog(
    title: String,
    initial: String,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
) {
    val colors = flow
    var value by remember(initial) { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(
                value = value,
                onValueChange = { value = it },
                placeholder = { Text("Column name", color = colors.faint) },
                singleLine = true,
                shape = FlowFieldShape,
                modifier = Modifier.fillMaxWidth(),
            )
        },
        confirmButton = {
            TextButton(onClick = { onSave(value.trim()) }, enabled = value.isNotBlank()) {
                Text("Add", color = colors.accent)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = colors.faint) }
        },
        containerColor = colors.sheet,
    )
}
