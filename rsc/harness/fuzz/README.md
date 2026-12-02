# rsc/harness/fuzz: the differential fuzzer

Random, valid, deterministic programs in rsc's subset, compiled by rustc
(the oracle) and by rsc, run and compared as `harness/run.sh` compares
the run-pass corpus (plan section 8, "Fuzzing"). Owner: workstream I.

```sh
rsc/harness/fuzz.sh --minutes 30              # fuzz; mismatches reduced into found/
rsc/harness/fuzz.sh --n 480 --seed 1000       # 480 programs from seed 1000 on
rsc/harness/fuzz.sh --n 96 --no-reduce        # classify only
rsc/harness/fuzz.sh --reduce found/X/orig.rs  # reduce one program again (writes X/orig.min.rs)
rsc/harness/fuzz.sh --check a.rs b.rs         # classify given programs
python3 rsc/harness/fuzz/gen.py 1234          # one program on stdout
```

Options: `--batch B` (programs per container run, default 48), `--jobs J`
(parallel compiles), `--size X` (scales functions, statements and the
run-time budget), `--hazard P` (the rate of raw, possibly panicking
operations; default: chosen per seed from 0 to 0.08), `--max-reduce N`
(reductions per session), `--no-known` (report the known bugs too),
`--known-triggers` (also generate what triggers them),
`--rsc-flags "-Z regalloc=off"` (or `RSC_FLAGS`), `--drop 0|1` (non-Copy
types, moves and Drop in no or every program; default half), `--m5`
(generics and traits), `--m6` (closures), `--m7` (iterators, sorts and
HashMap; implies `--m6`), `--num` (the primitive types' methods), `--enums`
(enum, Option and Result values and returns three times as often, and 2-4
more enums of up to two words: a tag and one word of payload), `--io` (stdin,
`env::args`, fs, io::Error, `process::exit`; below). `FUZZ_TIMEOUT` is
qemu's timeout per program (default 10 s); `RSC_HOST` is the rsc-host to
test (default `rsc/target/release/rsc-host`), to check a finding against
another branch's build.

Known bugs: `KNOWN` in fuzz.py lists reported, unfixed bugs common
enough to hide others (name, class, signature regex), and gen.py stops
generating their triggers unless `--known-triggers`. Both are retired
when the fix is merged. Now: tuple `!=` (rustc 1.97 calls each element's
`ne`, rsc `eq`, on purpose: bug 18's fix, b6a8548, covers arrays, slices
and Vecs): no `==`/`!=` (or `same`/`differ`, `PartialEq::eq`/`ne`) on a
type that reaches a hand PartialEq with its own `ne` through a tuple
(`ne_split`). At 0ea0dd7 KNOWN is empty: keep-call, bound-output,
for-projection, adapter-item, copied-adapter, filtermap-map, from-run,
euclid-track-caller and zip-extra-next are fixed and retired. Still gated
in gen.py: a wide char only as an escape (`wide-char-column`, won't fix
for M6). assert!'s condition temporaries (G200), an Option of a
negative-discriminant enum in registers (G202) and a skip past the end before an
in-place collect (G206) are fixed by 2bd3bb28, 6e98d682 and 0730dd9a, lifted and
retired. A `flat_map` after a `zip` over a `..=` range, folded (G233, fixed by
67b66754), lifted and retired; the rsc-bloat finds (G221: match guards lowered
once per path, fixed by c56cd5b1) retired. VecDeque by value (G111), zip-skip-intoiter (G123) and
skip-take-past-end (G130) are fixed by d4cd7ebe, lifted and retired.
stepby-fold (G99) and
rangei-count (G106) are fixed in b52272e4, lifted and retired: step_by after a
printing map, and `count`, `last`, `nth` of an unmasked `a..=b` (`count`
only for 8- and 16-bit types: a wider span can overflow usize, and core
panics at a location of its own).

## How a batch runs

1. `gen.py` makes B programs from consecutive seeds.
2. On the host, in parallel: `rustc +1.97.1 --target
   armv7-unknown-linux-musleabi -C overflow-checks=on` (static, rust-lld:
   the run.sh oracle flags) and `rsc-host --emit=obj`.
3. One `docker exec` into a container (`rp2350-native-tcc`, started with
   `--rm`, replaced every 25 batches and removed at exit) runs
   `harness/in-container.sh` on the batch, in its own `/work/rsc-fuzz-…`
   directory that is removed afterwards: the oracle under qemu-arm, each candidate linked by the
   board's cross tcc with `librsrt.a` and run under qemu-arm. With the
   native runner (`harness/runner.sh`: the default once
   `harness/native-setup.sh` has run) there is no container:
   `harness/native.sh` does the same on the host, under armrun, in
   parallel (the status line says `container native`). There, as in
   runner.sh, a missing or stale `runtime/librsrt.a` (older than
   runtime/'s `.c`, `.h` or `build.sh`) gives
   `runtime/build-native/librsrt.a` (`build.sh native`, on the host),
   rebuilt when it is stale; with Docker a stale one is an error.
4. `compare.py`'s rules: stdout (floats as values), the status class
   (0, 101, other), a panic's `LINE:COL`.

The oracle is built with `-C panic=abort` (otherwise run.sh's flags):
rsc doesn't unwind, so a panic runs no destructors, and under unwind
rustc would print the drops of everything live at the panic. Its SIGABRT
after a panic message counts as class 101. Core dumps are off
(`--ulimit core=0` and `ulimit -c 0`): qemu-arm as root wrote a 155 MB
core and an 8 MB guest core for every aborting oracle, into the
container's writable layer. The layer stays at a few kB. At start the
fuzzer removes containers and batch directories whose fuzzer is gone.

A failure of the environment (a full volume, `/work` not writable, under
2 GiB free on the host) retries the batch a minute later, three times,
then stops the run: it is never reported as a link failure. The
container runs as root, so a change of `/work`'s owner by another job
can't make in-container.sh's `mktemp` fail.

Each batch gets its own directory, `rsc/target/harness/fuzz-PID-…`,
removed when the batch is done, so several fuzzers can run at once and
nothing but `found/` stays on disk. About 440 programs a minute on a
10-core Mac with no mismatches (reductions take 30 s to a few minutes
each).

## Classes

| Class | Meaning |
|---|---|
| `rsc-reject` | rsc reports an error on a program rustc accepts (the worst) |
| `rsc-unsupported` | rsc says "not supported" / "not implemented" |
| `rsc-crash` | rsc-host panics or dies |
| `rsc-bloat` | a function in rsc's object (an STT_FUNC symbol) is over 64 KiB (`FN_MAX`) at over 2x its fn's source bytes (`FN_RATIO`: seed 20500632's 36 KiB `main_body` made 64 KiB, the program's size, not bloat), or over 4 KiB at over 6x its fn's source bytes (`RATIO_MIN`, `RATIO_MAX`; generic instances aside); signature: which, and the function's name shape (`rs.S.fN`). On 400 generated programs 19% have a fn over 16 KiB, 1.5% one over 64 KiB, 2.5% one over 6x; no whole program is over 6x (the most is 3.3x) |
| `rsc-slow` | rsc-host takes over 5 s (`SLOW_S`, confirmed alone), signature: the slowest pass of `-Z time-passes`; or it times out (60 s: saved with orig.rs, not reduced) |

`rsc-bloat` and `rsc-slow` count even when the outcomes agree (a mismatch
wins, noting them in its detail), and reduce without a container. Every
candidate compile runs with `-Z time-passes`; info.txt has the pass times.
| `link-fail` | rsc's object doesn't link with the cross tcc and librsrt.a |
| `cand-crash` | the candidate dies (signal, timeout) where the oracle doesn't |
| `wrong-outcome` | the status class or the panic location differs |
| `wrong-output` | stdout differs |
| `gen-invalid` | rustc rejects the program: a generator bug, saved unreduced |
| `known` | a known, unfixed bug's signature (`KNOWN`); counted only |
| `limit` | one of rsc's documented limits (`LIMITS`: 256 levels of nesting); counted only |

## found/

One directory per finding: `min.rs` (the reduced reproducer), `info.txt`
(class, signature, seed and options, the difference, both outputs of
`min.rs`), `seeds.txt` (every seed with the signature, its options and
the gen.py commit that made it: `git show REV:rsc/harness/fuzz/gen.py`
regenerates it) and `sigs.txt` (the signatures the directory covers).
The signature is the normalized message (rejects, link failures), rsc's
panic location (crashes), the status classes (outcomes) or the shape of
the first differing stdout line (output): a seed whose signature has a
reduced reproducer is only appended to `seeds.txt`. An unreduced
finding keeps its `orig.rs`. A directory may be renamed by hand; its
`sigs.txt` keeps the dedupe working. `seeds.txt` keeps the first 20.
When a fix is merged and the reproducers agree, the directory is removed
(git history keeps it), so `found/` holds the open findings.

## The reducer (reduce.py)

Delta debugging over lines, every candidate tested in batches (one
container run each): whole blocks (`{` to its `}`, biggest first),
unwrapping if/for/while/loop bodies and dropping else branches, ddmin
line chunks (n halving to 1), then replacing parenthesized binary
expressions by an operand. A candidate stays only if rustc still builds
it and the mismatch keeps its class (and signature, where that is a
message). Loop counters and their break guards go only with their loop,
so a reduction can't make a loop infinite.

## What the generator makes (gen.py)

Tier 1, M1–M3: every integer width (i8–i64, u8–u64, isize, usize), bool,
char, f32, f64, `&'static str`, tuples, arrays, `&[T]`/`&mut [T]`,
structs (named and tuple) and enums with data (all `#[derive(Clone, Copy,
Debug, PartialEq)]`), Option and Result, `&T`/`&mut T` parameters; impl
methods (`&self`, `&mut self`, `self`); functions of up to 10 mixed
parameters; for (`..`, `..=`, `0..x.len()`), while, loop with labels and
break values, break/continue (labelled too); match (dense jump tables,
sparse literals, ranges, `|`, guards, `@`, nested enum/Option/Result/
tuple/struct/array patterns, slice patterns with `..` and `rest @ ..`,
through `&mut` too), `matches`-style matches, if let, let else, `?` on
Option and Result; `as` casts between all the numeric types, bool, char
and u8→char; `{}`/`{:?}` and width, fill, alignment, sign, `#`, `0`,
precision, `x X o b e E`, `{name}`, `{:w$}` and `{:.*}`.

Valid by construction (the docstring of gen.py has the rules): locals
are all Copy values, references live only in parameters and slice-pattern
bindings, a call's `&mut` argument has a root no other argument mentions,
calls taking `&mut` are statements, never subexpressions; arithmetic is
masked or goes through the program's own checked helpers, except the
hazards, whose operands are parameter-derived so rustc's const lints
can't see them; loops are bounded and a cost model bounds run time and
output.

`--drop`: D structs with a Drop impl that prints, H structs holding D
(some with a Drop of their own), `Option<D>`, enums with D payloads;
moves into calls, lets, constructors and `drop()`, moves in one branch
only (drop flags), reassignment of locals, fields and `*p` (dropping the
old value), matches by value and by reference. A local moves only where
it was declared at the same loop depth, never in format arguments,
guards or arguments other than the moving ones, and is never named after.

Also: consts and statics, fieldless enums with explicit discriminants
cast with `as`, arrays of up to 700 elements (frames over 4 KiB),
bounded recursion (`n`, at most 7 deep), destructuring lets, shadowing,
`&str` bytes and slices; per seed, expression depth 3-7, loop nesting
3-5 and in 30% of programs expressions of 6-12 operands. At most 24
expressions nested (`NEST_MAX`) and 400 nodes in one outermost expression
(`NODE_MAX`; `--node-max N`, 0 for no bound: before it, one seed in a few
thousand made a 600 KB line, and rsc's codegen is superlinear in function
size: 4 MB of code took 70 s, since fixed). At most 20000 nodes in the
whole program (`TOTAL_MAX`, even with `--node-max 0`: that seed is 250 KB
now, no ordinary program has over 7100), and lines over 4 KiB are wrapped
after a `, ` outside literals (`wrap`, to about 2 KiB a line).

`--m5`: a generic `Pair<T>` (derives, inherent methods, patterns),
generic fns (`pick`, `first`, `swap2`, `apply` with fn pointers to the
program's functions, turbofish), a trait `Val` with a default method,
impls for every integer, bool, char, `Pair<T>`, `(A, B)`, `&T` and the
program's structs, called as methods, `Val::val(&x)` and
`<T as Val>::twice(&x)`, generic `total`/`both` over `T: Val`, and a
trait `Make` with an associated fn called as `T::make`, `u8::make` and
`build::<Pair<u16>>(n)`.

`--m6`: closures, with a fixed prelude of generic callers (`call0`,
`call1`, `call2` over `impl Fn(A, B) -> R`, `twice` with a `where`
clause, `call_mut`, `call_once`, `once1`, `by_ref(&F)`, `by_mut(&mut
F)`, `on_ref` over `F: Fn(&T) -> R`, `keep` returning its `F`,
`compose`, `fold_with` with a closure inside a generic fn) and a
`Holder<F>` struct whose field is a closure. In expressions: closures
through those callers, with parameters inferred (only where the
argument fixes their type before the body is checked, as rustc checks
closure arguments last) or annotated, return types written where the
body alone doesn't fix them (`None`, `Err(..)`), `move` closures (they
see only what they can copy in), closures called in place, fn items and
methods (`S::f`) and `fn` pointers (`f as fn(A) -> R`) passed as
closures. In statements, each in a block of its own: FnMut accumulators
(called directly, by value or `&mut` in `call_mut`, inline, or `by_mut`),
disjoint field captures (`s.fi` assigned by the closure while `s.fj` is
read and written), `Tk` (a Drop type that prints) locals captured by
move or by reference, the closure called directly, through `call_once`,
`by_ref`, `call0(&c)`, moved, dropped or consumed on one branch only
(drop order, drop flags, the FnOnce shim), `Tw { a: Tk, b: Tk, n }` with
a move closure naming `w.a.id` (it takes `w.a` whole, `w.b` stays),
nested closures, a closure returning a `move` closure (kept, `keep`ed,
called in place), closures in `Holder` called by a method with a
`where` clause and as `(h.f)(x)`, Copy closures copied and both called,
a printing closure called n times, and with `--drop` one of the
program's Drop locals moved into a closure. A third of the closure
bodies see only their parameters (no captures). Nothing in a closure
body moves, so every closure is Fn unless it assigns. Not generated:
return-position `impl Fn` and capture-free closures coerced to `fn`
pointers (out of scope for M6: docs/rsc-m6-closures-borrowck.md
section 7), and iterators (`--m7`).

From 61fafed (std's 3.7, G34), with `--m7`: `a..=b` as a source (up to
MAX, and empty) and as a value (Debug, `contains`, `is_empty`, `start`,
`end`, then `count`, `rev`, `step_by`, `sum`), str's `lines`,
`split_whitespace`, `split`, `chars().rev()`, `char_indices`, `bytes`;
and everywhere, `(LIT op x) as T` with LIT unsuffixed (its type from x).

From ddfacfec, with `--m7`: `[..].join(sep)` (G38), VecDeque (push and
pop at both ends, front/back, get, iter and rev, contains, Debug),
`Option<String>::as_deref`, `parse::<f64>` (with bad inputs), `collect`
into `Result<Vec<_>, _>` and `Option<Vec<_>>`, `find_map`, `try_fold`,
`.map(Some)` and `.map(Ok::<T, E>)`, and in the prelude `-> impl
Iterator` fns (G35), fn-parameter patterns (tuples, structs, `&(a, b)`;
G77) and `#[cfg]` on items (target_os, target_arch, pointer width; G83).
From 72919300 (plan 3.4), `--dyn` (implies `--m7`): a prelude of two traits
(`DyShape` with a default, an overridden and a `where Self: Sized` method;
`DyTagged: DyShape`), four types (a ZST, a Drop type) and helpers taking
`&dyn`, `&mut dyn`, `&[Box<dyn>]`, `&[&dyn DyTagged]`, `T: ?Sized`, `&dyn
Fn`, `&mut dyn FnMut`, returning `Box<dyn DyShape>` and `Box<dyn Fn>`; then
statements: a `Vec<Box<dyn>>` pushed, iterated, bumped through
`iter_mut`, popped, truncated, removed from, inserted into, sorted by key
(drops of `DyLoud` through each); `&mut dyn` calls; supertrait calls; `Box<dyn
Fn>` of a moving closure, `&dyn Fn` of one, `&mut dyn FnMut` pushing or
accumulating; a struct of Box<dyn> fields (destructured); `Option<Box<dyn>>`
reassigned and taken; a `Box<dyn>` reassigned. Also `sort_unstable_by` and
`sort_unstable_by_key` (gen.py asserts 20 elements at most: past that rsc's
tie order may differ from ipnsort's, an accepted difference).
From b90a62a3 (G122 fixed, its entry retired): a generic ADT unsized to a
dyn with its argument inferred (`DyWr { v: x as i32 }`), and `dyn
Iterator<Item = u32>` (boxed from a fn, `&mut` of a local range, boxed
adapters), used through next() and `while let`. From d4cd7ebe: closure
parameters typed from the dyn Fn signature (G124: `Box::new(move |x|
x.wrapping_add(k))`, `&|x| x.rotate_left(..)`), VecDeque by value
(`into_iter`, `for x in q`; G111), and with `--enums` the niche layouts
(G57): `size_of` of niche-bearing Options and enums (`Option<&u8>`,
`Option<Box<u8>>`, `Option<Option<bool>>`, `Option<char>`, enums with a
bool or char field, `Result<bool, C3>`, ..) and values of them built,
matched, flattened, replaced and taken. Not generated (`--known-triggers`
does): an adapter or consumer on a dyn Iterator
(`rsc-unsupported-dyn-iterator-adapters`, G132: std-lite has no Iterator
for `Box<I: ?Sized>` or `&mut I: ?Sized`), and `Box<dyn Error>` (L's
3.4.10, after G65).

From d4cd7ebe, with `--m7`: user Display/Debug impls through the
Formatter (`fmt` statements): `f.pad` from Display, `f.width()`,
`f.precision()`, `alternate`, `sign_plus`, `sign_aware_zero_pad`, a Display
that forwards its width or precision, `debug_tuple` and `debug_struct`;
formatted with fill and alignment, the `+ # 0` flags, widths and
precisions (literal, `w$`, `p$`, `.*`), under `{}`, `{:?}`, `format!` and a
Vec's `{:?}`, and `f.pad` from a user Debug impl (G147, fixed in 485fe789,
lifted and retired). Never generated:
`pad_integral` (`rsc-reject-pad-integral`, G148, deferred: not in std-lite's Formatter).

From 5e200eb0, with `--m7` (`cgen` statements): G3's const generics as
plan 3.9 scopes them, user `impl<T, const N: usize> Tr for [T; N]` and
`impl<const N: usize> Tr for [u8; N]` (N only as a length; a default
method; called through a generic fn), `CgFrom<[T; N]> for Vec<T>` (the
trait argument picks the impl, also as a qualified path), on arrays of
lengths 0 to 7 of seven integer types; and `{}` of a `&dyn Tr` and
`Box<dyn Tr>` with `Tr: Display` (G136, fixed). Not generated
(`--known-triggers` does): a const-generic struct and fn (out of G3's
scope: "unsupported").

From d456bf54, with `--m7` (`nx` statements): what landed late in M6:
const-generic fns (G209: `N` as a value, turbofish, N = 0: `nx_first`,
`nx_len`, `nx_fill`), `[T; N]::map` (G158), slice and Vec prefix `==` an
array literal (G197), `TryFrom<&[T]>` for `[T; N]` and `&[T; N]` (G152,
G204: matching and wrong lengths), `std::num::Wrapping` `+ - *` (G174),
`rotate_left`/`rotate_right` and `splice` within bounds (G174),
`split_terminator` and `match_indices` (G174), and a `static mut` counter
(G169). A const-generic struct is still unsupported (`CgBuf`, under
`--known-triggers`).

With `--m7`, `th` statements: std threads, with values computed on the main
thread and only wrapping arithmetic in the spawned ones, so the output is
deterministic. They cover `thread::scope` over `chunks` (joined in order)
and `chunks_mut`, and commutative ops on `AtomicI32`/`AtomicU32`. The board
has no 64-bit atomics, so rsc's std has no `AtomicI64`. They also cover
`Arc<Mutex<Vec>>` with `spawn` and `join` (sorted, then `strong_count`),
and mpsc `channel`/`sync_channel`, with either one ordered producer or many
producers whose values are collected and sorted. Last are a Vec moved into
`spawn` (also through `Builder::name`) and the `JoinHandle`'s result. `pa`
statements cover `std::path`: `Path`'s queries and components, `PathBuf`'s
`push`, `pop`, `set_extension`, `set_file_name` and `with_*`, comparisons,
`starts_with`/`ends_with`, `join`, and a collected `PathBuf`. rsc's std has
no `Path::strip_prefix` yet, so only `--known-triggers` generates it.

`rc` statements (with `--m7`) cover layout. Each program gets one to three
`repr(u8/i8/u16/i16/u32/i32)` enums with explicit and implicit
discriminants, and one to three `repr(C)` structs. The struct fields are
integers, `bool`, `char`, arrays, earlier structs and the enums. A struct is
built from a `u8` by its `mk`. Each program also gets a `repr(C)` union of
integer fields and a `repr(transparent)` newtype. The statements print
`size_of` and `align_of`, and field offsets through a generic `rc_off`
(`&T` and `&F` cast to `usize`). They also print array strides, and a union
written through one field and read through each field no wider than that
write, so every byte read is initialized. Last are discriminant casts and a
`match` from an integer back to a variant. rsc doesn't support `packed` and
`align` reprs, so the generator doesn't make them.

`--m7`: iterators over std-lite's `iter.rs`, each statement in a block
of its own. Sources: ranges, `.iter()` of a slice, array or Vec local,
`.into_iter()` of a Vec, `.iter_mut()` (then a map that assigns
through it), `.iter().copied()`/`.cloned()`. Adapters, up to four:
map (changing the item type or not), a printing map (laziness and order
against rustc's under rev, take, ..), filter, filter_map, enumerate and
zip (each with a map over the tuple), rev (only when the chain is
double-ended as std-lite has it), take, skip, step_by, chain, take_while,
skip_while, flat_map (a closure returning `0u32..n`), peekable.
Consumers: count, last, nth, min, max, min_by_key, max_by_key,
position, find, any, all, fold, sum and product (bounded by masks:
std-lite's overflow panic has its own location), collect into a Vec,
a String or a HashMap/HashSet (printed sorted), for_each, by_ref then
the rest, peek/next/count on a peekable. `for` over a chain, `&v`,
`&mut v` (assigning) and `v`, with ordinary statements in the body,
labels, break and continue. Vec sort, sort_unstable, sort_by (with a
comparison counter up to 20 elements, as std/README.md promises
rustc's order), sort_by_key, retain, dedup, reverse. HashMap insert,
entry().or_insert, or_insert_with, and_modify, remove, get,
contains_key, iteration: only sorted output or order-free sums (the
order differs from rustc's on purpose). Drop tracking: `Tk` values in a
Vec consumed partway (next then drop, filter().count(), find, nth,
skip/take, rev().take().for_each, retain, sort_by_key, zip, chain,
peekable then drop, a for with break, last, max_by_key, map, filter_map
collect, by_ref().take()) and a `Tw` partial move (`map(|w| w.a)`).
Not generated: `inspect` (not in std-lite), `wrapping_add`/`wrapping_mul`
(not in rsc's std; masks instead), `RangeInclusive` as an iterator and
arrays by value (`IntoIterator` for `[T; N]` needs const generics, G3),
and rev after copied/cloned or filter_map (no DoubleEndedIterator in
std-lite, G10, G19).

`--num`: the primitive types' methods of plan 3.6 in expressions:
wrapping, saturating, checked (`unwrap_or`, a match, `is_some`; under
the hazard rate `unwrap`, a None panics at the user's line) and
overflowing (`.0`, `.1`) add, sub and mul (checked div and rem too),
`pow` on a masked base and exponent, `abs_diff`, `div_euclid` and
`rem_euclid` (under the hazard rate by a parameter: zero, and MIN by
-1), `count_ones`, `leading_zeros`, `trailing_zeros`, `abs` (of `x >>
1`), `signum`, `is_positive`, `is_negative`, `is_power_of_two`; f32 and
f64 `abs`, `floor`, `ceil`, `round`, `trunc`, `signum`, `min`, `max`,
`powi`, `is_nan`, and NAN and the infinities; char `to_ascii_uppercase`
and `lowercase`, `char::from_digit`, `is_digit`, `to_digit`, the Unicode
classes (`is_alphabetic`, `is_numeric`, `is_alphanumeric`,
`is_whitespace`, `is_uppercase`, `is_lowercase`) and the `is_ascii_*`
family over a set of edge characters (titlecase, Roman numerals,
non-ASCII digits and spaces, U+10FFFF; a wide char only as an escape:
`wide-char-column`, rustc counts it as two columns in a panic's location;
won't fix (M6): rsc counts columns in chars, rustc in display width). Not generated: what panics inside
core (`pow` and `abs` overflow, a radix over 36), whose location is
core's in rustc and std-lite's in rsc.

`--io`: the program's input in its header, as run.sh's corpus has it:
`//@ run-args: ..` (0-4 words) and `//@ stdin: "<JSON string>"` (empty,
`\r\n` lines, no final newline, odd words); fuzz.py writes them to the
batch's `in/NAME.args` and `in/NAME.stdin`, which in-container.sh's
run() passes (each run in a fresh, empty cwd). The ordinary program is
`main_body()`; `fn main() -> io::Result<()>` calls it, then in a random
order: `env::args()` (collect, `skip(1)`, `nth`, `count`, parse),
stdin (`read_line` up to EOF, `lines()` with `?`, `split_whitespace` and
`parse::<i64>` with ParseIntError's Display, `read_to_string`; str's
`lines()` and `split_whitespace()`: `IoGen.STR_ITER`, on since 61fafed), fs in the
cwd (`fs::write`, `read_to_string`, `File::open` with `BufReader::lines`,
`BufWriter` with `write!`/`writeln!` dropped then read back,
`write_all`, `remove_file` then a read's io::Error Display, Debug and
`kind()`), and a missing file through `?` in a helper (Display, Debug,
`kind() == NotFound`). It ends `Ok(())`, or `process::exit(0..9)`, or
`?` on a missing file (exit 1 and `Error: ..` on stderr). fuzz.py
compares the exit code when both exit non-zero without a panic
(wrong-outcome "exit status"). With `--io`, a separate random stream
makes the io part, so the rest of the program is that of the seed
without it.

Range-fact hazards (with the hazard rate): raw checks at their edge,
where a bounds or overflow check rsc may drop must stay: `for i in
0..=a.len()` and `while i <= a.len()` indexing `a[i]`, an index bumped
after the loop test (`i += 2`, `bump(&mut i)`), a bound that grows in
the loop, a slice that shrinks in it (`s = &s[1..]`), another slice's
length or `&a[..a.len() / 2]` indexed to `a.len()`, `a[x % C]` and
`a[x & M]` past the length, `j - 1` after `j >= 0`, `j != 1`, `j > 0
|| flag`, and u8/u16 `x + 1` after `x <= MAX` or `x & MAX`. Each
prints a checksum (`f rf N`).

Constant divisors (always on): `x / C` and `x % C` with C a power of
two up to 2^(w-1) (negated for signed types), a small odd constant, -1
or MIN, and `x % C == 0` (`!=`, `<`, `>`) compares; x is
parameter-derived where possible, so edge values (MIN, MAX, ±2^k±1, 0,
-1, which call sites pass often) arrive at run time. Also
`match x % C { 0 => .., _ => .. }`, `let r = x % C;` printed with
`r == 0` (a value and a compare: not just a mask), and among the raw
hazards `T::MIN / p` with p a parameter (rsc's zero and MIN / -1 checks). Under -1 the
dividend is usually `x >> 1`, so `MIN / -1` panics only now and then,
and never where rustc's lints can see it.

`--clone` (with `--drop`): most Drop types are Clone, derived or by a
hand-written impl that prints `clone NAME` (and adds 1000 to a D's id,
so the drops show which copy went); `P.clone()` of any readable place
(locals, fields, through references) and, with `--m5`, a generic
`dup<T: Clone>(&P)`, wherever a Drop value is made.

`--heap` (with `--drop`): `String`, `Vec<T>` and `Box<T>` (T a scalar)
join the Drop types, as locals, parameters, returns and H fields: built
by `String::from`, `.to_string()`, `String::new()`, `vec![..]`,
`vec![x; n]`, `Vec::new()` and `Box::new`, moved, cloned (with
`--clone`), compared (with `--eq`) to places, temporaries and, for a String, `&str`
literals, in `assert_eq!` too, `push`ed and `push_str`ed, measured (`len()`),
dereferenced (`*b`), assigned through DerefMut (`*b = x`) and
IndexMut (`v[n / 2] = x`), indexed (guarded by `is_empty()`, or raw as
a hazard), passed as slices (`&v[..]`, `&v`, `&*v`), `(*v).len()`,
`&*s == "lit"`, `same`/`differ` (`T: Eq`) over them with `--m5`, and
printed with `{:?}`.

`--conv`: value types derive `Default` where they can (an enum's first
unit variant is `#[default]`; `Pair<T>` conditionally), with
`S::default()`, `T::default()` and `S { f: x, ..Default::default() }`;
half the structs get `impl From<first field's type>` (`S::from(x)`,
`let s: S = x.into();`); the lossless std integer conversions
(`i64::from(x)`, `<u32 as From<char>>::from(c)`, `let y: i64 =
x.into();`, from bool too); and `conv_err(x)`, a `?` chain whose
`Result<_, ErrA>` errors become `ErrB` through `impl From<ErrA> for ErrB`.

`--eq`: some value structs get a hand-written `impl PartialEq` whose
`eq` compares the first fields and whose overriding `ne` compares the
last (so calling the wrong one shows), types without floats are `Eq`
(derived, `impl Eq for S {}`, and `Pair<T>`'s conditional one), some
structs have `impl PartialEq<T>` for their first field's type
(`s == 5`), `PartialEq::eq(&a, &b)` and `PartialEq::ne`, with `--m5`
generic `same<T: PartialEq>` and `differ<T: Eq>`, and with `--drop`
`==` on Drop types deriving `PartialEq`.

`--ord`: every value type derives `PartialOrd` (and `Ord` when it is
`Eq`, `Pair<T>` conditionally), except some structs with a
hand-written `impl PartialOrd` whose `partial_cmp` compares the first
field and whose overriding `lt` the last; with `--eq`, `impl
PartialOrd<T>` beside `PartialEq<T>`. Expressions: `<`, `<=`, `>`, `>=`
on compound values and `&str`, `a.cmp(&b)` with `Ordering::X`,
`.reverse()`, `.then(..)` and `.is_lt()` etc., `partial_cmp` (floats
too), `max`/`min`/`clamp` and `std::cmp::max`/`min` on integers, a
`match` on `cmp`, and with `--m5` generic `less<T: PartialOrd>`,
`order<T: Ord>` and `top<T: Ord + Copy>`. Always with `--ord`: generic
`largest<T: PartialOrd + Copy>(a, b)` and `largest_of(&[T])`, float
`max`/`min` (which ignore a NaN), and `f32::NAN`/`f64::NAN` among the
float literals (4%), so NaNs reach `partial_cmp`, `<` and the derived
orderings of structs with float fields.

Hand-reduced reproducers, where the reducer's `min.rs` still carries
noise, are `repro.rs` beside it, with a comment saying what differs.
`fuzz.sh --no-known --check found/*/repro.rs` reruns them all.
