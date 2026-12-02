# std-lite

The standard library rsc ships (plan section 7; M5 design note
`docs/rsc-m5-sema.md` on `rsc/sema`, section 3). It is Rust source in
rsc's subset. Each `NAME.rs` here is the module `std::NAME`, and the
files reach each other only through `super::` paths. `prelude.rs` is the
implicit prelude. rsc embeds `std/*.rs` and never reads `host/`. Owner: workstream H; the interface was agreed with E
(2026-11-28).

| File | Contents |
|---|---|
| `array.rs` | G211's `std::array::from_fn` (`cb(i)` in index order into a scratch block, read out whole, as G158's `map`; N from the expected type or a turbofish, after S's G209), and G152's `TryFromSliceError` (slice.rs's) at core's path |
| `borrow.rs` | `Borrow<Q>` (`T: Borrow<T>`, `&T`, `&mut T`, `String: Borrow<str>`, `Vec<T>: Borrow<[T]>`), for lookups by a borrowed form; G144's `ToOwned` (`to_owned`, `clone_into` as the trait default; for T: Clone, str, [T]; in the prelude, so StrExt has no `to_owned`) and `Cow` (`to_mut`, `into_owned`, Deref, `Borrow<B>`, `AsRef<B>`, Clone, Debug, Display, Default, Hash, PartialEq across Cows and with str/&str/String both ways, Eq, PartialOrd, Ord; From `&str`, `String`, `&String` into Cow<str> and Cow<str> into String; Add and AddAssign of `&str` and `Cow<str>` with alloc's capacities). From `&[T]`, `Vec<T>`, `&Vec<T>` into Cow<[T]> and Cow<[T]> into Vec<T> (after S's G219) |
| `boxed.rs` | `Box<T>` (`T: Sized`): `new`, `into_raw`, `from_raw`; `Deref`/`DerefMut` (`*b` itself is built in) |
| `cell.rs` | `UnsafeCell` (`new`, `get`, `get_mut`, `into_inner`), `Cell` (`new`, `get`, `set`, `replace`, `take`, `swap`, `into_inner`, `get_mut`, `as_ptr`), `RefCell` (`new`, `borrow`, `borrow_mut`, `try_borrow`, `try_borrow_mut`, `replace`, `take`, `swap`, `into_inner`, `get_mut`, `as_ptr`), `Ref` (`Ref::clone`), `RefMut`, `BorrowError`, `BorrowMutError`; Debug, Clone, PartialEq, Eq, Default as rustc's; rustc's panic messages |
| `collections.rs` | `HashMap<K, V>` (open addressing, linear probing, backward-shift removal, hashbrown's table sizes; FNV-1a): `new`, `with_capacity`, `insert`, `get`, `get_mut`, `get_key_value`, `contains_key`, `remove`, `remove_entry`, `len`, `is_empty`, `clear`, `reserve`, `entry` (`or_insert`, `or_insert_with`, `or_default`, `and_modify`, `key`; Occupied `get`, `get_mut`, `into_mut`, `insert`, `remove`, `remove_entry`; Vacant `insert`, `into_key`), `iter`, `iter_mut`, `keys`, `values`, `values_mut`, `into_iter`, `into_keys`, `into_values`, G78's `retain` (each rejected entry dropped as `f` returns, as hashbrown's; the table rebuilt once after) and `drain` (`Drain`: ExactSize; the rest dropped with it, the table given back empty, hashbrown's RawDrain); `Index<&Q>`, Debug `{k: v}`, Clone, PartialEq/Eq, Default, FromIterator, Extend. `HashSet<T>` (a `HashMap<T, ()>`): `insert`, `replace`, `contains`, `get`, `remove`, `take`, `is_subset`, `is_superset`, `is_disjoint`, `iter`, `into_iter`, G78's `union`, `intersection`, `difference`, `symmetric_difference` (std's choice of which set's elements: the larger first for union, the smaller for intersection; Clone, Debug as a list, std's size_hint), `|`, `&`, `^`, `-` on `&HashSet` (T: Clone), `retain`, `drain`, and the rest as HashMap's. `std::collections::hash_map::{Drain, Entry, Iter, ..}`, `hash_set::{Iter, IntoIter, Drain, Difference, Intersection, SymmetricDifference, Union}`; G36's `VecDeque<T>` (alloc's ring buffer and growth: `new`, `with_capacity`, `capacity`, `len`, `is_empty`, `push_back`, `push_front`, `pop_front`, `pop_back`, `get`, G36's `get_mut`, `front`, `back`, `iter` (DE, ES, TrustedLen and TRA as alloc's), G36's `iter_mut`, `contains`, `clear`, Index (`#[track_caller]`) and G36's IndexMut, Default, `From<Vec<T>>` (the Vec's buffer), FromIterator (through a Vec), Debug, `IntoIterator for &VecDeque` and `&mut VecDeque`, and G111's for `VecDeque` (IntoIter: pop_front/pop_back, DE, ES, Debug; the rest dropped with it)); G79's `BinaryHeap<T>` (`std::collections::binary_heap::{BinaryHeap, PeekMut, Iter, IntoIter, Drain}`: alloc's max-heap, its sift_up, sift_down_range, sift_down_to_bottom, rebuild and rebuild_tail, so the heap order and the comparisons are alloc's: `new`, `with_capacity`, `push`, `pop`, `peek`, `peek_mut` (PeekMut: Deref, DerefMut, `PeekMut::pop`, Debug; sifted on drop after a mutable borrow), `append`, `retain`, `into_sorted_vec`, `into_vec`, `as_slice`, `len`, `is_empty`, `capacity`, `reserve`, `reserve_exact`, `drain`, `clear`, `iter` (Clone, DE, ES, Debug); Clone, Default, Debug, `From<Vec<T>>`, `From<BinaryHeap<T>> for Vec<T>`, FromIterator, Extend, IntoIterator for it and `&BinaryHeap` (IntoIter: DE, ES, Debug)); G51's `BTreeMap<K, V>` and `BTreeSet<T>` (`std::collections::btree_map::{BTreeMap, Entry, OccupiedEntry, VacantEntry, Iter, IterMut, IntoIter, Keys, Values, ValuesMut, IntoKeys, IntoValues, Range, RangeMut, ExtractIf}`, `btree_set::{BTreeSet, Iter, IntoIter, Range, Difference, Intersection, SymmetricDifference, Union, ExtractIf}`): a Vec sorted by key, binary-searched (an insert, a removal or `pop_first` moves the entries after it), with alloc's behaviour where a program sees it: the key an insert keeps (the old one) and append keeps (self's, with other's value), from_iter's (of equal keys the last), the drops' order (retain's as `f` returns), the range panics (only once alloc's tree has a root), the set operations' choice of stitching or searching (the same set's element, the same size_hint), Debug, PartialEq/Eq/PartialOrd/Ord, Hash (the length, then each entry); map: `new`, `clear`, `get`, `get_key_value`, `get_mut`, `contains_key`, `insert`, `remove`, `remove_entry`, `first_key_value`, `last_key_value`, `first_entry`, `last_entry`, `pop_first`, `pop_last`, `retain`, `append`, `split_off`, `range`, `range_mut`, `entry` (`or_insert`, `or_insert_with`, `or_insert_with_key`, `or_default`, `and_modify`, `key`; Occupied `key`, `get`, `get_mut`, `into_mut`, `insert`, `remove`, `remove_entry`; Vacant `key`, `into_key`, `insert`; Debug), `extract_if`, `iter`, `iter_mut`, `keys`, `values`, `values_mut`, `into_keys`, `into_values`, `len`, `is_empty`, Index, Clone, Default, FromIterator, Extend; set: the same as a `BTreeMap<T, ()>` plus `first`, `last`, `replace`, `take`, `union`, `intersection`, `difference`, `symmetric_difference`, `is_subset`, `is_superset`, `is_disjoint`, `|`, `&`, `^`, `-`. Not yet: Debug for the set operations' iterators, Range and IntoIter (alloc's prints its internals), `Extend<(&K, &V)>` and `Extend<&T>` (G107), the cursors (unstable)); G174's `LinkedList` over a VecDeque (the same items and order; `new`, `len`, `is_empty`, `clear`, `push_`/`pop_` `back`/`front`, `front`, `back` and their `_mut`, `iter`, `iter_mut`, `append`, `contains`; Default, Debug, Clone, PartialEq, FromIterator, IntoIterator by value and `&`; VecDeque's iterators; no cursors or `split_off`) |
| `hash.rs` | `Hash` (`hash`, `hash_slice`) and `Hasher` in core's shapes, with core's impls: the ints (a slice of them in one write), bool, char, str, String, `&T`, `&mut T`, tuples to 4, `[T]`, G159's `[T; N]` (as the slice), Vec, Box, Option, Result, Ordering, Range, G62's `cmp::Reverse`; `DefaultHasher` (FNV-1a 64, fixed basis) |
| `marker.rs` | rsc-only (rustc rejects it, E0392; the host build re-exports core's): G175's `PhantomData<T: ?Sized>` with Clone, Copy (at any T: fieldless), Default, PartialEq, Eq, PartialOrd, Ord, Hash. No Debug until a `type_name` (core's prints `PhantomData<T>`) |
| `iter.rs` | `Iterator` (next, size_hint, count, last, nth, step_by, chain, zip, enumerate, peekable, G212's fuse (Fuse: core's Option<I> form, as std-lite has no FusedIterator; DE, ES, TrustedLen and TRA as I's), skip, take, by_ref, sum, product, collect, max, min, rev, copied, cloned; with closures: map, filter, filter_map, take_while, skip_while, flat_map, inspect, find_map, G138's partition, unzip, rposition (try_rfold from len(), after S's G189), G192's cycle, scan, map_while (core's: Scan and MapWhile unfused, a cycle of an empty iterator ends), try_fold (G56; over a hidden `RscTry` for Option and Result, core's Try being unstable), fold, for_each, any, all, find, position, max_by_key, min_by_key, G91's max_by and min_by (core's reduce), G56's flatten (Flatten) and flat_map to any IntoIterator (FlatMap; both Clone, DE as core's; G233's fold, count and last as core's FlattenCompat iter_fold: the outer iterator's own fold, so a Zip in it stops as its fold does); G87's eq, ne, lt, le, gt, ge, cmp and partial_cmp (core 1.97's iter_compare: self by try_fold, the other by next; eq's TrustedLen length check first)), `DoubleEndedIterator` (next_back, nth_back, G99's try_rfold, rfold, rfind), `ExactSizeIterator`, `IntoIterator` (the blanket impl for every Iterator), `FromIterator`, `Extend`, `Sum`, `Product` (every int and float, by value and by reference); the adapters; `Range<Idx>` (std::ops re-exports it) with Iterator over a sealed `Step` for every int type; `RangeInclusive<Idx>` (3.7: `new`, `start`, `end`, `into_inner`, `contains`, `is_empty`, Debug, Hash; Iterator and DoubleEnded with core 1.97's `exhausted`, TrustedLen; ExactSize for u8, i8, u16, i16 as core's); G63's `RangeFrom` (contains, Debug, Hash; Iterator as core's, `Step::forward`'s overflow panic), `RangeTo`, `RangeFull`, `RangeToInclusive` (contains, Debug, Hash; std::ops names them and rsc builds `a..`, `..b`, `..`, `..=b` as them); G71's `Bound` (`as_ref`, `as_mut`, `map`, `cloned`) and `RangeBounds` (every range and `(Bound<T>, Bound<T>)`), and core's `slice::range` with its panics; G192's `successors` and `repeat_with` (TrustedLen, as `repeat`); G43's `once`, `repeat` and `empty` (Once and Empty TrustedLen/DE/ExactSize, Repeat TrustedLen with no upper bound, as core's; Empty holds an always-None `Option<T>`, no PhantomData) |
| `vec.rs` | `Vec<T>` `{ptr, cap, len}`: `new`, `with_capacity`, `push`, `pop`, `len`, `is_empty`, `capacity`, `reserve`, `reserve_exact`, `clear`, `truncate`, `get`, `get_mut`, `first`, `last`, `insert`, `remove`, `swap_remove`, `split_off`, `retain`, G51's `retain_mut`, G71's `drain` (any RangeBounds; `Drain`: DoubleEnded, ExactSize, `as_slice`, Debug, alloc's drop), G66's `dedup_by` and `dedup_by_key`, G166's `shrink_to_fit`, `shrink_to` and `splice` (`Splice`: alloc's fill steps on drop, so its capacities), `as_slice`, `as_mut_slice`, `as_ptr`, `as_mut_ptr`, G170's `set_len`; `Deref`/`DerefMut` to `[T]`, `Index`/`IndexMut<usize>`; `extend_from_slice` for `T: Copy`; `Drop`; `IntoIter<T>` and IntoIterator for `Vec<T>`, `&Vec<T>`, `&mut Vec<T>`; FromIterator (G206: alloc's in-place collect by index, so a vec::IntoIter of Copy items through Map, Enumerate, Copied, Cloned and Skip into a T of the same align and no larger, at an exact length of 0, runs no closure; the hidden `Iterator::__rsc_in_place::<U>()`, a constant), Extend (G9's `Extend<&T>` for `T: Copy` too); G76's `PartialEq<[U; N]>` and `PartialEq<&[U; N]>`, G197's `PartialEq<&[U]>` (and `PartialEq<Vec<U>> for &[T]`) (`T: PartialEq<U>`, through slice.rs's `eq_by`: core's lengths-then-pairs order; fmt.rs has G197's `PartialEq<[U; N]>` for `[T]` and `&[T]` (rsc-only: the host's PartialEq is core's)) G210's `TryFrom<Vec<T>> for [T; N]` (the Vec back as the error on another length; else its items read out whole, len 0, the buffer freed). |
| `string.rs` | `String` (a `Vec<u8>`): `new`, `with_capacity`, `push`, `push_str`, `pop`, `truncate`, `as_str`, `as_bytes`, `into_bytes`, `as_mut_vec`, `len`, `is_empty`, `capacity`, `reserve`, `clear`, `as_mut_str`, G253's `from_utf8_lossy` (alloc's: a `Cow<str>`, borrowed when valid); `Deref` and `DerefMut` to `str` (G39: `&mut str` by a pointer cast). `ToString` for every `Display` type (`format!("{}", self)`); G162's From: `From<&str>`, `<&String>`, `<&mut str>` and `<char>` for String (exact capacities; no inherent `String::from` shadowing them), `From<&str>` and `From<String>` for `Vec<u8>` |
| `time.rs` | G141's `Duration` (core 1.97's `{secs: u64, nanos: u32}`): `ZERO`, `MAX`, `new` (its carry panic), `from_secs`, `from_millis`, `from_micros`, `from_nanos`, `from_mins`, `from_hours`, `is_zero`, `as_secs`, `subsec_millis`, `subsec_micros`, `subsec_nanos`, `as_secs_f64`, `as_secs_f32`, `div_duration_f64`, `div_duration_f32` (core's formulas), `checked_`/`saturating_` `add`, `sub`, `mul`, `checked_div`, `abs_diff`; Add, Sub, `Mul<u32>` and `u32 * Duration`, `Div<u32>` and the Assign forms (core's panics), Sum and `Sum<&Duration>`, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash; Debug as core's fmt_decimal (unit, rounding half to even, `+`, width, fill and align; written whole, not `pad`). Not yet: `as_millis`/`as_micros`/`as_nanos` (u128, G142), the `from_secs_f64` family and `mul_f64`/`div_f64` (core's exact float rounding); Instant and SystemTime by design |
| `option.rs` | `Option<T>`: `is_some`, `is_none`, `unwrap`, `expect`, `unwrap_or`, `ok_or`, `as_ref`, `as_mut`, `take`, `replace`, `insert`, `get_or_insert`, `and`, `or`, `xor`, `map`, `and_then`, `unwrap_or_else`, `ok_or_else`, `map_or`, `map_or_else`, `filter`, `zip`, `is_some_and`, `get_or_insert_with`, `iter`, `iter_mut`; G56's `flatten` on `Option<Option<T>>`; `copied` and G52's `cloned` on `Option<&T>` (`Option<&mut T>`'s waits on rsc's E0592 for the two inherent impls); G39's `as_deref` (`T: Deref`) and `as_deref_mut` (`T: DerefMut`); `IntoIterator` for `Option<T>`, `&Option<T>`, `&mut Option<T>` (`option::{Iter, IterMut, IntoIter}`, TrustedLen as core's); G162's `From<T> for Option<T>` |
| `path.rs` | G171's `Path` (an unsized newtype over OsStr: `new`, `as_os_str`, `to_str`, `to_string_lossy`, `to_path_buf`, `has_root`, `is_absolute`, `is_relative`, `components`, `parent`, `file_name`, `file_stem`, `extension`, `starts_with`, `ends_with`, `join`, `with_file_name`, `with_extension`, `display`; Debug, Eq and Ord and Hash by components, ToOwned) and `PathBuf` (`new`, `with_capacity`, `as_path`, `into_os_string`, `push`, `pop`, `set_file_name`, `set_extension` (std's separator panic), `clear`; Deref to Path, Borrow, Clone, Default, Debug, Eq/Ord/Hash, `PartialEq` with Path and `&Path`, `From<String>`, `From<OsString>`, `From<&T: AsRef<OsStr>>`, FromIterator); `Component` (RootDir, CurDir, ParentDir, Normal; `as_os_str`) and `Components` (DoubleEnded, `as_path`), std's unix state machine, so repeated and trailing `/`, `.` and `..` are std's; `Display` (`display()`: lossy, a valid one padded); `AsRef<Path>` for str, String, OsStr, OsString, Path, PathBuf. Not yet: Windows prefixes (unix only), `strip_prefix`, `ancestors`, `iter`, `exists`/`is_file`/`metadata` (no stat call), Debug for Components |
| `rc.rs` | `Rc<T>` (`{strong, weak, value}`, as rustc's RcBox): `new`, Clone, Deref, Drop, `strong_count`, `weak_count`, `ptr_eq`, `as_ptr`, `get_mut`, `try_unwrap`, `into_inner`, `make_mut`, `downgrade`; Debug, Display, PartialEq/Eq, PartialOrd/Ord, Hash, Default through T. `Weak<T>`: `new`, `upgrade`, `strong_count`, `weak_count`, `ptr_eq`, Clone, Drop, Default, Debug `(Weak)` |
| `result.rs` | `Result<T, E>`: `is_ok`, `is_err`, `ok`, `err`, `as_ref`, `as_mut`, `unwrap_or`, `and`, `or`, `map`, `map_err`; `unwrap`, `expect` (`E: Debug`); `unwrap_err`, `expect_err` (`T: Debug`); `map_or`, `and_then`, `or_else`, `unwrap_or_else`, `iter`, `iter_mut`; G39's `as_deref` (`T: Deref`) and `as_deref_mut` (`T: DerefMut`); `IntoIterator` for `Result<T, E>`, `&Result`, `&mut Result` (result's Iter, IterMut and IntoIter are Option's, over the Ok value); G53's `FromIterator<Result<A, E>> for Result<V, E>` (and Option's, in option.rs): core's try_process shape, a shunt stopping at the first Err/None; G164's `is_ok_and` and `is_err_and` |
| `mem.rs` | `drop`, `replace`, `take`, `swap`; `size_of`, `align_of` and `forget` re-exported |
| `ptr.rs` | `null`, `null_mut` (a zero usize read as a pointer: G46, no `0 as *const T`); `PtrExt` in the prelude for `*const T` and `*mut T`: `is_null`, `add`, `offset`, `sub` (rsc's raw pointers have no methods of their own) |
| `char.rs` | `std::char`: `from_digit`, `from_u32`, `from_u32_unchecked`, forwarding to CharExt; G50's `FromStr for char` (`ParseCharError`: core's Debug and messages, exactly one char), `MAX`, `REPLACEMENT_CHARACTER` |
| `fmt.rs` | rsc-only (the host build's fmt is core's): `fmt::Write` and String's impl; and the rsc-only impls of core traits that rsc's compiler-built modules lack (3.7: `Default for &[T]` and `&mut [T]`; `Display for Infallible`); G81's `Alignment` and Formatter's `width`, `precision`, `fill`, `align`, `sign_plus`, `sign_minus`, `alternate`, `sign_aware_zero_pad` (S's prototype: reads of rsrt.h's rs_spec); the Debug builders `debug_struct`, `debug_tuple`, `debug_list`, `debug_set`, `debug_map` (DebugStruct, DebugTuple, DebugList, DebugSet, DebugMap: core 1.97's output, `finish_non_exhaustive`, DebugMap's asserts at std-lite's location; `{:#?}` through core's PadAdapter, a Formatter over an indenting sink with the outer spec; `&T: Debug` arguments for core's `&dyn Debug`, no `_with` forms) |
| `slice.rs` | `SliceExt<T>` for `[T]`: `first`, `last`, `first_mut`, `last_mut`, `get`, `get_mut`, `swap`, `reverse`, G166's `rotate_left` and `rotate_right`, `split_at`, `split_at_mut`, `split_first`, `split_last`, `split_first_mut`, `split_last_mut`, `as_ptr`, `as_mut_ptr`, `as_ptr_range` (3.7; provided methods over `__rsc_s`/`__rsc_m`), `sort_by`, `sort_by_key`, G97's `binary_search_by`, `binary_search_by_key` and `partition_point` (core 1.97's calls), G72's `sort_unstable_by` and `sort_unstable_by_key` (the stable ones), `iter`, `iter_mut`, `get`/`get_mut` by a usize or any range (G60's SliceIndex; G71's RangeFrom, RangeTo, RangeFull, RangeToInclusive), G60's `chunks`, `chunks_mut`, `chunks_exact` (`remainder`), `rchunks`, `windows` (core's items, size_hint, O(1) nth/last/count and back ends; ExactSize, TrustedLen), G224's `split`, `rsplit` and `splitn` (`Split`, `RSplit`, `SplitN`: core's items, size_hint, back ends and Debug; Split Clone; no `split_mut`, `rsplitn` or `split_inclusive` yet) (`std::slice::{Iter, IterMut}`, rustc's (ptr, end) pairs, and IntoIterator for `&[T]`, `&mut [T]`). G188's `ArrayExt` for `[T; N]` (`as_slice`, `as_mut_slice`; inherent in core), G158's `ArrayMapExt<T, U>` (`map`, core's inherent one: U on the trait so the closure is typed from the method's bound, `Output = [U; N]`; results in a scratch block; `array::from_fn` in array.rs (G211)), G173's `from_raw_parts` and `from_raw_parts_mut`, G254's `from_ref` and `from_mut`. G152's `TryFrom<&[T]> for [T; N]` (`T: Copy`; `TryFromSliceError`, core's Debug and message; not `std::array`'s path) and G204's by-reference `TryFrom<&[T]> for &[T; N]` and `TryFrom<&mut [T]> for &mut [T; N]` (any T, the slice's lifetime). `SliceCloneExt<T>` (`T: Clone`, G61): `to_vec`, `fill` (core's clone order); `SliceCopyExt<T>` (`T: Copy`): `copy_from_slice`, G252's `copy_within` (core's panics). `SlicePartialOrdExt<T>` (`T: PartialOrd`, G60): `is_sorted` (core's `<=` calls, by chunks of 33). G38: `StrJoinExt` (`join(&str)` on `[S: Borrow<str>]`) and `SliceConcatExt` (`concat()`: a String for String/&str items, a Vec<T> for Vec<T>/&[T] and, G160, [T; N] ones), alloc's exact capacities |
| `num.rs` | `FromStr` for the ints and `ParseIntError`; 3.6's integer methods: `IntExt` (all ten types: `pow`, `abs_diff`, the `checked_`/`wrapping_`/`saturating_`/`overflowing_` add, sub and mul, `checked_div`, `checked_rem`, `div_euclid`, `rem_euclid`, `count_ones`, `leading_zeros`, `trailing_zeros`; G68's `count_zeros`, `leading_ones`, `trailing_ones`, `rotate_left`/`right`, `swap_bytes`, `reverse_bits`, `wrapping_shl`/`shr`, `checked_shl`/`shr`, `wrapping_neg`, `checked_neg`, `ilog2`, `ilog10` and their `checked_` forms, `isqrt`, with core's panics; G96's `to_le_bytes`, `to_be_bytes`, `to_ne_bytes` and the `from_` forms, over `IntBytes` for `[u8; 1, 2, 4, 8]`, usize's and isize's by `#[cfg(target_pointer_width)]`), `SignedExt` (`abs`, `signum`, `is_positive`, `is_negative`, G68's `unsigned_abs`), `UnsignedExt` (`is_power_of_two`, `next_power_of_two`, `checked_next_power_of_two`, G143's `div_ceil`, `next_multiple_of`, `checked_next_multiple_of`), one body each over a u64 "raw" form; `FloatExt` for f32 and f64 (`abs`, `min`, `max` as libm's fmin/fmax, `floor`, `ceil`, `round`, `trunc` on the bits, `signum`, `is_nan`, `powi` as compiler-rt's; G84's `sqrt`, `cbrt`, `powf`, `exp`, `exp2`, `exp_m1`, `ln`, `ln_1p`, `log2`, `log10`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `hypot` and `mul_add` as calls of the C library's (musl's libm on the board, as rustc's are; contract 3.8 extern fns), and core's `log`, `atanh`, `sin_cos`, `fract`, `recip`, `to_degrees`, `to_radians`, `div_euclid`, `rem_euclid`, `clamp`, `copysign`, `total_cmp`, `is_finite`, `is_infinite`, `is_sign_positive`, `is_sign_negative`; the consts are f64.rs's and f32.rs's); overflow and divide panics with rustc's messages; G54's `from_str_radix` (IntExt, all ten types; core's radix panic message, at std-lite's location). G50's `FromStr for f64` and `f32` (`ParseFloatError`, rustc's messages): core 1.97's grammar, and its exact slow path (a 768-digit decimal shifted to binary, half to even) for every input: the same bits as core, slower than its Eisel-Lemire path but with no 10 KB table. G172's `Wrapping<T>` (`+ - *`, their assign forms and unary `-`, one generic impl each over IntExt; Debug and Display T's own; derived Clone, Copy, Eq, Ord, Default, Hash; not `/ %`, bit ops or shifts yet) |
| `str.rs` | `FromStr`, and G50's `FromStr for bool` (`ParseBoolError`: core's Debug and message, exactly "true" or "false"). `StrExt` for `str`: `is_char_boundary`, `starts_with`, `ends_with`, `find`, `rfind`, `contains` (taking a `Pattern`: char, `&str`, `&String`, `&&str`, and G25's `FnMut(char) -> bool`, a closure or a fn item such as `char::is_whitespace`), `make_ascii_uppercase`, `make_ascii_lowercase` (in place), `trim`, `trim_start`, `trim_end`, G67's `trim_start_matches` and `trim_end_matches` (any Pattern), `eq_ignore_ascii_case`, `to_ascii_uppercase`, `to_ascii_lowercase`, G65's `to_uppercase`, `to_lowercase` (core 1.97's Unicode tables: the expansions, as ß to SS, and the final-sigma rule; alloc's capacities), `repeat`, `to_owned`; UTF-8 helpers. `CharExt` for `char` (3.6): `is_digit`, `to_digit`, `from_digit`, `is_alphabetic`, `is_numeric`, `is_alphanumeric`, `is_whitespace`, `is_uppercase`, `is_lowercase` (rustc 1.97's Unicode tables, as runs), the `is_ascii_*` family, `to_ascii_uppercase`/`lowercase`, G65's `to_lowercase`/`to_uppercase` (ToLowercase/ToUppercase: both ends, ExactSize, Display), `len_utf8`, G227's `encode_utf8` (core's panic message for a short buffer, at std-lite's location), G41's `from_u32` (`char::from_u32`); G40's `matches` and `split_inclusive` (on the one searcher and split engine; G138's `replacen`, alloc's capacity 32, and `rsplit_once`; G165's `split_terminator` (split's Split, no empty last piece) and `match_indices` (front only); DE for char patterns); G55's `escape_default` (EscapeDefault: chars, size_hint and Display as core's; `escape_debug` waits on Unicode data). G37's `U8Ext` for `u8`: `is_ascii`, `is_ascii_alphabetic`, `is_ascii_uppercase`, `is_ascii_lowercase`, `is_ascii_alphanumeric`, `is_ascii_digit`, `is_ascii_hexdigit`, `is_ascii_punctuation`, `is_ascii_graphic`, `is_ascii_whitespace`, `is_ascii_control`, `to_ascii_uppercase`, `to_ascii_lowercase`, `eq_ignore_ascii_case`, `make_ascii_uppercase`, `make_ascii_lowercase` (forwarding to the char ones); `SliceAsciiExt` for `[u8]`: `is_ascii`, `eq_ignore_ascii_case`, `to_ascii_uppercase`/`lowercase` (a `Vec<u8>`, as core's `to_vec` then mapped), `make_ascii_uppercase`/`lowercase` |
| `io.rs` | `Error` (`from_raw_os_error`, `raw_os_error`, `kind`, `From<ErrorKind>`, Display and Debug as rustc's; G156's `new` and `other`, error.rs's: the Custom repr keeps the error's Display, Debug and `{:#?}` text, so no `get_ref`, `into_inner` or inner `source()`), `ErrorKind` (rustc 1.97's 42 variants and Linux errno mapping), `Result<T>`; `Read` (`read`, `read_to_end`, `read_to_string`, G145's `read_exact`: std 1.97's default, Interrupted retried, a 0 read UnexpectedEof "failed to fill whole buffer"; `&[u8]`'s and BufReader's own), `BufRead` (`fill_buf`, `consume`, `read_until`, `read_line`, `lines`), `Write` (`write`, `flush`, `write_all`), each also for `&mut` (core's forwards); Read and BufRead for `&[u8]`, Write for `Vec<u8>`; `Lines`; `stdin()` (`Stdin`: `read_line`, `lines`, `lock`; `StdinLock`), `stdout()` (`Stdout`, `lock`, `StdoutLock`), `stderr()`; `BufReader` (8 KiB), `BufWriter` (8 KiB, flushes on drop); `read_to_string(r)`; `FmtAdapter` for contract 3.5.3's `write!` hook |
| `fs.rs` | `File` (`open`, `create`, G92's `options`, Read, Write, Drop closes, G186's Debug as rustc's: `File { fd, path, read, write }` by rs_readlink of /proc/self/fd/N and rs_fcntl F_GETFL); G92's `OpenOptions` (`new`, `read`, `write`, `append`, `truncate`, `create`, `create_new`, `open`; Clone): rustc 1.97's two InvalidInput checks with its messages, then rs_open's `0x100 \| bits` (3.5.1, std's unix flag mapping); `read_to_string`, `read`, `write`, `remove_file`; G170's `create_dir` (mode 0o777), `remove_dir`, `read_dir` (`ReadDir`: rs_getdents records through a 512-byte buffer, `.` and `..` skipped, an error ends it after its Err; closed at the end or on drop; `DirEntry`: `file_name` and rustc's Debug, the root joined as Path::join; no `path()`, `file_type()` or `metadata()`: rsc has no PathBuf yet; no Debug for ReadDir); paths take std's `P: AsRef<Path>` (G171) and contents std's `C: AsRef<[u8]>` (G250: byte arrays and `b".."` literals too); a NUL in a path is rustc's InvalidInput, without a call |
| `env.rs` | `args()`: `Args`, an Iterator (DoubleEnded, ExactSize) of `String`s; one that isn't UTF-8 panics as rustc's; G110's `var` and `var_os` over rs_getenv (3.5.1: an empty key, or one with `=` or a NUL, is unset), G167's `set_var` and `remove_var` over rs_setenv/rs_unsetenv (rustc's panics for a NUL, an empty key or `=`, at std-lite's location; safe, as edition 2021's), keyed by std's `K: AsRef<OsStr>` (G171), `VarError` (`NotPresent`, `NotUnicode`) with std's Debug, Display, Clone and Eq; its Error impl is error.rs's |
| `error.rs` | rsc-only (std-lite's Box is `T: Sized` under rustc): G157's `std::error::Error` (`source`, core's default `None`), alloc's `From<E: Error>`, `From<String>` and `From<&str>` for `Box<dyn Error>` (core's private StringError: Display the text, Debug the String's; rsc erases auto traits, so they serve `Box<dyn Error + Send + Sync>` too), and Error for ParseIntError, ParseFloatError, TryFromIntError, io::Error, Utf8Error, FromUtf8Error and VarError. Not `description`/`cause`, `provide`, `downcast_ref`/`is` (TypeId), `Error for Box<T>`, nor, until lazy impls, Error for std's rarer errors (ParseBoolError, ParseCharError, CharTryFromError, TryFromCharError, fmt::Error, BorrowError, BorrowMutError) |
| `f64.rs`, `f32.rs` | `std::f64::consts` and `std::f32::consts`: PI, TAU, E, SQRT_2, LN_2, LN_10, in core 1.97's literal text (the same bits); the primitives' own items (`f64::MAX`, `f64::NAN`, ..) stay rsc's. Until lazy consts (each const is decoded at import, ~175 B live), not core's other 15 stable ones (GOLDEN_RATIO, EULER_GAMMA, FRAC_PI_2/3/4/6/8, FRAC_1_PI, FRAC_2_PI, FRAC_2_SQRT_PI, FRAC_1_SQRT_2, LOG2_10, LOG2_E, LOG10_2, LOG10_E: E0425), nor the deprecated module consts (`std::f64::MAX`, ..) |
| `ffi.rs` | G171's `OsStr` (an unsized newtype over `[u8]`, after S's G234: `new`, `from_encoded_bytes_unchecked`, `as_encoded_bytes`, `to_str`, `to_string_lossy` (a Cow), `to_os_string`, `len`, `is_empty`; std's unix Debug (`"` escaped, `'` not, invalid bytes as `\xNN`), Eq, Ord, Hash, `PartialEq<str>`, ToOwned) and G110's `OsString` (its bytes, Deref to OsStr as std's: `new`, `with_capacity`, `into_string`, `push` (any `AsRef<OsStr>`), `as_os_str`, `clear`, `into_encoded_bytes`; Debug, Clone, Default, Eq, Ord, Hash, Borrow<OsStr>, `PartialEq<str>` and `<&str>`, `From<String>` and `From<&str>`); `AsRef<OsStr>` for str, String, OsStr, OsString |
| `sync.rs` | `atomic`: core's generic `Atomic<T>` over `AtomicPrimitive` (bool, u8, i8, u32, i32, usize, isize) and its aliases `AtomicBool`, `AtomicU8`, `AtomicI8`, `AtomicU32`, `AtomicI32`, `AtomicUsize`, `AtomicIsize` (`const fn new`, `load`, `store`, `swap`, `compare_exchange`, `compare_exchange_weak`, `fetch_add`, `fetch_sub`, `fetch_and`, `fetch_or`, `fetch_xor`, `fetch_nand`, `fetch_max`, `fetch_min`, `fetch_update`, `get_mut`, `into_inner`, `as_ptr`; Debug, Default, From), every operation SeqCst over the runtime's 32- and 8-bit atomics, with core's panics for the orderings that don't exist; `fence`, `compiler_fence`. `Arc<T>` and `Weak<T>` (`T: Sized`; rc.rs's API with atomic counts: `new`, `clone`, `strong_count`, `weak_count`, `ptr_eq`, `as_ptr`, `get_mut`, `make_mut`, `try_unwrap`, `into_inner`, `unwrap_or_clone`, `downgrade`, `upgrade`; Deref, Drop, Default, From, AsRef, Debug, Display, Eq). `Mutex<T>` (std's futex lock: `const fn new`, `lock`, `try_lock`, `is_poisoned`, `clear_poison`, `into_inner`, `get_mut`; Default, From, std's Debug), `MutexGuard` (Deref, DerefMut, Debug, Display; unlocks on drop), `LockResult`, `TryLockResult`, `PoisonError` and `TryLockError` with std's Debug and messages. `Condvar` (a futex sequence number: `wait`, `wait_while`, `wait_timeout`, `wait_timeout_while`, `notify_one`, `notify_all`; `WaitTimeoutResult`). `mpsc`: `channel`, `sync_channel` (a bound of 0 is a rendezvous), `Sender`, `SyncSender` (`send`, `try_send`), `Receiver` (`recv`, `try_recv`, `recv_timeout`, `iter`, `try_iter`, IntoIterator by value and by reference), one Mutex'd queue with a Condvar for the receiver and one for senders; `SendError`, `TrySendError`, `RecvError`, `TryRecvError`, `RecvTimeoutError` with std's Debug, Display and Error. There is no clock (std-lite has no Instant): a timed wait that wakes without its condition or item waits the whole timeout again. `RwLock` (a futex word of the readers' count or a writer: `read`, `write`, `try_read`, `try_write`, `into_inner`, `get_mut`; std's Debug; `RwLockReadGuard`, `RwLockWriteGuard`), `Barrier` (`wait`; `BarrierWaitResult::is_leader`), `Once` (`call_once`, `call_once_force`, `is_completed`, `wait`; `OnceState`) and `OnceLock` (`get`, `get_mut`, `set`, `get_or_init`, `wait`, `take`, `into_inner`; Clone, Default, From, Eq, std's Debug). No unwinding: a panicking thread ends the process, so a lock is never poisoned. Not yet: the 16- and 64-bit atomics, `LazyLock`, the unstable `OnceLock` methods |
| `thread.rs` | `spawn` and `Builder` (`name`, `stack_size`: the runtime's 64 KiB default, 16 KiB at least; `spawn`, `spawn_scoped`) over the runtime's threads: a generic trampoline runs the boxed closure and stores its result for `JoinHandle` (`join`, `thread`, `is_finished`; a dropped handle detaches). `scope` (`Scope::spawn`, `ScopedJoinHandle`; the scope joins what is left, in spawn order) with one lifetime, `Scope<'env>`, where std's has `Scope<'scope, 'env>` and a higher-ranked bound. `current()`, `Thread` (`id`, `name`, `unpark`; std's Debug) and `ThreadId` (main's is 1, then 2, 3, .. in spawn order, as std's), found by the caller's stack range; `park` and `park_timeout` (std's futex parker: a token per thread); `sleep`, `yield_now`; `Result` (its Err never made: a panic ends the process with 101). Its statics are `static mut` literals, reached through non-generic fns (rsc places a static holding an UnsafeCell in read-only data, and a crate's instance of a generic fn would name a copy of its own). Not yet: `panicking`, `available_parallelism`, thread locals |
| `prelude.rs` | `Box`, `Vec`, `String`, `Option`/`Some`/`None`, `Result`/`Ok`/`Err`, `drop`, `ToString`, the extension traits; G70's `AsRef` and `AsMut` (back in the prelude with G121, which keeps `opt.as_ref()` Option's inherent method; std::convert's, rsc's CONVERT_SRC with core's reference impls; std-lite's impls for str, String, [T], G161's [T; N], Vec, Box and Rc; the host build has its own copies of the two traits, core having the str and [T] impls); G85's `TryFrom` and `TryInto` (CONVERT_SRC's, with core's blanket impls over From and TryFrom and `Infallible`; std-lite's for the 67 integer pairs without a lossless From, `TryFromIntError` with core's kinds, Debug and message, and `From<Infallible>` for it (fmt.rs has `Display for Infallible`); `char` from u32 (`CharTryFromError`), u8 and u16 from char (`TryFromCharError`); the host build's copies leave out the blanket TryFrom, which rustc refuses outside core) |
| `host/` | rustc only, never embedded: `lib.rs` (the `stdlite` crate root, core's trait modules, `vec!` as rsc lowers it, and `format!` into std-lite's String), `intrinsics.rs` (the shim), `fmt.rs` (core::fmt), `impls.rs` (host trait impls, String as `format!`'s sink) |

Behaviour follows std 1.97, including the observable details: panic
messages and caller locations, drop order, and `capacity()` (RawVec's
growth: `max(2·cap, needed, 8 / 4 / 1 by element size)`; exact for
`with_capacity`, `String::from` and `reserve_exact`; `usize::MAX` for a
zero-sized `T`).

## Iterators, Hash and HashMap (M6): what differs from rustc

Each iterator method visits the elements rustc's does, in the same order,
and is as lazy (std-tests/host/iter_check.rs compares every next/next_back
call a logging source sees). Vec's capacity after `collect` and `extend`
is rustc's too: `Iterator::__rsc_spec()` (not core's) stands in for
core's TrustedLen and TrustedRandomAccess specializations. So does Zip's
laziness (rustc 1.97's set: slice iterators, ranges no wider than usize,
and Map, Enumerate, Skip, Copied, Cloned and Zip over them are TRA; two TRA
sides stop at the shorter's length, two TrustedLen sides fold exactly that
many pairs), and count, last, for_each, max, min, sum, product and the
collections' extend go through fold as core's do (closure_check compares
Zip's calls over side kinds, lengths and consumers). Known differences:

- Iteration order of HashMap and HashSet is std-lite's (FNV-1a, its own
  table), as is any hash value; there is no `capacity()`. Debug ignores
  `{:#?}`'s layout.
- rustc's in-place `collect` of a `vec::IntoIter` (which keeps its buffer)
  isn't std-lite's: the capacity can differ there.
- Each closure is called as rustc's is: on the same items, in the same
  order, as many times (`map(f).nth(k)` calls `f` on the skipped items;
  `sort_by_key` calls the key twice per comparison).
  std-tests/host/closure_check.rs logs every call against core's. The
  sorts make rustc's comparisons, in rustc's order, up to 20 elements
  (its insertion sort). A longer slice gets the same order, by other
  comparisons than driftsort's. The unstable sorts (`sort_unstable`,
  G72's `_by` and `_by_key`) are the stable ones: rustc's up to 20
  elements; past that, elements that compare equal keep their order,
  where ipnsort's may differ. An ended flat_map inner iterator drops at
  once, as core's `next` does; core's `nth` and try_fold-based methods
  (`any`, `find`, ..) keep it until the next one replaces it.
- G99: each adapter pulls from its inner iterator as core 1.97's does on
  each path: next, nth (core's advance_by, a try_fold), fold, try_fold
  (any, all, find, find_map, position), and the back ones (nth_back,
  rfold, try_rfold, rfind). So StepBy's first item is a `next` under
  fold and an `nth(0)` under next, and Take's `nth_back` past its count
  drains the rest, as core's do; std-tests/host/closure_check.rs's
  chains log both. G106: a range's count, last, min, max,
  nth and advance_by are O(1), as core's.
- `Range<u64>` and `Range<i64>` are ExactSizeIterators here (rustc's
  aren't): one impl over every Step type until rsc falls back to i32 for
  `(0..3).len()` (G30).
- G132: `impl Iterator for &mut I` is over `I: __RscSpecOf + ?Sized`, a
  hidden subtrait with a blanket impl for sized iterators (their spec bits
  and try_fold) and one for `dyn Iterator<Item = T>` (nothing known;
  try_fold by `next`), after S's G208; `Box<I>` the same (fmt.rs,
  rsc-only: std-lite's Box is Sized under rustc; after S's G220). So
  `&mut dyn Iterator` and `Box<dyn Iterator>` take adapters, sum, collect and the rest. DoubleEnded
  and ExactSize for `&mut I` stay Sized-only.
- A panic that rustc reports inside core (a sum's, `pow`'s, `abs`'s or
  `next_power_of_two`'s overflow, `env::set_var`'s and `remove_var`'s, a float `clamp`'s bounds, a RangeFrom past its type's end, `ilog2`/`ilog10`/`isqrt`'s argument, `step_by(0)`, `from_digit`'s and `from_str_radix`'s radix) reports std-lite's
  location. The `#[track_caller]` ones (`unwrap`, `div_euclid`,
  `split_at`, `map[&k]`, ..) report the caller's, as rustc's.
- Not yet, for rsc gaps (docs/rsc-m6-plan.md's G-numbers, marked at each
  site): `RangeBounds::contains` takes a `&T` (core's any `&U` that compares with T); Chain's impl is
  over a third parameter (G5); `Extend<&T> for Vec<T>` (G9); `Hash for [T; N]` (G3, no
  const generics). `Extend` has core's `extend_one` and `extend_reserve`
  (Vec, String, HashMap and HashSet override them), for unzip.

## The subset it uses

- Generic fns and ADTs, `impl<T: Copy>`, `impl<T, E: Debug>`, and
  `impl<'a, T: Copy> Option<&'a T>`.
- Traits with a type parameter, implemented for the unsized types
  (`impl<T> SliceExt<T> for [T]`, `impl StrExt for str`).
- `impl<T> Drop`; Clone for String, `Vec<T: Clone>` and `Box<T: Clone>`;
  PartialEq for String (with `str` and `&str`, both ways), `Vec<T:
  PartialEq>` and `Box<T: PartialEq>`; Eq for String, `Vec<T: Eq>` and
  `Box<T: Eq>`; Default for String and `Vec<T>` (Option's is rsc's),
  `From<&str>` for String. The traits are rsc's compiler-bound
  `std::clone`, `std::cmp`, `std::default` and `std::convert`, named
  `super::clone::Clone`, `super::cmp::PartialEq` and so on.
- Deref and DerefMut for Vec (`[T]`) and Box, Deref for String (`str`),
  Index and IndexMut at `usize` for Vec: `std::ops`, with associated
  types (`type Target = [T];`).
- Raw pointers, with explicit casts only: `*mut u8 as *mut T`,
  `&mut T as *mut T` and `*mut T as *const T`, plus `&*p` and `&mut *p`.
  There are no integer/pointer casts.
- `unsafe {}`, `unsafe fn`, `#[track_caller]`, and `panic!` with
  arguments, `unreachable!()`.
- `pub use` re-exports, `use self::Option::{None, Some}`.
- Range patterns, tuples, and `for` over ranges.
- Iterators and IntoIterator (M6), with associated types, `where Self:
  Sized` provided methods, and `?` in fmt impls. `?Sized` bounds,
  `Add`/`Mul` bounds (`Add::add` by path), pointer `==`, and slice to
  thin-pointer casts (`s as *const [T] as *const T`).
- Closures (M6, phase 2): FnMut/FnOnce bounds, called as `(self.f)(x)`,
  and closure expressions (the sorts' comparators).
- `const` items (G14: char's, BTreeSet's tipping size).
- Not used: trait objects, `impl Trait`, `macro_rules`,
  associated consts, `mod NAME;`, `extern` blocks.

## What rsc provides

**`std::intrinsics`** is compiler-provided, std-only, and can't be named
by user code. These names and signatures were agreed with E.
`host/intrinsics.rs` maps each one for rustc. **`std::fmt`** is rsc's
built-in fmt module (Display, Debug, Formatter, Result, Error). The trait
modules (`std::clone`, `std::cmp`, `std::ops`, `std::default` and
`std::convert`) are compiler-bound too, with the impls for std-lite's types here;
`host/lib.rs` maps each to core's. `std::cmp` has G62's `Reverse<T>` (core's:
PartialOrd, all four comparisons, and Ord reversed; Clone, Copy, PartialEq,
Eq and Debug derived; its Hash is hash.rs's).

| Intrinsic | Lowers to |
|---|---|
| `size_of<T>() -> usize`, `align_of<T>() -> usize` | `Rvalue::NullaryOp(SizeOf/AlignOf, T)` |
| `needs_drop<T>() -> bool` | `Rvalue::NullaryOp(NeedsDrop, T)`: whether dropping a T runs code (constant in each instance; mono drops the branch not taken) |
| `size_of_val<T: ?Sized>(v: &T) -> usize`, `align_of_val` | G237: a Sized T's `SizeOf`; str, a slice or a G234 struct: `(SizeOf + Len(*v) * ElemSize + AlignOf - 1) & !(AlignOf - 1)` (a generic T branches on `IsSized`, which mono folds); `align_of_val` is `AlignOf` (an unsized T's includes its tail's) |
| `unsafe ptr_add<T>(p: *mut T, n: usize) -> *mut T` | `BinOp::Offset` (in elements) |
| `unsafe ptr_read<T>(p: *const T) -> T` | a load of a `T` (a move out, no drop of the source) |
| `unsafe ptr_write<T>(p: *mut T, v: T)` | a store (no drop of the old value) |
| `forget<T>(v: T)` | nothing: `v` is moved and never dropped |
| `unsafe slice_from_raw_parts<'a, T>(p: *const T, len: usize) -> &'a [T]`, `slice_from_raw_parts_mut` (`*mut T`, `&'a mut [T]`) | builds the fat pointer |
| `unsafe str_from_utf8_unchecked(b: &[u8]) -> &str` | the same fat pointer, retyped |
| `unsafe char_from_u32_unchecked(c: u32) -> char` | a retype (String::pop) |
| `unsafe rs_alloc(size, align) -> *mut u8`, `rs_realloc(p, old, align, new) -> *mut u8`, `rs_dealloc(p, size, align)` | the rsrt.h externs (rsc has no `extern` blocks) |
| `panic_str(msg: &str) -> !` | `rs_panic_str` |
| `panic_bounds(index, len) -> !` | `rs_panic_bounds` |
| `panic_unwrap_none() -> !` | `rs_panic_unwrap_none` |
| `panic_unwrap_err<E: Debug>(e: &E) -> !` | `rs_panic_unwrap_err(e, E's Debug fmt, loc)` |
| `panic_unwrap_err_ok<T: Debug>(t: &T) -> !` | `rs_panic_unwrap_err_ok` |
| `panic_expect_err<E: Debug>(msg: &str, e: &E) -> !` | `rs_panic_expect_err` (Result `expect` and `expect_err`) |

`rs_alloc(0, align)` returns the dangling pointer `align`, so `Vec::new`
needs no integer-to-pointer cast.

**`#[track_caller]`.** The panic intrinsics, `panic!`, and `[]` on slices
inside a `#[track_caller]` fn take the location of that fn's caller
(transitively, as in rustc; rsc passes a hidden location argument). The
fns marked are Option/Result
`unwrap`/`expect`, Vec `insert`/`remove`/`split_off`/`index`/`index_mut`,
String `truncate` and slice `swap`/`split_at`/`copy_from_slice`. Without
this, the panic tests report a location inside std-lite, not the user's
`LINE:COL`.

**Also needed from the compiler:**

- **Option and Result.** rsc binds its lang items to the declarations in
  `option.rs` and `result.rs`, so there is one source of truth. Keep the
  variant order None, Some and Ok, Err. Their `#[derive]`s are the
  compiler's (Clone since step 5).
- **Deref.** `*b` of a Box is built in, a place through `ptr` (rustc's
  too), so Box's Deref impl doesn't recurse. `*v`, autoderef, deref
  coercion and `v[i]` of a Vec or String call the impls here (`deref_mut`
  and `index_mut` where the place is used mutably); `v[a..b]` goes through
  Deref to the slice.
- **Formatting.** Display and Debug for `String` (as `str`), Debug for
  `Vec<T>` (as a list) and Display and Debug for `Box<T>` (as `T`) are
  compiler-known. `host/impls.rs` has the rustc equivalents.

## Testing on the host

The corpus is `../tests/run-pass/std_*.rs` (milestone M5), plus
`../std-tests/str_slice_methods.rs`, which runs as the oracle only.
`../std-tests/run.sh` builds `host/lib.rs` as the `no_std` + `alloc` crate
`stdlite` with the pinned rustc. It runs each program against real std (the oracle) and against std-lite, with a
wrapper that glob-imports `stdlite::prelude` over std's. It compares
stdout, status, and the panic location and message. It also checks that
no heap block leaks; the shim catches double frees and size mismatches.
`--bless` writes `NAME.stdout`/`NAME.outcome` in `rsc/tests/run-pass`'s
format, ready for the step-4 corpus. Inputs are the harness's: `NAME.stdin`
and `//@ run-args:`, each run in a fresh directory. Two directives:
`//@ std-lite: oracle-only` runs a program as the oracle only (under rustc
it would reach core's methods; a host check covers std-lite's), and
`//@ std-lite: 32-bit-only` skips it (its output depends on usize's width,
and the harness blesses it on 32 bits). `../std-tests/host/*.rs`
test std-lite's methods against core's by path, which method syntax can't
do under rustc: `ext_check.rs` the extension traits (and `vec::__from_array`), `iter_check.rs` the
iterators (thousands of random scenarios over a logging source, ZSTs,
capacities), `hash_check.rs` Hash streams, FNV-1a and HashMap/HashSet
against std's, `rc_check.rs` Rc/Weak counts and drop order against std's,
`num_check.rs` the integer, float and char methods against core's,
`closure_check.rs` the closure methods' calls, and their order, against
core's and std's (and Zip's and Take's over their specializations), `io_check.rs` io,
fs and env against std's. `../std-tests/measure.py` gives the size. Hello's analysis
heap peak: 363,725 bytes with std-lite at the Deref/Index impls (on plan
ef40308; 359,115 before them).

std's import grows with std (until F3 makes it scale with what a program
uses): hello_board.rs's heap peak under armrun (`-Z time-passes`, the
board rsc with its own std.rmeta) went 728 KiB -> 928 KiB from 9d15af41
to ec0922b2 (std.rmeta 538,523 -> 745,196 bytes; its eagerly read sema
section 75,620 -> 108,318, G51's BTreeMap/BTreeSet +11.9 KB of that).
Until F3, a std item that adds more than ~3 KB to the sema section is
checked in first.
