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
`list`, grouped `list`, `forecast`, `flagged`, `today`, `changed`, search and
`stats`. Each measurement is a wall-clock subprocess run, so it includes
process start-up — the cost a CLI user actually pays.

The GUI renders the same `query::view` groups in-process, so these figures are
a useful upper bound for its domain work.

## Results

Machine: Mac mini (Apple M4, 16 GB), macOS 27.2.1, release build,
`lto = "thin"`, single run per cell. Treat them as indicative, not a benchmark
suite.

### CLI, milliseconds per command

| Library | Import | `list` | grouped `list` | Forecast | Flagged | Today | Changed | Search | Stats |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 tasks | 195 | 62 | 36 | 28 | 23 | 24 | 35 | 38 | 22 |
| 10,000 tasks | 307 | 314 | 310 | 248 | 164 | 174 | 316 | 182 | 155 |
| 30,000 tasks | 718 | 983 | 931 | 643 | 485 | 509 | 1064 | 743 | 566 |

The 10,000-task library has 500 projects in 20 folders and 8 tags.

Reading (`list`, `forecast`, `flagged`, `today`, `changed`, `search`, `stats`)
scales roughly linearly. Import is dominated by parsing and validation, and
grows more slowly because the seed spends proportionally more time on container
creation at small sizes. The CLI JSON renderer builds one reverse dependency
index per result set instead of rescanning every task for each row, sort
comparators use cached keys, project grouping builds one bucket map, and the
group context uses a single container pass. The desktop app caches the current
view query and sidebar counts against the store revision, and tag sidebar order
computes all effective usage counts in one pass.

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
