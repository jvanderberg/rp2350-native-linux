# Real-program ports: status

Worker P's ports (docs/rsc-m6-plan.md, M6): small idiomatic programs, written
the way a Rust programmer would write them, each checked under rustc first
and then under rsc. `run.sh [NAME...]` runs them (the harness's 32-bit
oracle against rsc-host + the cross tcc) and diffs the two. It runs them
the way harness/run.sh does: natively under armrun by default,
`RSC_RUNNER=docker` for qemu-arm in the container; `JOBS=N` caps the
parallelism.

Columns:
- **rustc**: ok = compiles with `rustc --edition 2021` and its output is
  deterministic (the oracle in run.sh).
- **rsc (plan)**: the plan head named at the bottom.
- **rsc (preview)**: the plan head with the unmerged worker branches
  (rsc6/std, rsc6/sema, rsc6/codegen) merged on top, in a scratch
  worktree; advisory only, it shows which gaps are already fixed in flight.
  The preview's SHAs are in the summary below; `RSC_TREE=DIR RSRT=LIB
  run.sh` runs against one.
- **wa**: with the gaps worked around (a scratch copy), does the rest of
  the program match rustc? That's how deeper bugs are found behind the
  first rejects. The copies are in wa/ (`PORTS_DIR=tests/ports/wa
  tests/ports/run.sh NAME`); each one's header names the gaps it works
  around.

## Summary (plan head f22f947e)

- At f22f947e (2026-12-01): **29 of 30 pass as written**, up from 28.
  New: hexdump. P52 (Cow, G144) is fixed by f22f947e and P54 (byte-string
  patterns, G146) is fixed too; it was first seen passing here, since the
  wa copy had worked around it. real_hexdump replaces real_wa_hexdump,
  blessed from the oracle, and wa/hexdump.rs is gone. No new failures, no
  wrong output.
- **event_sim is by design** (128-bit, out of scope; decided 2026-12-01):
  i128/u128 are excluded for now (G142 excluded), and u128 (P49) is the
  only thing it fails on. Its wa copy (real_wa_event_sim) stays, so the
  rest of the program is still checked. So no port is rejected by an open
  gap.

- At f9915bc1 (2026-12-01): still **28 of 30 pass as written** (no new
  failures, no wrong output). P48 (Duration, G141) is fixed: event_sim's
  wa copy uses std's Duration again, and its Debug (`{:>8.1?}`, `{:.1?}`)
  matches the oracle. The real_wa_event_sim output changed only where the
  old stand-in's simplified Debug printed differently, and the u128
  count_ones line now prints rustc's 128 (`u64::MAX.count_ones() * 2`).
  event_sim is rejected by u128 alone (P49, G142 deferred), which also
  removes `as_nanos`/`as_millis` (they return u128); the wa copy spells
  them through `as_secs` and `subsec_*`. hexdump: P52 (Cow, G144), P54
  (G146).

- At 0e5b5990 (2026-11-30): **28 of 30 pass as written**, up from 26 at
  630d2355. New: csv_sum (P14, G157's error.rs) and fmt_report (P45,
  L-consts); real_csv_sum and real_fmt_report replace their wa copies,
  blessed from the oracle. Each differs from its wa output only where the
  workaround changed what it computes: csv_sum's max `99.99` (wa:
  `99.99000000000001`, its own parse), fmt_report's `EAST` (wa: `east`,
  no to_uppercase). Also fixed: P51 (div_ceil) and P53 (read_exact): the
  event_sim and hexdump wa copies drop those workarounds (same output).
  Still rejected: event_sim (P48 Duration G141, P49 u128 G142, P50 scan
  G138) and hexdump (P52 Cow G144, P54 byte-string patterns G146). No new
  failures, no wrong output.

### At 630d2355

- At 630d2355 (2026-11-30): **26 of 30 pass as written**, up from 25 at
  d4cd7ebe. New: sort_uniq (G65's Unicode case mapping), so real_sort_uniq
  replaces its wa copy (blessed from the oracle; its output matches the
  old wa copy byte for byte). P55 (G147, `f.pad` from a Debug impl) is
  fixed: its repro matches the oracle. Still rejected, each by gaps that
  already have items: csv_sum (P14: G157 error.rs), fmt_report (P45:
  L-consts), event_sim (P48 G141, P49 G142, P50 G138, P51 G143) and
  hexdump (P52 G144, P53 G145, P54 G146). No new failures, no wrong
  output. All 4 real_wa_ copies and the 26 real_ tests are in the gate's
  run-pass.

### At d4cd7ebe (batch 9b)

- Ports 28–30 (sudoku, event_sim, hexdump; approved 2026-11-30), written
  as a Rust programmer would, then checked at d4cd7ebe: sudoku passes as
  written (real_sudoku); event_sim and hexdump are rejected (P48–P54) and
  run as real_wa_ copies. event_sim's wa copy found the **first wrong
  output** in the ports: P55, `f.pad` in a user Debug impl. 30 programs,
  6,991 lines; 25 of 30 pass as written.
- 27 programs, 6,310 lines (60–440 each). All 27 compile under rustc with
  deterministic output. Run natively (armrun) since 61035421.
- **"A simple program just works", as written: 24 of 27 at d4cd7ebe**,
  up from 20 at 72919300, 12 at b52272e4, 10 at ddfacfec, 1 at 61fafed
  and 0 at c281289. New: aoc_bits (G68), aoc_crates (G63, G71),
  huffman (G96, G97), json (G69).
- Still rejected: csv_sum (`std::error::Error`, `Box<dyn Error>` and `?`
  into it: G134–G137), sort_uniq (G65, Unicode case) and fmt_report
  (G65, plus `std::f64::consts`, which needs S's G14).
- Run-pass: `real_NAME` for those 24, `real_wa_NAME` for the other 3
  (their gaps worked around); all 27 (and L's 4 real_gap_ tests) pass
  under the default and `--regalloc=off`. Each swapped test was blessed
  from the oracle. aoc_bits, aoc_crates and huffman match their old wa
  output byte for byte. json differs only where its wa copy's
  workarounds changed what it computes: the original prints the tag
  "été" (wa: "?t?"), a load of 0.75 (wa: 0.7500000000000001) and the
  round trip `Ok(true)` (wa: `Ok(false)`).
- No wrong output yet: every failure is a reject.

| Program | Lines | Kind | rustc | rsc c281289 | rsc 61fafed | rsc ddfacfec | rsc b52272e4 | rsc 72919300 | rsc d4cd7ebe | rsc 630d2355 | rsc 0e5b5990 | rsc (preview) | test (0e5b5990) | Gaps hit | Open at 0e5b5990 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| wc | 83 | text tool, stdin, args | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_wc | S37, P8 | — |
| wordfreq | 64 | text tool, HashMap, sort_by | ok | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_wordfreq | S37, P9 | — |
| aoc_maze | 186 | AoC grid BFS, HashMap/HashSet, derive(Hash, Ord) | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_aoc_maze | S37, P1, P2, P5, P6, P7 | — |
| linked_list | 220 | Box list, iterators, Drop, FromIterator | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_linked_list | S37, P3, R1 | — |
| stack_vm | 254 | assembler + VM, enum ops, Result and `?` | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_stack_vm | S37, P4 | — |
| grep_lite | 255 | grep with a tiny regex engine, flags, fs + stdin, exit codes | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_grep_lite | S37, R1, P20 | — |
| csv_sum | 183 | CSV with quotes, column stats, group-by, Box<dyn Error> | ok | reject | reject | reject | reject | reject | reject | reject | **ok** | reject | real_csv_sum | S37, P12, P13, P14, P20, P21 | — |
| ini_parse | 242 | INI parser, typed values, interpolation, Display | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_ini_parse | S37, P7, P11, P12, P17, P18, P19, P20 | — |
| calc | 310 | calculator REPL: tokenizer, recursive descent, Box'd AST | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_calc | S37, P5, P7, P10, P12, P15, P16 | — |
| life | 289 | port of extras/games/life.c: scripted keys, diff redraw, slice patterns on args | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_life | S37, P7, P22, P23 | — |
| bst | 240 | BST map with Option<Box>, remove with successor, stack iterator, range | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_bst | S37, P1, P3, P26 | — |
| rc_graph | 246 | Rc<RefCell> dependency graph, Weak back edges, topo sort, cycle detection, Rc/Weak counts | ok | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_rc_graph | S37, P7, P24 | — |
| heap_dijkstra | 257 | hand-written binary heap, heapsort, k-way merge with Reverse, Dijkstra | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_heap_dijkstra | S37, P7, P9, P25 | — |
| sort_uniq | 138 | sort -f/-n/-k/-r/-u, uniq -c, struct update syntax, sort_by with then | ok | reject | reject | reject | reject | reject | reject | **ok** | **ok** | reject | real_sort_uniq | S37, P28, P29 | — |
| json | 386 | JSON lexer + parser, Index impls, pretty printer, path queries | ok | reject | reject | reject | reject | reject | **ok** | **ok** | **ok** | reject | real_json | S37, P4, P6, P12, P15, P19, P27, P30, P32 | — |
| aoc_crates | 159 | AoC: crate stacks (FromStr for a struct, slice patterns) and monkeys (Box<dyn Fn>) | ok | reject | reject | reject | reject | reject | **ok** | **ok** | **ok** | reject | real_aoc_crates | S37, R1, R2, P5, P7, P21, P34, P35, D1 | — |
| aoc_bits | 172 | AoC bit tricks: diagnostic, floating-bit masks, submasks, Gray codes, bitboard flood | ok | reject | reject | reject | reject | reject | **ok** | **ok** | **ok** | reject | real_aoc_bits | S37, P7, P17, P30, P31 | — |
| rain | 301 | port of extras/games/rain.c: fixed-point drops, a Terminal trait, generic render | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_rain | S37, P4, P7, K1 | — |
| traits_math | 399 | Rational with the operator traits, Sum/Product, a Num trait, generic Vec2/Matrix/Poly, Shape trait | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_traits_math | S37, R1, P7, P36, P37, P38, P39, P40, **ICE1** | — |
| ledger | 264 | bank ledger over files: BufWriter, writeln! to a File, io::ErrorKind, remove_file, exit status | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_ledger | S37, P11, P41 | — |
| asteroids | 438 | port of extras/games/asteroids.c's game: 16.16 physics, Vec + retain, let-else, autopilot | ok | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | real_asteroids | S37 | — |
| aoc_cards | 140 | AoC camel cards: lines into structs, HashMap counting, sort by derived Ord keys | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_aoc_cards | S37, P23, P35, ICE2 (G88; workaround removed at b52272e4) | — |
| aoc_sand | 188 | AoC falling sand: nested collect into Result, windows, labeled continue/break, HashSet sim | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_aoc_sand | S37, R1, P16, P23 | — |
| fmt_report | 177 | report formatting: {:^w$}, {:+}, {:08.3}, radix on negatives, {:e}, NaN/inf, f64::MAX, {:#?}, f.pad | ok | reject | reject | reject | reject | reject | reject | reject | **ok** | reject | real_fmt_report | S37, P43, P44, P45 | — |
| cal | 210 | `cal -3` and `cal YEAR`, civil-date arithmetic, ISO weeks, let-else on a slice | ok | reject | reject | reject | reject | **ok** | **ok** | **ok** | **ok** | reject | real_cal | S37, P7, P23 | — |
| huffman | 253 | Huffman coder: Box'd tree, canonical codes, bit I/O, base64, a custom Iterator | ok | reject | reject | reject | reject | reject | **ok** | **ok** | **ok** | reject | real_huffman | S37, R1, P3, P5, P22, P23, P46, P47 | — |
| adventure | 256 | text adventure over stdin: slice patterns with or and guards, closures in a generic struct | ok | reject | reject | **ok** | **ok** | **ok** | **ok** | **ok** | **ok** | reject | real_adventure | S37, P3, P7 | — |
| sudoku | 231 | port 28: backtracking solver on `[[u8; 9]; 9]`, u16 candidate masks, const fn, FromStr/Display, let-else | ok | — | — | — | — | — | **ok** | **ok** | **ok** | — | real_sudoku | — | — |
| event_sim | 226 | port 29: bank simulation, BinaryHeap<Reverse<..>>, BTreeSet, BTreeMap histogram, an Iterator RNG, Duration, u128, scan | ok | — | — | — | — | — | reject | reject | reject | — | real_wa_event_sim | P48, P49, P50, P51, P55 | — (P49, by design: 128-bit) |
| hexdump | 224 | port 30: `xxd` and `-r`, BufReader/BufWriter<StdoutLock>, a From-converting error enum, Cow, read_exact, byte-string patterns | ok | — | — | — | — | — | reject | reject | reject | — | real_hexdump | P52, P53, P54 | — |

## Ranked by hit count (open at f22f947e)

None: no port is rejected by an open gap. event_sim's only reject is u128
(P49), which is by design (128-bit, out of scope; decided 2026-12-01).

## Gaps

Coordinator routing (2026-11-29): P1 is G35 (S, high priority, after G6
and G34). P2–P9 are G36–G43 (L), numbered in L's order: VecDeque G36, u8 ASCII
G37, join/concat G38, as_deref G39, matches/split_inclusive G40,
char::from_u32 G41, then_with G42, iter::once/repeat/empty G43. S37 and R1 are in the next merge
batch. Report 2 routing: P10 G47, P11 G48 (S, high); P12's diagnostic
G49 (S); P12 G50 (L, high), P13 G51, P15 G52, P16 G53, P17 G54, P18 G55,
P20 G56 (L); P14 after 3.4; P19 is G25; P21 done on rsc6/std 65d0f9f.
Report 3 routing: P22 G58 (S, high), P26 G59 (S), bst's `-> impl
Iterator + 'a` added to G35; P23 G60, P24 G61, P25 G62 (L); G38
(join) moved to the front of L's queue. Report 4 routing: R2 G63 (S); D1 in the 3.4 dyn tests; L in this
order: P27 G64 (high), P28 G65 (high), P33 G70, P34 G71 (after G63), P35
G72, P30 G67, P29 G66, P31 G68, P32 G69. ICE1 is G86 (S, top of the queue); ICE2 is G88 (S, high), worked around
in the ports with `.map(|l| l.unwrap())` and a G88 comment. Report 5/6 routing: P36 G82,
P37 G77, P38 G89, P40 G90, P42 G93 (S); P39 G91, P41 G92, the
RangeInclusive type name G94 (L); K1 fixed in f58bfa7 (G34). Report 6 routing: P43
G81; P44 and P45 fold into G84 (float math); P46 G96; P47 G97 (L); the
byte string in a const joins G58; Result::as_deref joins G39. Every gap
is now routed. Ports 28–30 routing (2026-11-30): P48 G141 (L; Duration
arithmetic only, Instant stays by design), P49 G142 (S + C + L, deferred;
also coverage's i128/u128 row), P50 G138 (A), P51 G143, P52 G144, P53
G145 (L), P54 G146 (S), P55 G147 (L, top of the queue).

Status: **open** (reported, not fixed), **flight** (fixed on a worker
branch, not yet in the plan head), **fixed** (in the plan head).

| Id | Area | Gap | Repro (rustc accepts) | Status |
|---|---|---|---|---|
| S37 | std (L 3.7.1) | str::chars, lines, split, split_whitespace, trim_matches, bytes … | `"a b".split(' ').count()` | fixed in 61fafed |
| R1 | std/sema (L 3.7.4) | `a..=b` as a value; the type name `std::ops::RangeInclusive` is G94 (L) | `(1..=6u64).map(\|x\| x * x).sum::<u64>()` | fixed in 61fafed |
| P1 (G35) | sema | `impl Trait` in return position | `fn evens(n: u32) -> impl Iterator<Item = u32> { (0..n).filter(\|x\| x % 2 == 0) }` | fixed in ddfacfec (G35) |
| P2 (G36) | std | `collections::VecDeque` | `let mut q = VecDeque::new(); q.push_back(1); q.pop_front()` | fixed in ddfacfec |
| P3 (G39) | std | `Option::as_deref`, `as_deref_mut` (and `Result::as_deref`) | `Some(Box::new(3)).as_deref()` | Option fixed in ddfacfec; Result fixed in 72919300 (G39) |
| P4 (G41) | std | `char::from_u32` | `char::from_u32(65)` | fixed in ddfacfec |
| P5 (G37) | std | the u8 ASCII methods (`is_ascii_digit` …) | `b'7'.is_ascii_digit()` | fixed in ddfacfec |
| P6 (G43) | std | `std::iter::once` (and `repeat`, `empty`) | `std::iter::once(5).count()` | fixed in ddfacfec |
| P7 (G38) | std | `join` and `concat` on slices of strings | `vec!["a".to_string()].join("-")`, `["x", "y"].concat()` | fixed in ddfacfec |
| P8 (G40) | std | `str::matches`, `str::split_inclusive` | `"a,b".matches(',').count()` | fixed in ddfacfec |
| P9 (G42) | std | `Ordering::then_with` (`then` is there) | `1.cmp(&1).then_with(\|\| 2.cmp(&1))` | fixed in b52272e4 (G42) |
| P10 (G47) | sema | a struct variant through a glob import (`use E::*;`), in a pattern or an expression: E0412 "cannot find type `B`" (tuple and unit variants work) | `enum E { A(u8), B { x: u8 } } use E::*; fn main() { let e = B { x: 2 }; if let B { x } = e { println!("{}", x); } }` | fixed in ddfacfec (G47) |
| P11 (G48) | sema | a tuple struct or variant constructor as a function value: "not supported" | `Some(3).map(V::I)`, `.map(Some)`, `.map(W)` | fixed in ddfacfec (G48) |
| P12 (G50, G49) | std (+ sema diag) | no `FromStr` for f32/f64; and rsc reports the missing impl as E0282 "type annotations needed", not E0277 | `let x: f64 = "2.5".parse().unwrap();` | fixed in ddfacfec (G50) |
| P13 (G51) | std | `collections::BTreeMap` (and BTreeSet) | `let mut m = BTreeMap::new(); m.insert(2, 'b');` | fixed in d4cd7ebe (G51) |
| P14 | std (+ 3.4) | `std::error::Error`; then `Box<dyn Error>` and `?` into it, `"msg".into()` (needs dyn, phase 3) | `impl std::error::Error for MyErr {}` | fixed by 0e5b5990 (G157): csv_sum passes as written |
| P15 (G52) | std | `Option<&T>::cloned` (`copied` works) | `[1, 2].first().cloned()` | fixed in ddfacfec |
| P16 (G53) | std | `FromIterator` for `Result<V, E>` and `Option<V>` (collect stops at the first Err/None) | `iter.map(\|s\| s.parse::<i32>()).collect::<Result<Vec<_>, _>>()` | fixed in ddfacfec |
| P17 (G54) | std | `from_str_radix` on the integers | `i64::from_str_radix("ff", 16)` | fixed in b52272e4 (G54) |
| P18 (G55) | std | `str::escape_default` (and `escape_debug`) | `"a\"b".escape_default().to_string()` | fixed in b52272e4 (G55) |
| P19 (G25) | std (G25) | a closure or a fn item as a `Pattern` | `s.contains(\|c: char\| c.is_ascii_digit())`, `s.starts_with(char::is_whitespace)` | fixed in 72919300 (G25) |
| P20 (G56) | std | Iterator `find_map`, `flatten`, `try_fold` | `(0..9).find_map(\|i\| if i > 3 { Some(i) } else { None })` | find_map, try_fold fixed in ddfacfec; flatten in 72919300 (G56) |
| P21 | std | `mem::take` (`replace` and `swap` work) | `std::mem::take(&mut s)` | fixed in 61fafed |
| P22 (G58) | sema | a reference in a constant or static: "not supported"; also a byte string in a constant (`const B64: &[u8; 64] = b"..";`) | `const ONE: &[u8] = &[1, 2, 3];`, `const ROWS: &[&str] = &["x"];`, a `&'static [&str]` field in a static's struct literal (`[&str; 2]` by value works) | references fixed in ddfacfec (G58); the byte string in 72919300 |
| P23 (G60) | std | slice `chunks` (and probably `windows`, `chunks_exact`) | `for c in v.chunks(2) {}` | fixed in 72919300 (G60) |
| P24 (G61) | std | `to_vec` needs `T: Copy` (SliceCopyExt); rustc's needs Clone | `fn f(p: &Vec<String>) -> Vec<String> { p[1..].to_vec() }` | fixed in b52272e4 (G61) |
| P25 (G62) | std | `cmp::Reverse` | `heap.push(Reverse(x))`, `sort_by_key(\|x\| Reverse(*x))` | fixed in 72919300 (G62) |
| P26 (G59) | sema diag | E0599 names a generic struct with the wrong parameter names | in bst (K, V), `no method named as_deref found for Option<Box<Node<T, E>>>` | routed (G59, S) |
| R2 (G63) | sema/std | `a..`, `..b`, `..` as values (outside slicing) | `v.drain(at..)` | fixed in d4cd7ebe (G63) |
| D1 | 3.4 | `Box<dyn Fn(u64) -> u64>` in a struct field | aoc_crates' monkeys | fixed in 72919300 (3.4 dyn) |
| P27 (G64) | std | `Peekable<I, T>` has two parameters (rustc: `Peekable<I>`), so a user struct can't name `Peekable<CharIndices<'a>>`: E0107. Also `next_if`, `iter::from_fn` | `struct L<'a> { c: std::iter::Peekable<std::str::CharIndices<'a>> }` | fixed in 72919300 (G64) |
| P28 (G65) | std | `str::to_lowercase`, `to_uppercase` | `"AbC".to_lowercase()` | fixed in b52272e4, reopened in 72919300 (W2 dropped the ASCII-only mapping); fixed again by 630d2355 (sort_uniq passes as written) |
| P29 (G66) | std | `Vec::dedup_by` (and `dedup_by_key`) | `v.dedup_by(\|a, b\| a == b)` | fixed in 72919300 (G66) |
| P30 (G67) | std | `trim_start_matches`, `trim_end_matches` (`trim_matches` works) | `"mem[8]".trim_start_matches("mem[")` | fixed in 72919300 (G67) |
| P31 (G68) | std | integer bit methods past 3.6: `rotate_left/right`, `swap_bytes`, `reverse_bits`, `next_power_of_two`, `checked_next_power_of_two`, `wrapping_shl/shr`, `checked_shl/shr`, `wrapping_neg` | `0x12u32.rotate_left(8)` | fixed in d4cd7ebe (G68) |
| P32 (G69) | std | `f64::fract` | `2.5f64.fract()` | fixed in d4cd7ebe (G69) |
| P33 (G70) | std | `AsRef` (a user bound `S: AsRef<str>`): "this standard library trait … not supported" | `fn f<S: AsRef<str>>(s: S) -> usize { s.as_ref().len() }` | still rejected at d4cd7ebe (a user `S: AsRef<str>` bound; no port needs it) |
| P34 (G71) | std | `Vec::drain` | `v.drain(1..3).collect::<Vec<_>>()` | fixed in d4cd7ebe (G71) |
| P35 (G72) | std | `sort_unstable_by` (and `_by_key`; `sort_unstable` works) | `v.sort_unstable_by(\|a, b\| b.cmp(a))` | fixed in 72919300 (G72) |
| **ICE1** (G86) | sema | panic at src/sema/traits.rs:650, 655 on the preview (resolve_trait_call: "range end index 3 out of range for slice of length 2") on an operator over a generic ADT whose impl bounds say `T: Copy + Mul<Output = T>`, used inside a generic fn | `struct W<T>(T); impl<T: Copy + Mul<Output = T>> Mul for W<T> { type Output = T; fn mul(self, o: W<T>) -> T { self.0 * o.0 } } fn f<T: Copy + Mul<Output = T>>(a: T, b: T) -> T { W(a) * W(b) }` | fixed in b52272e4 (G86); the repro matches the oracle |
| **ICE2** (G88) | sema/codegen | `codegen: call: wrong argument count` when a `#[track_caller]` fn item goes through a generic `F: Fn` (so `.map(Option::unwrap)`, `.lines().map(Result::unwrap)`) | `#[track_caller] fn check(x: i32) -> i32 { x * 2 } fn apply<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(x) } fn main() { apply(check, 3); }` | fixed in b52272e4 (G88); the repro matches the oracle, and aoc_cards.rs is back to `.map(Result::unwrap)` |
| K1 | sema | `(LIT op x) as u8` with x: u32: the cast's target leaks into the literal ("expected u8, found u32"); `(x op LIT) as u8` works. The stackfall port's `(3 - d) as u8` | `let cp: u32 = 5; let b = (0xE0 \| cp) as u8;` | fixed in 61fafed (G34) |
| P36 (G82) | sema | an associated const in a trait: "not supported" | `trait Num { const ZERO: Self; } impl Num for i64 { const ZERO: i64 = 0; }` | fixed in b52272e4 (G82) |
| P37 (G77) | sema | a pattern in a fn parameter: "not supported" (closure parameters work) | `fn index(&self, (r, c): (usize, usize)) -> &T` | fixed in ddfacfec (G77) |
| P38 (G89) | sema | an array of array refs doesn't coerce to `&[&[T]]` at a call or a typed let | `fn total(rows: &[&[i64]]) -> i64 {..} total(&[&[1, 1], &[1, 0]]);` | fixed in b52272e4 (G89) |
| P39 (G91) | std | Iterator `max_by`, `min_by` | `v.iter().max_by(\|a, b\| a.partial_cmp(b).unwrap())` | fixed in 72919300 (G91) |
| P40 (G90) | sema | method lookup doesn't autoref to a trait impl on `&T` | `impl<'a> Mul for &'a M {..}` then `a.mul(&a)` gives E0599 (`&a * &a` and `Mul::mul(&a, &a)` work) | fixed in b52272e4 (G90) |
| P41 (G92) | std | `fs::OpenOptions` (append) | `OpenOptions::new().create(true).append(true).open("log")` | fixed in 72919300 (G92) |
| P42 (G93) | std (minor) | `str::len` as a path (`.map(str::len)`); `str::to_string` works | `vec!["ab"].into_iter().map(str::len)` | routed (G93, S) |
| P43 (G81) | std | `Formatter::width`, `precision`, `alternate` (and `fill`, `sign_plus`): a Display impl that honours `{:10}` or `{:#}` can't. The E0599 also names the type `rs_formatter`, not `Formatter` | `fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { let w = f.width().unwrap_or(10); .. }` | fixed in d4cd7ebe (G81) |
| P44 (G84) | std | `f64::clamp` (and f32) | `x.clamp(0.0, 1.0)` | fixed in d4cd7ebe (G84) |
| P45 (G84) | std | `std::f64::consts` (PI, E, ..): "not supported" | `std::f64::consts::PI` | fixed by 0e5b5990 (L-consts): fmt_report passes as written |
| P46 (G96) | std | `to_be_bytes`/`from_be_bytes` (and the `le`/`ne` forms) | `(n as u32).to_be_bytes()`, `u32::from_be_bytes([a, b, c, d])` | fixed in d4cd7ebe (G96) |
| P47 (G97) | std | slice `binary_search_by` (and `_by_key`) | `v.binary_search_by(\|x\| x.cmp(&k))` | fixed in d4cd7ebe (G97) |
| P48 (G141) | std | `std::time::Duration` as plain arithmetic (no Instant; rsc-coverage row 36 has Instant + Duration "by design for now"): ZERO, from_millis/secs/nanos, as_*, `+`/`+=`/`-`, Ord, Debug with width and precision | `Duration::from_millis(1500) + Duration::from_secs(2)` | fixed by f9915bc1 (G141): event_sim's wa copy uses std's Duration, output as the oracle's; `as_nanos`/`as_millis` wait on u128 (P49) |
| P49 (G142) | sema/codegen + std | `u128` (rsc-coverage's i128 row): E0412 "cannot find type `u128`" | `let a: u128 = x as u128 * y as u128;` | **by design** (128-bit, out of scope; decided 2026-12-01): G142 excluded; event_sim stays rejected, its wa copy kept |
| P50 (G138) | std | Iterator `scan` (A's adapters) | `[3, 4].iter().scan(0, \|t, &x\| { *t += x; Some(*t) })` | fixed by f6ae0086 (G192): the repro matches the oracle; event_sim's wa copy uses scan again |
| P51 (G143) | std | unsigned `div_ceil` | `7usize.div_ceil(2)` | fixed by 0e5b5990 (G143): the repro matches the oracle |
| P52 (G144) | std | `std::borrow::Cow` (rsc-coverage row "cow") | `fn f(s: &str) -> Cow<'_, str>` | fixed by f22f947e (G144): hexdump passes as written |
| P53 (G145) | std | `Read::read_exact` on `&[u8]` and `BufReader` (`read` works) | `(&b"abc"[..]).read_exact(&mut [0u8; 4])` | fixed by 0e5b5990 (G145): the repro matches the oracle |
| P54 (G146) | sema | a byte-string literal as a pattern: E0308 "expected `[u8; 4]`, found `&[u8; 4]`" (array patterns work) | `match &m { b"\x7fELF" => .., _ => .. }` | fixed (G146); first seen passing at f22f947e, in hexdump as written |
| **P55** (G147) | std/fmt | **wrong output**: `Formatter::pad` from a user `Debug` impl prints the str as Debug (quoted) and ignores width and precision; Display is right | `impl Debug for D { fn fmt(&self, f) -> fmt::Result { f.pad("abcdef") } }`, `{:>8.2?}` | fixed in 7c66c568 (G147); the repro matches the oracle at 630d2355 |

Plan head: f22f947e (merged into rsc6/ports). 29 of 30 pass as written; the other, event_sim, fails only on u128, which is by design.
