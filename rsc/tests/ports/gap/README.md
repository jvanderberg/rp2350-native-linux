# Gap acceptance tests

One run-pass test per top open std gap at plan 61fafed (ranked in
../STATUS.md), for L to take as its acceptance test. Each is std only,
uses only its own gap's API beyond what 61fafed has, and is blessed from
the harness oracle (`harness/run.sh run-pass --bless`, 32-bit).

| Test | Gap | Ports blocked | Covers |
|---|---|---|---|
| real_gap_G38 | G38 (P7) | 12 | `[S].join(&str)`, `[S].concat()` for S: Borrow<str> (String, &str, arrays, slices, empty); `[V].concat()`, `.join(&T)`, `.join(&[T])` for slices of slices |
| real_gap_G60 | G60 (P23) | 5 | `chunks`, `windows`, `chunks_exact` + `remainder`, `rchunks`, `chunks_mut`, `.len()` and `.rev()` on chunks; empty and size >= len |
| real_gap_G39 | G39 (P3) | 4 | `as_deref`/`as_deref_mut` on Option<String>, Option<Box<T>>, Option<Vec<T>>, Result<String, E>, Result<Vec<T>, E> |
| real_gap_G37 | G37 (P5) | 4 | the u8 `is_ascii_*` family over all 256 values (checked against char's), `to_ascii_upper/lowercase`, `eq_ignore_ascii_case`, `make_ascii_*`; the `[u8]` forms `is_ascii`, `eq_ignore_ascii_case`, `to_ascii_lowercase`, `make_ascii_uppercase` |

They fail at 61fafed, so they live here, not in tests/run-pass. To use one,
copy NAME.rs, NAME.stdout and NAME.outcome into tests/run-pass. G37's last
section (the `[u8]` slice methods) can be split off if L ships those later.

## At ddfacfec

All four still fail, on what is left of each gap:
- G38: string join/concat and `Vec<Vec<T>>::concat` pass; `[V].join(&T)`,
  `[V].join(&[T])`, `[[T; N]; M]::concat` and `Vec<Vec<char>>::join` don't.
- G39: Option's as_deref/as_deref_mut pass; `Result::as_deref` and
  `as_deref_mut` don't.
- G37: most u8 classifiers pass; `is_ascii_graphic`, `is_ascii_control`,
  `make_ascii_uppercase/lowercase` on u8, and the `[u8]` forms don't.
- G60: not started (chunks, windows, ...).
