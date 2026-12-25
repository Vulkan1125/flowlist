package dev.flowlist.android.data

import dev.flowlist.android.ui.boardMatchesFilter

data class BoardCardView(
    val task: TaskView,
    val placement: CardPlacementDto?,
)

data class BoardColumnView(
    val column: BoardColumnDto,
    val cards: List<BoardCardView>,
    val count: Int,
    val overWip: Boolean,
)

data class BoardView(
    val board: BoardDto,
    val columns: List<BoardColumnView>,
)

/** Mirrors the Rust core's board query: filter matches plus manual cards. */
fun boardView(db: Db, board: BoardDto): BoardView {
    val views = db.taskViews(includeCompleted = true, includeTrashed = true).associateBy { it.id }
    val doneIds = board.columns.filter { it.kind == "done" }.map { it.id }.toSet()
    val buckets = board.columns.associate { it.id to mutableListOf<BoardCardView>() }
    val firstId = board.columns.firstOrNull()?.id ?: return BoardView(board, emptyList())
    for (task in db.tasks.values.sortedBy { it.id }) {
        if (task.trashedAt != null) continue
        val view = views[task.id] ?: continue
        val placement = board.placements[task.id]
        if (placement != null) {
            if (placement.column !in buckets) continue
            if (placement.column in doneIds) {
                buckets.getValue(placement.column).add(BoardCardView(view, placement))
            } else {
                if (task.completed) continue
                if (!placement.manual && !boardMatchesFilter(db, view, board.filter)) continue
                buckets.getValue(placement.column).add(BoardCardView(view, placement))
            }
        } else {
            if (task.completed) continue
            if (!boardMatchesFilter(db, view, board.filter)) continue
            buckets.getValue(firstId).add(BoardCardView(view, null))
        }
    }
    val columns = board.columns.map { column ->
        val cards = buckets.getValue(column.id).sortedWith { left, right ->
            val lp = left.placement
            val rp = right.placement
            when {
                lp != null && rp != null -> lp.rank.compareTo(rp.rank).let {
                    if (it != 0) it else left.task.id.compareTo(right.task.id)
                }
                lp != null -> -1
                rp != null -> 1
                else -> left.task.id.compareTo(right.task.id)
            }
        }
        BoardColumnView(
            column = column,
            cards = cards,
            count = cards.size,
            overWip = column.wipLimit?.let { cards.size > it } == true,
        )
    }
    return BoardView(board, columns)
}

fun Db.boardsContainingTask(taskId: String): List<BoardDto> =
    boards.values
        .filter { board ->
            val placement = board.placements[taskId]
            if (placement != null) {
                val done = board.columns.firstOrNull { it.id == placement.column }?.kind == "done"
                done || placement.manual || boardMatchesFilter(this, taskViews(includeCompleted = true, includeTrashed = true).firstOrNull { it.id == taskId } ?: return@filter false, board.filter)
            } else {
                val view = taskViews(includeCompleted = true, includeTrashed = true).firstOrNull { it.id == taskId } ?: return@filter false
                !view.completed && boardMatchesFilter(this, view, board.filter)
            }
        }
        .sortedBy { it.name.lowercase() }

fun Db.boardCandidates(board: BoardDto, query: String): List<TaskDto> {
    val onBoard = boardView(this, board).columns.flatMap { column -> column.cards.map { it.task.id } }.toSet()
    val terms = query.trim().lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
    return tasks.values
        .asSequence()
        .filter { it.trashedAt == null && !it.completed && it.id !in onBoard }
        .filter { task ->
            if (terms.isEmpty()) return@filter true
            val title = task.title.lowercase()
            val project = task.project?.let { projects[it]?.name?.lowercase() }.orEmpty()
            val tags = task.tags.mapNotNull { tags[it]?.name?.lowercase() }
            val id = task.id.lowercase()
            terms.all { term ->
                title.contains(term) || project.contains(term) || id.contains(term) ||
                    tags.any { it.contains(term) }
            }
        }
        .sortedBy { it.title.lowercase() }
        .take(24)
        .toList()
}

fun Db.taskViewFor(taskId: String): TaskView? =
    taskViews(includeCompleted = true, includeTrashed = true).firstOrNull { it.id == taskId }
