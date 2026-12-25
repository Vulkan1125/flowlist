//! Board queries: filter membership, per-column ordering and WIP counts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

use crate::db::Db;
use crate::error::Result;
use crate::ids::{BoardId, ColumnId, TaskId};
use crate::model::{Board, BoardColumn, BoardColumnKind, CardPlacement};
use crate::query::perspective;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoardCard {
    pub task: TaskId,
    /// `None` means the card appears in the first column by default because
    /// it matches the board filter and has no explicit placement yet.
    pub placement: Option<CardPlacement>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoardColumnView {
    pub column: BoardColumn,
    pub cards: Vec<BoardCard>,
    pub count: usize,
    pub over_wip: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoardView {
    pub board: BoardId,
    pub name: String,
    pub columns: Vec<BoardColumnView>,
}

/// The ordered cards for every column of a board.
pub fn board_view(db: &Db, board: &Board, at: DateTime<Utc>) -> BoardView {
    let mut buckets: BTreeMap<ColumnId, Vec<BoardCard>> = board
        .columns
        .iter()
        .map(|column| (column.id.clone(), Vec::new()))
        .collect();
    let done_ids: HashSet<ColumnId> = board
        .columns
        .iter()
        .filter(|column| column.kind == BoardColumnKind::Done)
        .map(|column| column.id.clone())
        .collect();
    let Some(first_id) = board.columns.first().map(|column| column.id.clone()) else {
        return BoardView {
            board: board.id.clone(),
            name: board.name.clone(),
            columns: Vec::new(),
        };
    };

    for task in db.tasks.values() {
        if task.is_trashed() {
            continue;
        }
        let placement = board.placements.get(&task.id);
        if let Some(placement) = placement {
            if !buckets.contains_key(&placement.column) {
                continue;
            }
            if done_ids.contains(&placement.column) {
                // Done cards stay on the board even when completing them
                // changed a status-based filter.
                buckets
                    .entry(placement.column.clone())
                    .or_default()
                    .push(BoardCard {
                        task: task.id.clone(),
                        placement: Some(placement.clone()),
                    });
            } else {
                if task.completed {
                    continue;
                }
                if !placement.manual && !perspective::matches(db, task, &board.filter, at) {
                    // Keep a filter-matched placement dormant while the task
                    // is outside the board filter; explicitly added cards stay.
                    continue;
                }
                buckets
                    .entry(placement.column.clone())
                    .or_default()
                    .push(BoardCard {
                        task: task.id.clone(),
                        placement: Some(placement.clone()),
                    });
            }
        } else {
            if task.completed {
                continue;
            }
            if !perspective::matches(db, task, &board.filter, at) {
                continue;
            }
            buckets
                .entry(first_id.clone())
                .or_default()
                .push(BoardCard {
                    task: task.id.clone(),
                    placement: None,
                });
        }
    }

    let mut columns = Vec::with_capacity(board.columns.len());
    for column in &board.columns {
        let mut cards = buckets.remove(&column.id).unwrap_or_default();
        cards.sort_by(|left, right| match (&left.placement, &right.placement) {
            (Some(a), Some(b)) => a
                .rank
                .total_cmp(&b.rank)
                .then_with(|| left.task.cmp(&right.task)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => left.task.cmp(&right.task),
        });
        let count = cards.len();
        let over_wip = column.wip_limit.is_some_and(|limit| count > limit as usize);
        columns.push(BoardColumnView {
            column: column.clone(),
            cards,
            count,
            over_wip,
        });
    }
    BoardView {
        board: board.id.clone(),
        name: board.name.clone(),
        columns,
    }
}

pub fn board_view_for(db: &Db, board_id: &BoardId, at: DateTime<Utc>) -> Result<BoardView> {
    let board = db.board(board_id)?;
    Ok(board_view(db, board, at))
}
