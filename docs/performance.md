# Performance check

Flowlist keeps the whole library in memory and renders query results through
one shared query engine. The numbers below show that the domain layer stays
comfortable at ten thousand tasks and degrades linearly after that.

## Rerun it

```sh
cargo build --release
scripts/perf-check.sh              # 10,000 tasks
scripts/perf-check.sh 30000        # any size
KEEP=1 scripts/perf-check.sh       # keep the generated library
```

`scripts/perf-check.sh` writes a TaskPaper seed with projects, folders, tags,
due dates relative to today, flags and estimates, imports it, then times
`list`, grouped `list`, `forecast`, `flagged`, `today`, `changed`, search,
`stats`, `summary`, `next`, a table with the urgency column and `tags`. Each
measurement is a wall-clock subprocess run, so it includes process start-up —
the cost a CLI user actually pays.

The GUI renders the same `query::view` groups in-process, so these figures are
a useful upper bound for its domain work.

## Results

Machine: Mac mini (Apple M4, 16 GB), macOS 27.2.1, release build,
`lto = "thin"`, single run per cell. Treat them as indicative, not a benchmark
suite.

### CLI, milliseconds per command

| Library | Import | `list` | grouped `list` | Forecast | Flagged | Today | Changed | Search | Stats | Summary | Next | Urgency table | Tags |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 tasks | 113 | 35 | 33 | 26 | 22 | 22 | 33 | 33 | 21 | 21 | 37 | 23 | 20 |
| 10,000 tasks | 223 | 302 | 284 | 205 | 159 | 166 | 283 | 288 | 154 | 153 | 369 | 180 | 141 |
| 30,000 tasks | 462 | 896 | 901 | 596 | 463 | 482 | 842 | 866 | 528 | 451 | 1201 | 538 | 411 |

The 10,000-task library has 500 projects in 20 folders and 8 tags.

Reading (`list`, `forecast`, `flagged`, `today`, `changed`, `search`, `stats`)
scales roughly linearly. Import is dominated by parsing and validation, and
grows more slowly because the seed spends proportionally more time on container
creation at small sizes. The CLI JSON renderer builds one reverse dependency
index per result set instead of rescanning every task for each row, sort
comparators use cached keys, project grouping builds one bucket map, and the
group context uses a single container pass. Urgency scoring in summary reports,
urgency sorting, urgency table columns and board card rendering now shares one
reverse-dependency map instead of scanning every task per row; board JSON no
longer runs the board query twice; tag lists compute all usage counts in one
pass; `timesheet` buckets weeks once and UDA usage counts tasks once. The
desktop app caches the current view query and sidebar counts against the store
revision, and tag sidebar order computes all effective usage counts in one
pass.

### Android app

The Android data layer follows the same patterns: tag usage counts and tag-list
sorting are computed in one pass, manual library ordering builds parent/project
indexes once instead of scanning every task per node, single-task board and tag
lookups avoid rebuilding every task view, and search/query helpers use
effective project/date/tag indexes. The JVM parity suites cover these rules at
small scale; the emulator smoke check covers rendering and navigation on a real
debug build.

### Desktop app

| Library | Window visible | Resident memory |
| --- | ---: | ---: |
| 7 tasks | 0.55 s | 130 MB |
| 10,000 tasks | 0.7–1.0 s | 259 MB |

“Window visible” is measured from process spawn until the accessibility API
reports the Flowlist window, which is a conservative proxy for first paint.
Memory is resident size after the window settles; most of it is GPUI's renderer
and font rasterisation rather than the task data.

## What this means

- A 10,000-task library opens in about a second and answers a perspective in
  under 200 ms including process start-up.
- 30,000 tasks still feel usable for reading, but each command is noticeably
  slower; the linear cost is the whole-library in-memory model.
- The GUI keeps one store in memory and reloads only when another process
  changes the library. Renders within the same minute reuse cached view groups
  and sidebar counts; typing in the list still rescans matches for relevance,
  and very large views continue to replace their contents in place rather than
  using a windowed list. If libraries grow much beyond this, the next step is
  indexing search and virtualising the row list rather than changing storage.
