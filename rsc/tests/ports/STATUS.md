# Real-program ports: status

Worker P's ports (docs/rsc-m6-plan.md, M6): small idiomatic programs, written
the way a Rust programmer would write them, each checked under rustc first
and then under rsc. `run.sh [NAME...]` runs them (the harness's 32-bit
oracle against rsc-host + the cross tcc, under qemu-arm) and diffs the two.

Columns:
- **rustc**: ok = compiles with `rustc --edition 2021` and its output is
  deterministic (the oracle in run.sh).
- **rsc (plan)**: the plan head named at the bottom.
- **rsc (preview)**: the plan head with the unmerged worker branches
  (rsc6/std, rsc6/sema, rsc6/codegen) merged on top, in a scratch
  worktree; advisory only, it shows which gaps are already fixed in flight.
- **wa**: with the gaps worked around (a scratch copy), does the rest of
  the program match rustc? That's how deeper bugs are found behind the
  first rejects.

| Program | Lines | Kind | rustc | rsc (plan) | rsc (preview) | wa | Gaps |
|---|---|---|---|---|---|---|---|
| wc | 83 | text tool, stdin, args | ok | reject | reject | ok | S37, P8 |
| wordfreq | 64 | text tool, HashMap, sort_by | ok | reject | reject | ok | S37, P9 |
| aoc_maze | 186 | AoC grid BFS, HashMap/HashSet, derive(Hash, Ord) | ok | reject | reject | ok | S37, P1, P2, P5, P6, P7 |
| linked_list | 220 | Box list, iterators, Drop, FromIterator | ok | reject | reject | ok | S37, P3, R1 |
| stack_vm | 254 | assembler + VM, enum ops, Result and `?` | ok | reject | reject | ok | S37, P4 |

## Gaps

Status: **open** (reported, not fixed), **flight** (fixed on a worker
branch, not yet in the plan head), **fixed** (in the plan head).

| Id | Area | Gap | Repro (rustc accepts) | Status |
|---|---|---|---|---|
| S37 | std (L 3.7.1) | str::chars, lines, split, split_whitespace, trim_matches, bytes … | `"a b".split(' ').count()` | flight (rsc6/std 1ce0b21, 46e0e1d) |
| R1 | std/sema (L 3.7.4) | `a..=b` as a value | `(1..=6u64).map(\|x\| x * x).sum::<u64>()` | open (planned) |
| P1 | sema | `impl Trait` in return position | `fn evens(n: u32) -> impl Iterator<Item = u32> { (0..n).filter(\|x\| x % 2 == 0) }` | open |
| P2 | std | `collections::VecDeque` | `let mut q = VecDeque::new(); q.push_back(1); q.pop_front()` | open |
| P3 | std | `Option::as_deref`, `as_deref_mut` | `Some(Box::new(3)).as_deref()` | open |
| P4 | std | `char::from_u32` | `char::from_u32(65)` | open |
| P5 | std | the u8 ASCII methods (`is_ascii_digit` …) | `b'7'.is_ascii_digit()` | open |
| P6 | std | `std::iter::once` (and `repeat`, `empty`) | `std::iter::once(5).count()` | open |
| P7 | std | `join` and `concat` on slices of strings | `vec!["a".to_string()].join("-")`, `["x", "y"].concat()` | open |
| P8 | std | `str::matches`, `str::split_inclusive` | `"a,b".matches(',').count()` | open |
| P9 | std | `Ordering::then_with` (`then` is there) | `1.cmp(&1).then_with(\|\| 2.cmp(&1))` | open |

Plan head: c281289.
