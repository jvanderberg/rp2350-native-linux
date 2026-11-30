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

## Summary (plan head ddfacfec; re-checked at 61035421 + the native harness)

- At 4f3aff21 (rsc6/ports with rsc/native-harness 67bbffe8 merged: plan
  61035421 plus the native runner), run natively under armrun: the same
  10 of 27 pass as written, with the same rsc errors on the other 17 as
  at ddfacfec, so every column below still holds. All 17 wa copies match
  the oracle. All 27 run-pass tests pass under the default and
  `--regalloc=off`.
- real_rain's run-args went from `60 48 16 7` to `48 32 12 7` (the
  scripted theme and speed changes still fire), re-blessed from the
  oracle. Under `--regalloc=off` the 60-frame run hit armrun's 10 s
  timeout at load ~140; the new size passes with `TIMEOUT=5` in both
  lowerings.

- 27 programs, 6,310 lines (60–440 each). All 27 compile under rustc with
  deterministic output.
- **"A simple program just works", as written: 10 of 27 at ddfacfec**
  (adventure, aoc_maze, asteroids, bst, calc, grep_lite, linked_list,
  rain, stack_vm, wc), up from 1 at 61fafed and 0 at c281289.
- Run-pass: `real_NAME` for those 10, `real_wa_NAME` for the other 17
  (their gaps worked around); all 27 pass under the default and
  `--regalloc=off`.
- No wrong output yet: every failure is a reject or an internal error
  (ICE1 = G86 and ICE2 = G88, both still open at ddfacfec).
- The ranked table below counts the gaps still open at ddfacfec, from the
  "Open at ddfacfec" column (each failing program's first-pass errors
  plus the gaps its wa copy works around).

| Program | Lines | Kind | rustc | rsc c281289 | rsc 61fafed | rsc ddfacfec | rsc (preview) | test (ddfacfec) | Gaps hit | Open at ddfacfec |
|---|---|---|---|---|---|---|---|---|---|---|
| wc | 83 | text tool, stdin, args | ok | reject | reject | **ok** | reject | real_wc | S37, P8 | — |
| wordfreq | 64 | text tool, HashMap, sort_by | ok | reject | reject | reject | reject | real_wa_wordfreq | S37, P9 | P9 |
| aoc_maze | 186 | AoC grid BFS, HashMap/HashSet, derive(Hash, Ord) | ok | reject | reject | **ok** | reject | real_aoc_maze | S37, P1, P2, P5, P6, P7 | — |
| linked_list | 220 | Box list, iterators, Drop, FromIterator | ok | reject | reject | **ok** | reject | real_linked_list | S37, P3, R1 | — |
| stack_vm | 254 | assembler + VM, enum ops, Result and `?` | ok | reject | reject | **ok** | reject | real_stack_vm | S37, P4 | — |
| grep_lite | 255 | grep with a tiny regex engine, flags, fs + stdin, exit codes | ok | reject | reject | **ok** | reject | real_grep_lite | S37, R1, P20 | — |
| csv_sum | 183 | CSV with quotes, column stats, group-by, Box<dyn Error> | ok | reject | reject | reject | reject | real_wa_csv_sum | S37, P12, P13, P14, P20, P21 | P13, P14, P20 (flatten) |
| ini_parse | 242 | INI parser, typed values, interpolation, Display | ok | reject | reject | reject | reject | real_wa_ini_parse | S37, P7, P11, P12, P17, P18, P19, P20 | P17, P18, P19 |
| calc | 310 | calculator REPL: tokenizer, recursive descent, Box'd AST | ok | reject | reject | **ok** | reject | real_calc | S37, P5, P7, P10, P12, P15, P16 | — |
| life | 289 | port of extras/games/life.c: scripted keys, diff redraw, slice patterns on args | ok | reject | reject | reject | reject | real_wa_life | S37, P7, P22, P23 | P23 |
| bst | 240 | BST map with Option<Box>, remove with successor, stack iterator, range | ok | reject | reject | **ok** | reject | real_bst | S37, P1, P3, P26 | — |
| rc_graph | 246 | Rc<RefCell> dependency graph, Weak back edges, topo sort, cycle detection, Rc/Weak counts | ok | reject | reject | reject | reject | real_wa_rc_graph | S37, P7, P24 | P24 |
| heap_dijkstra | 257 | hand-written binary heap, heapsort, k-way merge with Reverse, Dijkstra | ok | reject | reject | reject | reject | real_wa_heap_dijkstra | S37, P7, P9, P25 | P9, P25 |
| sort_uniq | 138 | sort -f/-n/-k/-r/-u, uniq -c, struct update syntax, sort_by with then | ok | reject | reject | reject | reject | real_wa_sort_uniq | S37, P28, P29 | P28, P29 |
| json | 386 | JSON lexer + parser, Index impls, pretty printer, path queries | ok | reject | reject | reject | reject | real_wa_json | S37, P4, P6, P12, P15, P19, P27, P30, P32 | P19, P27, P30, P32 |
| aoc_crates | 159 | AoC: crate stacks (FromStr for a struct, slice patterns) and monkeys (Box<dyn Fn>) | ok | reject | reject | reject | reject | real_wa_aoc_crates | S37, R1, R2, P5, P7, P21, P34, P35, D1 | R2, P34, P35, D1 |
| aoc_bits | 172 | AoC bit tricks: diagnostic, floating-bit masks, submasks, Gray codes, bitboard flood | ok | reject | reject | reject | reject | real_wa_aoc_bits | S37, P7, P17, P30, P31 | P17, P30, P31 |
| rain | 301 | port of extras/games/rain.c: fixed-point drops, a Terminal trait, generic render | ok | reject | reject | **ok** | reject | real_rain | S37, P4, P7, K1 | — |
| traits_math | 399 | Rational with the operator traits, Sum/Product, a Num trait, generic Vec2/Matrix/Poly, Shape trait | ok | reject | reject | reject | reject | real_wa_traits_math | S37, R1, P7, P36, P37, P38, P39, P40, **ICE1** | P36, P38, P39, P40, ICE1 |
| ledger | 264 | bank ledger over files: BufWriter, writeln! to a File, io::ErrorKind, remove_file, exit status | ok | reject | reject | reject | reject | real_wa_ledger | S37, P11, P41 | P41 |
| asteroids | 438 | port of extras/games/asteroids.c's game: 16.16 physics, Vec + retain, let-else, autopilot | ok | reject | **ok** | **ok** | **ok** | real_asteroids | S37 | — |
| aoc_cards | 140 | AoC camel cards: lines into structs, HashMap counting, sort by derived Ord keys | ok | reject | reject | reject | reject | real_wa_aoc_cards | S37, P23, P35, ICE2 (worked around, G88) | P23, P35 |
| aoc_sand | 188 | AoC falling sand: nested collect into Result, windows, labeled continue/break, HashSet sim | ok | reject | reject | reject | reject | real_wa_aoc_sand | S37, R1, P16, P23 | P23 |
| fmt_report | 177 | report formatting: {:^w$}, {:+}, {:08.3}, radix on negatives, {:e}, NaN/inf, f64::MAX, {:#?}, f.pad | ok | reject | reject | reject | reject | real_wa_fmt_report | S37, P43, P44, P45 | P28, P43, P44, P45 |
| cal | 210 | `cal -3` and `cal YEAR`, civil-date arithmetic, ISO weeks, let-else on a slice | ok | reject | reject | reject | reject | real_wa_cal | S37, P7, P23 | P23 |
| huffman | 253 | Huffman coder: Box'd tree, canonical codes, bit I/O, base64, a custom Iterator | ok | reject | reject | reject | reject | real_wa_huffman | S37, R1, P3, P5, P22, P23, P46, P47 | P3 (Result), P22 (byte string), P23, P46, P47 |
| adventure | 256 | text adventure over stdin: slice patterns with or and guards, closures in a generic struct | ok | reject | reject | **ok** | reject | real_adventure | S37, P3, P7 | — |

## Ranked by hit count (open at ddfacfec; programs out of the 17 still rejected)

| Programs | Gap | Plan id | Area | What |
|---|---|---|---|---|
| 5 | P23 | G60 | std | slice `chunks` (and probably `windows`, `chunks_exact`) |
| 2 | P17 | G54 | std | `from_str_radix` on the integers |
| 2 | P19 | G25 | std (G25) | a closure or a fn item as a `Pattern` |
| 2 | P28 | G65 | std | `str::to_lowercase`, `to_uppercase` |
| 2 | P30 | G67 | std | `trim_start_matches`, `trim_end_matches` (`trim_matches` works) |
| 2 | P35 | G72 | std | `sort_unstable_by` (and `_by_key`; `sort_unstable` works) |
| 2 | P9 | G42 | std | `Ordering::then_with` (`then` is there) |
| 1 | D1 | — | 3.4 | `Box<dyn Fn(u64) -> u64>` in a struct field |
| 1 | ICE1 | G86 | sema | panic at src/sema/traits.rs:650, 655 on the preview (resolve_trait_call: "range end … |
| 1 | P13 | G51 | std | `collections::BTreeMap` (and BTreeSet) |
| 1 | P14 | — | std (+ 3.4) | `std::error::Error`; then `Box<dyn Error>` and `?` into it, `"msg".into()` (needs dyn, … |
| 1 | P18 | G55 | std | `str::escape_default` (and `escape_debug`) |
| 1 | P20 | G56 | std | Iterator `find_map`, `flatten`, `try_fold` |
| 1 | P22 | G58 | sema | a reference in a constant or static: "not supported"; also a byte string in a constant … |
| 1 | P24 | G61 | std | `to_vec` needs `T: Copy` (SliceCopyExt); rustc's needs Clone |
| 1 | P25 | G62 | std | `cmp::Reverse` |
| 1 | P27 | G64 | std | `Peekable<I, T>` has two parameters (rustc: `Peekable<I>`), so a user struct can't … |
| 1 | P29 | G66 | std | `Vec::dedup_by` (and `dedup_by_key`) |
| 1 | P3 | G39 | std | `Option::as_deref`, `as_deref_mut` (and `Result::as_deref`) |
| 1 | P31 | G68 | std | integer bit methods past 3.6: `rotate_left/right`, `swap_bytes`, `reverse_bits`, … |
| 1 | P32 | G69 | std | `f64::fract` |
| 1 | P34 | G71 | std | `Vec::drain` |
| 1 | P36 | G82 | sema | an associated const in a trait: "not supported" |
| 1 | P38 | G89 | sema | an array of array refs doesn't coerce to `&[&[T]]` at a call or a typed let |
| 1 | P39 | G91 | std | Iterator `max_by`, `min_by` |
| 1 | P40 | G90 | sema | method lookup doesn't autoref to a trait impl on `&T` |
| 1 | P41 | G92 | std | `fs::OpenOptions` (append) |
| 1 | P43 | G81 | std | `Formatter::width`, `precision`, `alternate` (and `fill`, `sign_plus`): a Display impl … |
| 1 | P44 | G84 | std | `f64::clamp` (and f32) |
| 1 | P45 | G84 | std | `std::f64::consts` (PI, E, ..): "not supported" |
| 1 | P46 | G96 | std | `to_be_bytes`/`from_be_bytes` (and the `le`/`ne` forms) |
| 1 | P47 | G97 | std | slice `binary_search_by` (and `_by_key`) |
| 1 | R2 | G63 | sema/std | `a..`, `..b`, `..` as values (outside slicing) |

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
is now routed.

Status: **open** (reported, not fixed), **flight** (fixed on a worker
branch, not yet in the plan head), **fixed** (in the plan head).

| Id | Area | Gap | Repro (rustc accepts) | Status |
|---|---|---|---|---|
| S37 | std (L 3.7.1) | str::chars, lines, split, split_whitespace, trim_matches, bytes … | `"a b".split(' ').count()` | fixed in 61fafed |
| R1 | std/sema (L 3.7.4) | `a..=b` as a value; the type name `std::ops::RangeInclusive` is G94 (L) | `(1..=6u64).map(\|x\| x * x).sum::<u64>()` | fixed in 61fafed |
| P1 (G35) | sema | `impl Trait` in return position | `fn evens(n: u32) -> impl Iterator<Item = u32> { (0..n).filter(\|x\| x % 2 == 0) }` | fixed in ddfacfec (G35) |
| P2 (G36) | std | `collections::VecDeque` | `let mut q = VecDeque::new(); q.push_back(1); q.pop_front()` | fixed in ddfacfec |
| P3 (G39) | std | `Option::as_deref`, `as_deref_mut` (and `Result::as_deref`) | `Some(Box::new(3)).as_deref()` | Option fixed in ddfacfec; Result::as_deref open |
| P4 (G41) | std | `char::from_u32` | `char::from_u32(65)` | fixed in ddfacfec |
| P5 (G37) | std | the u8 ASCII methods (`is_ascii_digit` …) | `b'7'.is_ascii_digit()` | fixed in ddfacfec |
| P6 (G43) | std | `std::iter::once` (and `repeat`, `empty`) | `std::iter::once(5).count()` | fixed in ddfacfec |
| P7 (G38) | std | `join` and `concat` on slices of strings | `vec!["a".to_string()].join("-")`, `["x", "y"].concat()` | fixed in ddfacfec |
| P8 (G40) | std | `str::matches`, `str::split_inclusive` | `"a,b".matches(',').count()` | fixed in ddfacfec |
| P9 (G42) | std | `Ordering::then_with` (`then` is there) | `1.cmp(&1).then_with(\|\| 2.cmp(&1))` | routed (G42, L) |
| P10 (G47) | sema | a struct variant through a glob import (`use E::*;`), in a pattern or an expression: E0412 "cannot find type `B`" (tuple and unit variants work) | `enum E { A(u8), B { x: u8 } } use E::*; fn main() { let e = B { x: 2 }; if let B { x } = e { println!("{}", x); } }` | fixed in ddfacfec (G47) |
| P11 (G48) | sema | a tuple struct or variant constructor as a function value: "not supported" | `Some(3).map(V::I)`, `.map(Some)`, `.map(W)` | fixed in ddfacfec (G48) |
| P12 (G50, G49) | std (+ sema diag) | no `FromStr` for f32/f64; and rsc reports the missing impl as E0282 "type annotations needed", not E0277 | `let x: f64 = "2.5".parse().unwrap();` | fixed in ddfacfec (G50) |
| P13 (G51) | std | `collections::BTreeMap` (and BTreeSet) | `let mut m = BTreeMap::new(); m.insert(2, 'b');` | routed (G51, L) |
| P14 | std (+ 3.4) | `std::error::Error`; then `Box<dyn Error>` and `?` into it, `"msg".into()` (needs dyn, phase 3) | `impl std::error::Error for MyErr {}` | queued after 3.4 dyn |
| P15 (G52) | std | `Option<&T>::cloned` (`copied` works) | `[1, 2].first().cloned()` | fixed in ddfacfec |
| P16 (G53) | std | `FromIterator` for `Result<V, E>` and `Option<V>` (collect stops at the first Err/None) | `iter.map(\|s\| s.parse::<i32>()).collect::<Result<Vec<_>, _>>()` | fixed in ddfacfec |
| P17 (G54) | std | `from_str_radix` on the integers | `i64::from_str_radix("ff", 16)` | routed (G54, L) |
| P18 (G55) | std | `str::escape_default` (and `escape_debug`) | `"a\"b".escape_default().to_string()` | routed (G55, L) |
| P19 (G25) | std (G25) | a closure or a fn item as a `Pattern` | `s.contains(\|c: char\| c.is_ascii_digit())`, `s.starts_with(char::is_whitespace)` | routed (G25) |
| P20 (G56) | std | Iterator `find_map`, `flatten`, `try_fold` | `(0..9).find_map(\|i\| if i > 3 { Some(i) } else { None })` | find_map, try_fold fixed in ddfacfec; flatten open |
| P21 | std | `mem::take` (`replace` and `swap` work) | `std::mem::take(&mut s)` | fixed in 61fafed |
| P22 (G58) | sema | a reference in a constant or static: "not supported"; also a byte string in a constant (`const B64: &[u8; 64] = b"..";`) | `const ONE: &[u8] = &[1, 2, 3];`, `const ROWS: &[&str] = &["x"];`, a `&'static [&str]` field in a static's struct literal (`[&str; 2]` by value works) | references fixed in ddfacfec (G58); a byte string in a const still open |
| P23 (G60) | std | slice `chunks` (and probably `windows`, `chunks_exact`) | `for c in v.chunks(2) {}` | routed (G60, L) |
| P24 (G61) | std | `to_vec` needs `T: Copy` (SliceCopyExt); rustc's needs Clone | `fn f(p: &Vec<String>) -> Vec<String> { p[1..].to_vec() }` | routed (G61, L) |
| P25 (G62) | std | `cmp::Reverse` | `heap.push(Reverse(x))`, `sort_by_key(\|x\| Reverse(*x))` | routed (G62, L) |
| P26 (G59) | sema diag | E0599 names a generic struct with the wrong parameter names | in bst (K, V), `no method named as_deref found for Option<Box<Node<T, E>>>` | routed (G59, S) |
| R2 (G63) | sema/std | `a..`, `..b`, `..` as values (outside slicing) | `v.drain(at..)` | routed (G63, S) |
| D1 | 3.4 | `Box<dyn Fn(u64) -> u64>` in a struct field | aoc_crates' monkeys | in the 3.4 dyn tests |
| P27 (G64) | std | `Peekable<I, T>` has two parameters (rustc: `Peekable<I>`), so a user struct can't name `Peekable<CharIndices<'a>>`: E0107. Also `next_if`, `iter::from_fn` | `struct L<'a> { c: std::iter::Peekable<std::str::CharIndices<'a>> }` | routed (G64, L, high) |
| P28 (G65) | std | `str::to_lowercase`, `to_uppercase` | `"AbC".to_lowercase()` | routed (G65, L, high) |
| P29 (G66) | std | `Vec::dedup_by` (and `dedup_by_key`) | `v.dedup_by(\|a, b\| a == b)` | routed (G66, L) |
| P30 (G67) | std | `trim_start_matches`, `trim_end_matches` (`trim_matches` works) | `"mem[8]".trim_start_matches("mem[")` | routed (G67, L) |
| P31 (G68) | std | integer bit methods past 3.6: `rotate_left/right`, `swap_bytes`, `reverse_bits`, `next_power_of_two`, `checked_next_power_of_two`, `wrapping_shl/shr`, `checked_shl/shr`, `wrapping_neg` | `0x12u32.rotate_left(8)` | routed (G68, L) |
| P32 (G69) | std | `f64::fract` | `2.5f64.fract()` | routed (G69, L) |
| P33 (G70) | std | `AsRef` (a user bound `S: AsRef<str>`): "this standard library trait … not supported" | `fn f<S: AsRef<str>>(s: S) -> usize { s.as_ref().len() }` | routed (G70, L) |
| P34 (G71) | std | `Vec::drain` | `v.drain(1..3).collect::<Vec<_>>()` | routed (G71, L; after G63) |
| P35 (G72) | std | `sort_unstable_by` (and `_by_key`; `sort_unstable` works) | `v.sort_unstable_by(\|a, b\| b.cmp(a))` | routed (G72, L) |
| **ICE1** (G86) | sema | panic at src/sema/traits.rs:650, 655 on the preview (resolve_trait_call: "range end index 3 out of range for slice of length 2") on an operator over a generic ADT whose impl bounds say `T: Copy + Mul<Output = T>`, used inside a generic fn | `struct W<T>(T); impl<T: Copy + Mul<Output = T>> Mul for W<T> { type Output = T; fn mul(self, o: W<T>) -> T { self.0 * o.0 } } fn f<T: Copy + Mul<Output = T>>(a: T, b: T) -> T { W(a) * W(b) }` | fixed on rsc6/sema 46a8ffca (repros match the oracle on rsc6/sema a8bd61f1); next batch |
| **ICE2** (G88) | sema/codegen | `codegen: call: wrong argument count` when a `#[track_caller]` fn item goes through a generic `F: Fn` (so `.map(Option::unwrap)`, `.lines().map(Result::unwrap)`) | `#[track_caller] fn check(x: i32) -> i32 { x * 2 } fn apply<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(x) } fn main() { apply(check, 3); }` | fixed on rsc6/sema 713ce196 (repros match the oracle on rsc6/sema a8bd61f1); next batch. aoc_cards.rs still has its G88 workaround |
| K1 | sema | `(LIT op x) as u8` with x: u32: the cast's target leaks into the literal ("expected u8, found u32"); `(x op LIT) as u8` works. The stackfall port's `(3 - d) as u8` | `let cp: u32 = 5; let b = (0xE0 \| cp) as u8;` | fixed in 61fafed (G34) |
| P36 (G82) | sema | an associated const in a trait: "not supported" | `trait Num { const ZERO: Self; } impl Num for i64 { const ZERO: i64 = 0; }` | routed (G82, S) |
| P37 (G77) | sema | a pattern in a fn parameter: "not supported" (closure parameters work) | `fn index(&self, (r, c): (usize, usize)) -> &T` | fixed in ddfacfec (G77) |
| P38 (G89) | sema | an array of array refs doesn't coerce to `&[&[T]]` at a call or a typed let | `fn total(rows: &[&[i64]]) -> i64 {..} total(&[&[1, 1], &[1, 0]]);` | routed (G89, S) |
| P39 (G91) | std | Iterator `max_by`, `min_by` | `v.iter().max_by(\|a, b\| a.partial_cmp(b).unwrap())` | routed (G91, L) |
| P40 (G90) | sema | method lookup doesn't autoref to a trait impl on `&T` | `impl<'a> Mul for &'a M {..}` then `a.mul(&a)` gives E0599 (`&a * &a` and `Mul::mul(&a, &a)` work) | routed (G90, S) |
| P41 (G92) | std | `fs::OpenOptions` (append) | `OpenOptions::new().create(true).append(true).open("log")` | routed (G92, L) |
| P42 (G93) | std (minor) | `str::len` as a path (`.map(str::len)`); `str::to_string` works | `vec!["ab"].into_iter().map(str::len)` | routed (G93, S) |
| P43 (G81) | std | `Formatter::width`, `precision`, `alternate` (and `fill`, `sign_plus`): a Display impl that honours `{:10}` or `{:#}` can't. The E0599 also names the type `rs_formatter`, not `Formatter` | `fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { let w = f.width().unwrap_or(10); .. }` | routed (G81, L) |
| P44 (G84) | std | `f64::clamp` (and f32) | `x.clamp(0.0, 1.0)` | routed (G84, L: float math) |
| P45 (G84) | std | `std::f64::consts` (PI, E, ..): "not supported" | `std::f64::consts::PI` | routed (G84, L: float math) |
| P46 (G96) | std | `to_be_bytes`/`from_be_bytes` (and the `le`/`ne` forms) | `(n as u32).to_be_bytes()`, `u32::from_be_bytes([a, b, c, d])` | routed (G96, L) |
| P47 (G97) | std | slice `binary_search_by` (and `_by_key`) | `v.binary_search_by(\|x\| x.cmp(&k))` | routed (G97, L) |

Plan head: ddfacfec (rsc6/ports fast-forwarded to it); re-checked at 4f3aff21 = 61035421 + rsc/native-harness 67bbffe8, no change.
