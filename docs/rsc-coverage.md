# rsc coverage: what common Rust does rsc handle?

Owner: worker A (M6 coverage audit), branch `rsc6/coverage`. The probes,
the runner and the raw results are in `rsc/tests/coverage/`
([README](../rsc/tests/coverage/README.md)).

This note answers "what common Rust does rsc still not handle?" with a list,
so the gaps can be worked as a list. It has three parts:

1. **The checklist** (section 1): common Rust usage, ranked by how common it is.
2. **The matrix** (section 2): each probe's result, counted by area, on
   each plan head (and, when asked, a preview merge of the worker
   branches).
3. **The gaps** (section 3): the gaps still open, numbered for good and
   ranked by commonness × effort.

## 1. The checklist

### 1.1 How it's ranked

Each item has a **rank**, which says how often real programs use it:

| Rank | Meaning | Examples |
|---|---|---|
| 1 | Nearly every program, and the Book's first chapters | `println!`, `let mut`, Vec, String, `match`, structs, `for` |
| 2 | Most programs of a few hundred lines | HashMap, closures, iterator adapters, traits, `?`, `impl Display` |
| 3 | Occasional | BTreeMap, VecDeque, `Rc<RefCell<T>>`, `dyn Trait` collections, `macro_rules!`, labeled loops |
| 4 | Rare, or advanced chapters only | raw pointers, fully qualified syntax, `PhantomData`, `{:e}` |

The sources, in priority order:
- **The Rust Book**, chapters 1–19 ("Book 8.3" is chapter 8, section 3).
  Chapter 17.x's async is unsupported by design. Chapter 16's threads were
  too, until the user put them in scope (2026-12-01; G236's design).
- **Rust by Example** ("RBE").
- **The std items most programs use** ("std").

Ranks are a judgment, from three signals:
- how early the Book or RBE uses the item;
- how often it appears in typical small-to-medium programs (Advent of Code
  style solutions, CLI tools, exercises);
- whether a beginner would reach for it.

When two items tie, the one the Book uses first ranks higher.

### 1.2 What a probe is

Each item is one probe: `rsc/tests/coverage/AREA/NAME.rs`. A probe is
- a 5–30 line program;
- valid under rustc, edition 2021;
- deterministic in what it prints (no HashMap iteration order, no addresses).

Several close items share a probe when one program covers them naturally.
A probe that panics on purpose is fine: the outcome (status and panic
location) is compared as well as stdout.

A probe's first lines carry its checklist data:

```rust
//@ rank: 2
//@ item: HashMap entry().or_insert() counting
//@ src: Book 8.3
//@ by-design: async           (only for items rsc leaves out on purpose)
//@ run-args: a b c            (optional, as in run-pass)
```

`NAME.stdin`, if present, is the probe's standard input.

### 1.3 Counts per area

Areas are listed by how common their items are overall.

| # | Area | Items | Rank 1 | Rank 2 | Rank 3 | Rank 4 |
|---|---|---|---|---|---|---|
| 1 | basics | 23 | 13 | 6 | 3 | 1 |
| 2 | control flow | 10 | 6 | 2 | 2 | 0 |
| 3 | ownership, borrowing, slices, lifetimes | 10 | 6 | 4 | 0 | 0 |
| 4 | structs and methods | 10 | 6 | 2 | 2 | 0 |
| 5 | enums, match and patterns | 22 | 6 | 10 | 5 | 1 |
| 6 | String, &str and char | 31 | 12 | 13 | 5 | 1 |
| 7 | Vec and slices | 30 | 8 | 14 | 7 | 1 |
| 8 | formatting | 20 | 6 | 8 | 4 | 2 |
| 9 | iterators | 30 | 7 | 15 | 6 | 2 |
| 10 | closures and fn pointers | 12 | 1 | 5 | 6 | 0 |
| 11 | Option and Result methods | 10 | 3 | 5 | 2 | 0 |
| 12 | errors and panics | 25 | 5 | 15 | 3 | 2 |
| 13 | HashMap and HashSet | 16 | 5 | 9 | 2 | 0 |
| 14 | traits and generics | 43 | 6 | 22 | 11 | 4 |
| 15 | numbers and math | 22 | 5 | 10 | 5 | 2 |
| 16 | io, env, fs, process | 18 | 3 | 8 | 7 | 0 |
| 17 | Box, Rc, RefCell, Cell, mem | 13 | 0 | 8 | 4 | 1 |
| 18 | other collections | 7 | 0 | 2 | 4 | 1 |
| 19 | modules and attributes | 10 | 0 | 6 | 4 | 0 |
| 20 | macro_rules | 4 | 0 | 0 | 3 | 1 |
| 21 | advanced | 6 | 0 | 0 | 1 | 5 |
| 22 | unsupported by design | 7 | 0 | 2 | 4 | 1 |
| 23 | threads (added on 72b1ba66) | 9 | 0 | 2 | 5 | 2 |
| | **Total** | **388** | **98** | **168** | **95** | **27** |

### 1.4 The items

#### 1. basics (`basics/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| hello | 1 | `fn main`, `println!` | Book 1.2 |
| let_mut | 1 | `let`, `let mut`, reassignment | Book 3.1 |
| shadowing | 1 | shadowing, including a change of type | Book 3.1 |
| int_types | 1 | i8–i64, u8–u64, isize/usize; suffixes, `_` separators, hex/octal/binary/byte literals | Book 3.2 |
| int_arith | 1 | + - * / % on ints; negative division and remainder | Book 3.2 |
| float_arith | 1 | f64 and f32 arithmetic and printing | Book 3.2 |
| bool_char | 1 | bool and char values, `&&`, `\|\|`, `!` | Book 3.2 |
| tuples | 1 | tuple construct, `.0` index, destructure, unit `()` | Book 3.2 |
| arrays | 1 | `[T; N]`, `[0; N]`, index, `.len()`, `for` over an array | Book 3.2 |
| functions | 1 | params, return values, expression bodies, early `return` | Book 3.3 |
| blocks | 1 | block expressions as values | Book 3.3 |
| compound_ops | 1 | `+=` and friends, bit ops, shifts | std |
| comparisons | 1 | `==`, `<`, etc. on ints, floats, chars, bools, tuples | Book 3.2 |
| const_items | 2 | `const` items, including expressions and arrays | Book 3.1 |
| casts_num | 2 | `as` between ints (truncation, sign), int↔float (saturating), `u8 as char`, `char as u32`, `bool as i32` | RBE 5.1 |
| overflow_panic | 2 | integer overflow panics (overflow checks on) | Book 3.2 |
| int_consts | 2 | `i32::MAX`, `u8::MIN`, `u64::MAX`, `usize::MAX` | std |
| type_inference | 2 | inference from later use (`Vec::new()` then push) | RBE 5.3 |
| array_by_value | 2 | arrays by value: `for x in [..]`, `[..].into_iter()`, `arr.map(..)`, `Default`, Debug of nested arrays | std (edition 2021) |
| static_items | 3 | `static` items (immutable) | Book 19.1 |
| type_alias | 3 | `type Km = i32;`, a generic alias | Book 19.3 |
| nested_fn | 3 | a fn declared inside a fn | RBE 9 |
| i128 | 4 | i128/u128 arithmetic and printing. **By design**: out of scope (the user's decision, 2026-12-01; G142 excluded) | std |

#### 2. control flow (`control/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| if_else | 1 | `if`/`else if`/`else` | Book 3.5 |
| if_expr | 1 | `if` as an expression in `let` | Book 3.5 |
| while_loop | 1 | `while` | Book 3.5 |
| for_range | 1 | `for` over `a..b`, `a..=b`, `(a..b).rev()` | Book 3.5 |
| loop_break | 1 | `loop` with `break`, `continue` | Book 3.5 |
| loop_value | 1 | `break value` out of `loop` | Book 3.5 |
| for_step | 2 | `(0..n).step_by(k)` | std |
| early_return | 2 | `return` from nested loops | Book 3.3 |
| labeled | 3 | labeled `break 'outer` and `continue 'outer` | Book 3.5 |
| labeled_block | 3 | `break 'a value` out of a labeled block | RBE 8.2 |

#### 3. ownership, borrowing, slices, lifetimes (`own/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| move_clone | 1 | move of a String, `.clone()` | Book 4.1 |
| copy_types | 1 | Copy types stay usable after assignment | Book 4.1 |
| refs | 1 | `&T` params, `&mut T` params, `*r` | Book 4.2 |
| array_slices | 1 | `&a[1..3]`, `&v[..]`, `&v[i..]`, slice params `&[T]` | Book 4.3 |
| str_slices | 1 | `&s[0..5]`, `&str` params taking `&String` | Book 4.3 |
| return_owned | 1 | return a String / Vec from a fn, ownership moves out | Book 4.1 |
| lifetime_fn | 2 | `fn longest<'a>(x: &'a str, y: &'a str) -> &'a str` | Book 10.3 |
| lifetime_struct | 2 | a struct holding `&'a str`, with an impl | Book 10.3 |
| static_str | 2 | `&'static str` return and constants | Book 10.3 |
| mut_ref_fields | 2 | `&mut` to a struct field, to a Vec element | Book 4.2 |

#### 4. structs and methods (`structs/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| basic | 1 | define, instantiate, field access, mutate | Book 5.1 |
| field_shorthand | 1 | field init shorthand | Book 5.1 |
| methods | 1 | `&self`, `&mut self`, `self` methods | Book 5.3 |
| assoc_fn | 1 | `Self::new` constructors, `Self` in an impl | Book 5.3 |
| derive_debug | 1 | `#[derive(Debug)]`, `{:?}` and `{:#?}` on a struct | Book 5.2 |
| nested | 1 | structs holding Vec, String and other structs | Book 5 |
| update_syntax | 2 | struct update `..other` | Book 5.1 |
| tuple_struct | 2 | tuple structs and newtypes, `.0` | Book 5.1 |
| unit_struct | 3 | unit-like struct with a trait impl | Book 5.1 |
| multi_impl | 3 | several `impl` blocks for one type | Book 5.3 |

#### 5. enums, match and patterns (`patterns/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| enum_unit | 1 | unit variants and `match` | Book 6.1 |
| enum_data | 1 | tuple and struct variants | Book 6.1 |
| option_match | 1 | `match` on Option | Book 6.2 |
| match_arms | 1 | `_`, `\|` alternatives, ranges `1..=5` | Book 6.2, 18.3 |
| if_let | 1 | `if let`, `if let ... else` | Book 6.3 |
| destructure | 1 | `let (a, b) = ..`, struct destructuring in `let` | Book 18.3 |
| enum_impl | 2 | `impl` block on an enum | Book 6.1 |
| match_guard | 2 | match guards `if` | Book 18.3 |
| while_let | 2 | `while let Some(x) = stack.pop()` | Book 18.1 |
| nested_enum | 2 | nested enum patterns (`Msg::Color(Color::Rgb(r, g, b))`) | Book 18.3 |
| match_tuple | 2 | `match (a, b)` on a tuple of values or enums | RBE 8.5 |
| match_ref | 2 | matching through `&` (default binding modes), `&x` patterns | Book 18.3 |
| match_str | 2 | `match s.as_str() { "a" => .. }` | std |
| char_ranges | 2 | `'a'..='z'` patterns | Book 18.3 |
| fn_param_pat | 2 | `fn f(&(x, y): &(i32, i32))` | Book 18.1 |
| ignore_rest | 2 | `..` in struct/tuple patterns, `_x` | Book 18.3 |
| let_else | 3 | `let Some(x) = .. else { return }` | RBE 8.6 |
| matches_macro | 3 | `matches!(x, A \| B)` | std |
| c_like_enum | 3 | discriminants `A = 1`, `as i32` | RBE 3.2 |
| binding_at | 3 | `n @ 1..=9`, `Some(x @ 5)` | Book 18.3 |
| slice_pat | 3 | `[first, .., last]`, `[x, rest @ ..]` | RBE 8.5 |
| ref_pat | 4 | `ref` and `ref mut` patterns | RBE 8.5 |

#### 6. String, &str and char (`str/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| string_build | 1 | `String::new`, `from`, `to_string`, `push_str`, `push` | Book 8.2 |
| string_concat | 1 | `+` and `format!` concatenation | Book 8.2 |
| len_empty | 1 | `len`, `is_empty`, `chars().count()` | Book 8.2 |
| chars | 1 | `for c in s.chars()`, `bytes()` | Book 8.2 |
| split_ws | 1 | `split_whitespace` | std |
| split | 1 | `split(',')`, `split(", ")`, collect to `Vec<&str>` | std |
| lines | 1 | `lines()` | Book 12.3 |
| trim | 1 | `trim`, `trim_start`, `trim_end` | std |
| parse | 1 | `parse::<i32>()`, `parse::<f64>()`, `parse::<u64>()`, errors | Book 2 |
| search | 1 | `contains`, `starts_with`, `ends_with`, `find`, `rfind` | std |
| compare | 1 | `==` across String/&str, `<`, sorting strings | std |
| join | 1 | `Vec<&str>` and `Vec<String>` `.join(", ")` | std |
| char_indices | 2 | `char_indices` | std |
| replace | 2 | `replace`, `replacen` | std |
| case | 2 | `to_uppercase`, `to_lowercase` | std |
| ascii_case | 2 | `to_ascii_uppercase`, `to_ascii_lowercase`, `eq_ignore_ascii_case` | std |
| splitn_once | 2 | `splitn`, `rsplit`, `split_once`, `rsplit_once` | std |
| strip | 2 | `strip_prefix`, `strip_suffix`, `trim_matches` | std |
| rev_collect | 2 | `chars().rev().collect::<String>()` | std |
| from_chars | 2 | `String` from `Vec<char>` and an iterator of chars or &strs | std |
| byte_slice | 2 | `&s[i..j]` by byte offsets, `is_char_boundary` | Book 8.2 |
| char_methods | 2 | `is_alphabetic`, `is_numeric`, `is_alphanumeric`, `is_whitespace`, `to_digit`, `is_ascii_digit` | std |
| char_arith | 2 | `(b'a' + 1) as char`, `c as u8 - b'0'`, `char::from_digit`, `char::from_u32` | std |
| escapes | 2 | escapes, raw strings `r"..."`, `r#"..."#` | Book 8.2 |
| string_mut | 2 | `insert`, `remove`, `pop`, `truncate`, `clear`, `retain` | std |
| repeat | 3 | `"ab".repeat(3)` | std |
| bytes_utf8 | 3 | `as_bytes`, `String::from_utf8`, `std::str::from_utf8` | std |
| byte_strings | 3 | `b"abc"` and `b'a'` | RBE 2.1 |
| char_to_string | 3 | `c.to_string()`, `String::from(c)`, `c.is_uppercase()` | std |
| matches_count | 3 | `s.matches("ab").count()`, `split_terminator` | std |
| cow | 4 | `Cow<str>` returned from a fn that sometimes allocates | std |

#### 7. Vec and slices (`vec/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| basics | 1 | `vec![]`, `Vec::new`, `push`, `pop`, `len`, index | Book 8.1 |
| get | 1 | `get(i)` returning Option | Book 8.1 |
| iterate | 1 | `for x in &v`, `&mut v`, `v` | Book 8.1 |
| repeat_init | 1 | `vec![0; n]`, `vec![vec![0; w]; h]` 2D grids | std |
| sort | 1 | `sort`, `sort_unstable`, `reverse` | std |
| contains | 1 | `contains`, `is_empty`, `first`, `last` | std |
| debug_print | 1 | `{:?}` of `Vec<i32>`, `Vec<String>`, `Vec<(i32, char)>` | Book 8.1 |
| sort_by | 1 | `sort_by(\|a, b\| b.cmp(a))`, `sort_by_key` | std |
| sort_float | 2 | `sort_by(\|a, b\| a.partial_cmp(b).unwrap())` | std |
| modify | 2 | `insert`, `remove`, `swap_remove`, `truncate`, `clear` | std |
| extend | 2 | `extend`, `extend_from_slice`, `append` | std |
| dedup_retain | 2 | `dedup`, `retain` | std |
| swap | 2 | `v.swap(i, j)` | std |
| concat_join | 2 | `concat()` and `join(&0)` on `Vec<Vec<T>>` | std |
| to_vec_clone | 2 | `to_vec`, `clone`, `Vec` equality | std |
| split_at | 2 | `split_at`, `split_first`, `split_last` | std |
| iter_pos | 2 | `iter().position`, `iter().rposition` | std |
| vec_of_structs | 2 | a Vec of structs, sorted by a field | std |
| max_min | 2 | `iter().max()`, `min()`, on ints | std |
| from_array | 2 | `Vec::from([..])`, `[..].into()` as a Vec, `Box<[T]>::from([..])` (G3) | std |
| eq_array | 2 | Vec, slice and array compared with array literals: `v == [..]`, `&[..][..] == v`, `&v[..] == [..]`, `assert_ne!` (G76, G3) | std |
| slice_to_array | 2 | `<[T; N]>::try_from(&slice)`, `slice.try_into()` into an array (G3) | std |
| binary_search | 3 | `binary_search` | std |
| windows_chunks | 3 | `windows(2)`, `chunks(3)`, `chunks_exact` | std |
| drain | 3 | `drain(..)`, `drain(1..3)` | std |
| capacity | 3 | `with_capacity`, `capacity`, `reserve` | std |
| fill | 3 | `fill`, `iter_mut` assignment | std |
| rotate | 3 | `rotate_left`, `rotate_right` | std |
| concat_arrays | 3 | `[[T; N]].concat()`, `Vec<[T; N]>` flatten, sort and dedup (G3) | std |
| splice_dedup_key | 4 | `dedup_by_key`, `splice`, `split_off` | std |

#### 8. formatting (`fmt/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| display_debug | 1 | `{}` and `{:?}` on the primitives and `&str` | Book 2 |
| inline_args | 1 | inline `{x}`, `{x:?}` | std |
| precision | 1 | `{:.2}` on floats | RBE 1.2 |
| print_eprint | 1 | `print!`, `eprintln!`, `eprint!` | Book 12.6 |
| debug_nested | 1 | `{:?}` of Option, tuples, nested Vecs, `&str` with escapes | RBE 1.2.1 |
| pretty_debug | 2 | `{:#?}` of nested structs and Vecs | Book 5.2 |
| width_align | 2 | `{:5}`, `{:>5}`, `{:<5}`, `{:^5}`, fill `{:*^9}` | RBE 1.2 |
| zero_pad | 2 | `{:05}`, `{:08.3}`, `{:+}` | RBE 1.2 |
| radix | 2 | `{:x}`, `{:X}`, `{:o}`, `{:b}`, `{:#x}`, `{:08b}` | RBE 1.2 |
| named | 2 | `{name}` with `name = ..` | RBE 1.2 |
| escape_braces | 2 | `{{` and `}}` | std |
| format_macro | 2 | `format!` into a String, `to_string()` | Book 8.2 |
| write_string | 2 | `write!`/`writeln!` into a String (`fmt::Write`) | std |
| display_impl | 1 | `impl fmt::Display`, used with `{}`, `to_string()`, `{:>10}` | Book 10.2 |
| positional | 3 | `{0} {1} {0}` | RBE 1.2 |
| width_arg | 3 | `{:>width$}`, `{:>1$}`, `{:.*}`, `{:.prec$}` | RBE 1.2 |
| float_edge | 3 | f64 and f32 printing edge cases (`0.1+0.2`, `1e21`, `-0.0`, inf, NaN) | std |
| display_pad | 3 | a Display impl using `f.pad`, `f.width()`, `f.alternate()` | std |
| exp | 4 | `{:e}`, `{:E}` | std |
| debug_impl | 4 | a manual `impl fmt::Debug` with `debug_struct` / `debug_list` | std |

#### 9. iterators (`iter/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| map_collect | 1 | `iter().map(..).collect::<Vec<_>>()` | Book 13.2 |
| filter | 1 | `filter`, then collect or count | Book 13.2 |
| sum_count | 1 | `sum`, `product`, `count` | Book 13.2 |
| enumerate | 1 | `enumerate` | Book 3.5 |
| range_map | 1 | `(0..n).map(..).collect()` | std |
| into_iter_mut | 1 | `iter()`, `into_iter()`, `iter_mut()` | Book 13.2 |
| chars_filter | 1 | `s.chars().filter(..).count()` | std |
| zip | 2 | `zip` | std |
| rev_skip_take | 2 | `rev`, `skip`, `take`, `step_by`, `chain` | std |
| fold | 2 | `fold` | std |
| any_all | 2 | `any`, `all` | std |
| find_position | 2 | `find`, `position`, `find_map` | std |
| max_by_key | 2 | `max_by_key`, `min_by_key`, `max_by`, `min_by` | std |
| filter_map | 2 | `filter_map` | std |
| flat_map | 2 | `flat_map`, `flatten` | std |
| collect_string | 2 | collect into `String` | std |
| collect_hashmap | 2 | collect into `HashMap` and `HashSet` | std |
| copied_cloned | 2 | `copied`, `cloned` | std |
| for_each | 2 | `for_each` | std |
| sum_float | 2 | `sum::<f64>()`, average | std |
| custom_iter | 2 | `impl Iterator for Counter`, used with adapters | Book 13.2 |
| iter_ref_sum | 2 | `iter().sum::<i32>()` over `&i32`, `max().unwrap()` deref | std |
| take_while | 3 | `take_while`, `skip_while` | std |
| peekable | 3 | `peekable`, `peek`, `next_if` | std |
| collect_result | 3 | `collect::<Result<Vec<_>, _>>()`, `collect::<Option<Vec<_>>>()` | RBE 18.6 |
| last_nth | 3 | `last`, `nth`, `nth_back` | std |
| partition_unzip | 3 | `partition`, `unzip` | std |
| cycle | 3 | `cycle().take(n)` | std |
| iter_fns | 4 | `iter::repeat`, `once`, `empty`, `from_fn`, `successors` | std |
| scan_inspect | 4 | `scan`, `inspect`, `map_while` | std |

#### 10. closures and fn pointers (`closures/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| basic | 1 | a closure capturing by reference, called | Book 13.1 |
| annotated | 2 | `\|x: i32\| -> i32 { .. }` | Book 13.1 |
| fnmut | 2 | an FnMut counter | Book 13.1 |
| move | 2 | `move` closures | Book 13.1 |
| generic_param | 2 | `fn apply<F: Fn(i32) -> i32>(f: F)`, `impl Fn` param | Book 13.1 |
| path_as_fn | 2 | `map(ToString::to_string)`, `map(i32::abs)`, `map(String::from)` | std |
| fnonce | 3 | `FnOnce` consuming a capture | Book 13.1 |
| return_box | 3 | returning `Box<dyn Fn(i32) -> i32>` | Book 19.5 |
| return_impl | 3 | returning `impl Fn(i32) -> i32` | Book 19.5 |
| struct_field | 3 | a struct with a generic closure field | Book 13.1 |
| fn_pointer | 3 | `fn(i32) -> i32` values, a table of them | Book 19.5 |
| vec_box_fn | 3 | `Vec<Box<dyn Fn(i32) -> i32>>` | Book 19.5 |

#### 11. Option and Result methods (`optres/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| unwrap_or | 1 | `unwrap_or`, `unwrap_or_default`, `unwrap_or_else` | std |
| is_some_ok | 1 | `is_some`, `is_none`, `is_ok`, `is_err` | std |
| option_map | 1 | `Option::map`, `and_then` | RBE 18.3 |
| option_more | 2 | `ok_or`, `filter`, `take`, `replace`, `as_ref`, `as_mut`, `get_or_insert_with` | std |
| option_combine | 2 | `map_or`, `zip`, `or`, `xor`, `is_some_and`, `flatten`, `copied` | std |
| result_map | 2 | `Result::map`, `map_err`, `and_then`, `ok()`, `err()` | RBE 18.4 |
| result_more | 2 | `unwrap_or_else`, `or_else`, `unwrap_or_default`, `is_ok_and`, `expect` | std |
| option_iter | 2 | `Option` in a `for`, `iter()`, `.into_iter().flatten()` | std |
| option_cmp | 3 | comparing Options, `Some(3) > None`, `max` of Options | std |
| question_option | 3 | `?` on Option in a fn returning Option | Book 9.2 |

#### 12. errors and panics (`errors/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| panic_msg | 1 | `panic!("x {}", y)` | Book 9.1 |
| unwrap_none | 1 | `unwrap()` on None, `expect` on Err | Book 9.2 |
| result_match | 1 | `match` on Result | Book 9.2 |
| question | 1 | `?` on Result | Book 9.2 |
| asserts | 1 | `assert!`, `assert_eq!`, `assert_ne!`, with messages | Book 11.1 |
| index_oob | 2 | index out of bounds panic | Book 9.1 |
| div_zero | 2 | division by zero panic | std |
| custom_error | 2 | an error enum with `impl Display` | RBE 18.5 |
| error_trait | 2 | `impl std::error::Error` | RBE 18.5 |
| box_dyn_error | 2 | `fn main() -> Result<(), Box<dyn Error>>` and `?` | Book 9.3 |
| question_from | 2 | `?` converting with `From` | Book 9.2 |
| main_result | 2 | `fn main() -> Result<(), String>` returning Err (exit 1) | Book 9.3 |
| parse_error | 2 | handling `ParseIntError` (`map_err`, Display of it) | Book 9.2 |
| unreachable_todo | 2 | `unreachable!`, `todo!`, `unimplemented!` | std |
| box_dyn_from | 2 | `?` from a user error, io::Error and ParseIntError into `Box<dyn Error>`; `format!(..).into()`; `Box<dyn Error + Send + Sync>` | Book 9.3, RBE 18.5 |
| main_box_err | 2 | `fn main() -> Result<(), Box<dyn Error>>` that returns Err (stderr "Error: ..", exit 1) | Book 9.3 |
| error_enum_from | 2 | an error enum implementing Error, `From` for two error types, `?` into it, `main() -> Result<(), AppError>` | RBE 18.5 |
| io_error_new | 2 | `io::Error::new(kind, msg)` and `io::Error::other`, from an `io::Result` fn (G156) | std::io::Error |
| main_io_result | 2 | `fn main() -> io::Result<()>` with `?`, returning an Os error (exit 1) | Book 9.3, std::io |
| fromstr_custom_err | 2 | `impl FromStr` with a custom `Err`, `?` inside it, `s.parse::<T>()?` | std::str::FromStr |
| expect_msg | 3 | `expect("msg")` panic message and location | Book 9.2 |
| error_chain | 3 | an error with `source()`, walked with `while let Some(s) = e.source()`, through `Box<dyn Error>` | RBE 18.5, std::error::Error |
| err_question_stmt | 3 | `Err(x)?;` and `None?;` as statements (G155) | older code, examples |
| refcell_panic | 4 | `RefCell` double `borrow_mut` panic | Book 15.5 |
| downcast | 4 | `e.downcast_ref::<T>()` and `is::<T>()` on `Box<dyn Error>` | std::error::Error |

#### 13. HashMap and HashSet (`hash/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| map_basic | 1 | `new`, `insert`, `get`, `contains_key`, `remove`, `len` | Book 8.3 |
| entry_count | 1 | `*map.entry(k).or_insert(0) += 1` word count | Book 8.3 |
| iterate_sorted | 1 | iterate, collect and sort the keys for printing | Book 8.3 |
| string_keys | 1 | `HashMap<String, i32>` looked up by `&str` | Book 8.3 |
| set_basic | 1 | `HashSet` `insert`, `contains`, `len`, dedup through a set | std |
| from_iter | 2 | `collect()` pairs into a HashMap, `HashMap::from([..])` | std |
| entry_more | 2 | `or_insert_with`, `or_default`, `and_modify` | std |
| get_mut | 2 | `get_mut`, `if let Some(v) = map.get_mut(..)` | std |
| keys_values | 2 | `keys`, `values`, `values_mut`, `into_iter` (summed, sorted) | std |
| group_vec | 2 | `HashMap<K, Vec<V>>` grouping with `entry().or_default().push` | std |
| set_ops | 2 | `union`, `intersection`, `difference`, `symmetric_difference` | std |
| struct_key | 2 | a `#[derive(Hash, PartialEq, Eq)]` struct as a key | Book 8.3 |
| tuple_key | 2 | `(i32, i32)` keys (grid coordinates) | std |
| from_array | 2 | `HashMap::from([(k, v), ..])`, `HashSet::from([..])` (G3) | std |
| retain | 3 | `retain`, `drain`, `extend` | std |
| array_key | 3 | arrays as keys: `HashMap<[i32; 2], _>`, `HashSet<[u8; 3]>` (Hash for [T; N], G3) | AoC-style grids |

#### 14. traits and generics (`traits/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| trait_impl | 1 | define a trait, implement it for a struct | Book 10.2 |
| default_method | 1 | trait default methods | Book 10.2 |
| generic_fn | 1 | `fn largest<T: PartialOrd + Copy>(list: &[T]) -> T` | Book 10.1 |
| generic_struct | 1 | `struct Point<T>` with `impl<T>` and `impl Point<f64>` | Book 10.1 |
| derive_clone_copy | 1 | `#[derive(Clone, Copy)]` | Book 5.2 |
| derive_eq | 1 | `#[derive(PartialEq, Eq)]`, `==` on structs and enums | Book C |
| impl_trait_arg | 2 | `fn notify(item: &impl Summary)` | Book 10.2 |
| multi_bounds | 2 | `T: Display + Clone`, `where` clauses | Book 10.2 |
| generic_enum | 2 | a generic enum of the user's own | Book 10.1 |
| derive_ord | 2 | `#[derive(PartialOrd, Ord)]`, sorting and comparing structs and enums | Book C |
| derive_default | 2 | `#[derive(Default)]`, `..Default::default()` | Book C |
| derive_hash | 2 | `#[derive(Hash)]` for use in a HashSet | Book C |
| impl_ord | 2 | a manual `impl Ord` + `PartialOrd`, used by `sort` | std |
| impl_partialeq | 2 | a manual `impl PartialEq` | std |
| from_into | 2 | `impl From<X> for Y`, then `.into()` and `Y::from` | RBE 6.1 |
| std_from | 2 | std's `From`: `String::from`, `i64::from(i32)`, `f64::from(i32)`, `u32::from(char)`, `.into()` | std |
| try_from | 2 | `u8::try_from(300)`, `i32::try_from(x)`, `impl TryFrom` | RBE 6.2 |
| from_str | 2 | `impl FromStr`, then `.parse::<MyType>()` | RBE 6.3 |
| assoc_type | 2 | a trait with an associated type | Book 19.2 |
| static_method | 2 | a trait fn without `self`, called as `T::make()` | Book 10.2 |
| dyn_ref | 2 | `&dyn Trait` params | Book 17.2 |
| dyn_box_vec | 2 | `Vec<Box<dyn Shape>>` | Book 17.2 |
| op_add | 2 | `impl Add for Point` | Book 19.2 |
| impl_drop | 2 | `impl Drop`, drop order at scope end | Book 15.3 |
| impl_display_generic | 2 | `impl<T: Display> Display for Wrapper<T>` | Book 10.2 |
| impl_on_vec | 2 | a user trait implemented for `Vec<T>`, `i32`, `str` | Book 10.2 |
| turbofish | 2 | `parse::<i32>()`, `collect::<Vec<_>>()`, `size_of::<T>()`, `f::<T>()` | std |
| ret_impl_iter | 2 | `fn evens() -> impl Iterator<Item = u32>` | Book 10.2 |
| supertrait | 3 | `trait B: A` and a default method calling A's | Book 19.2 |
| blanket_impl | 3 | `impl<T: Display> MyTrait for T` | Book 10.2 |
| assoc_const | 3 | associated consts in traits and impls | RBE 16.4 |
| op_more | 3 | `AddAssign`, `Neg`, `Mul<f64>`, `Sub`, `Index`/`IndexMut` | Book 19.2 |
| newtype | 3 | the newtype pattern for Display on `Vec<String>` | Book 19.2 |
| generic_trait | 3 | `trait Container<T>` with two impls | RBE 16.3 |
| impl_deref | 3 | `impl Deref` for a smart pointer of the user's own | Book 15.2 |
| as_ref | 3 | `fn f<S: AsRef<str>>(s: S)`, `Into<String>` params | std |
| dyn_generic_mix | 3 | a generic fn over `T: ?Sized + Trait` called with a `dyn` | std |
| impl_for_array | 3 | a user trait for `[T; N]`: `impl<T: Display, const N: usize> Tr for [T; N]` (G3) | std-style impls |
| impl_for_dyn | 3 | `impl Trait for dyn X` (Debug, a user trait) and a blanket impl over `T: ?Sized` (G133) | std-style impls |
| qualified_path | 4 | `<Dog as Animal>::name()`, `Trait::method(&x)` | Book 19.2 |
| phantom | 4 | `PhantomData` marker types | RBE 16.8 |
| default_generic | 4 | default generic params `trait Add<Rhs = Self>` of the user's own | Book 19.2 |
| inherent_dyn | 4 | an inherent `impl dyn X { .. }` block (by design, until revisited: dyn draft 3.4.1) | Reference (implementations) |

#### 15. numbers and math (`num/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| int_methods | 1 | `abs`, `pow`, `min`, `max`, `signum` | std |
| cmp_minmax | 1 | `std::cmp::min`, `max`, `a.cmp(&b)` with `Ordering` in a `match` | Book 2 |
| float_sqrt | 1 | `sqrt` | std |
| float_basic | 1 | `abs`, `powi`, `floor`, `ceil`, `round`, `trunc` | std |
| int_float_cast | 1 | `x as f64 / n as f64` averages | std |
| checked | 2 | `checked_*`, `saturating_*`, `wrapping_*`, `overflowing_*` | std |
| powf_trig | 2 | `powf`, `sin`, `cos`, `tan`, `atan2`, `exp`, `ln`, `log10`, `log2` | std |
| float_consts | 2 | `f64::consts::PI`, `E`, `f64::EPSILON`, `INFINITY`, `NAN`, `f64::MAX` | std |
| float_minmax | 2 | `f64::min`, `max`, `clamp`, `is_nan`, `is_finite` | std |
| clamp | 2 | `clamp` on ints | std |
| rem_euclid | 2 | `rem_euclid`, `div_euclid` | std |
| partial_cmp | 2 | `partial_cmp`, `total_cmp` on floats | std |
| ordering | 2 | `Ordering::then`, `then_with`, `reverse`, `cmp::Reverse` in a sort key | std |
| parse_radix | 2 | `i64::from_str_radix`, `u8::from_str_radix(.., 16)` | std |
| abs_diff | 2 | `abs_diff`, `unsigned_abs` | std |
| bits | 3 | `count_ones`, `leading_zeros`, `trailing_zeros`, `rotate_left`, `swap_bytes` | std |
| pow2 | 3 | `is_power_of_two`, `next_power_of_two` | std |
| float_misc | 3 | `hypot`, `to_degrees`, `to_radians`, `fract`, `signum`, `mul_add`, `cbrt` | std |
| int_assoc_fns | 3 | `i32::abs(x)`, `u32::max(a, b)`, `i32::pow(2, 3)` by path | std |
| wrapping_types | 3 | `std::num::Wrapping` | std |
| isqrt_ilog | 4 | `isqrt`, `ilog2`, `ilog10` | std |
| to_bytes | 4 | `to_le_bytes`, `from_be_bytes` | std |

#### 16. io, env, fs, process (`io/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| read_line | 1 | `io::stdin().read_line(&mut s)` | Book 2 |
| stdin_lines | 1 | `for line in io::stdin().lines()` | std |
| parse_input | 1 | parse whitespace-separated numbers from stdin | std |
| read_to_string | 2 | `io::read_to_string(io::stdin())`, `stdin().read_to_string(&mut s)` | std |
| bufread_lock | 2 | `stdin().lock().lines()` and `BufRead` | std |
| flush | 2 | `print!` then `io::stdout().flush()` | Book 2 |
| write_stdout | 2 | `writeln!(io::stdout(), ..)`, `stdout().lock()` | std |
| bufwriter | 2 | `BufWriter::new(stdout())` with `writeln!` | std |
| env_args | 2 | `env::args().collect::<Vec<String>>()`, `args().nth(1)`, `skip(1)` | Book 12.1 |
| process_exit | 2 | `std::process::exit(2)` | Book 12.3 |
| fs_rw | 2 | `fs::write`, `fs::read_to_string` | Book 12.2 |
| file_lines | 3 | `File::open` + `BufReader::new(f).lines()` | std |
| file_write | 3 | `File::create` + `write!`/`write_all` | std |
| fs_errors | 3 | a missing file: `ErrorKind::NotFound`, the error's Display | Book 9.2 |
| env_var | 3 | `env::var("HOME")` and its `Err` | Book 12.5 |
| path | 3 | `Path::new`, `PathBuf`, `join`, `extension`, `file_name` | std |
| open_options | 3 | `OpenOptions::new().append(true)`, `fs::create_dir`, `read_dir` | std |
| env_var_default | 3 | `env::var(..)` with a default (`unwrap_or_else`, `ok().and_then(parse)`), `env::var_os`, `set_var` then read (G110) | Book 12.5 |

#### 17. Box, Rc, RefCell, Cell, mem (`ptr/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| box_basic | 2 | `Box::new(5)`, `*b` | Book 15.1 |
| box_recursive | 2 | a recursive enum through Box (cons list, expression tree) | Book 15.1 |
| linked_list | 2 | `Option<Box<Node>>` linked list with `take()` | std |
| rc_basic | 2 | `Rc::new`, `Rc::clone`, `strong_count` | Book 15.4 |
| refcell | 2 | `RefCell` `borrow`, `borrow_mut` | Book 15.5 |
| rc_refcell | 2 | `Rc<RefCell<T>>` shared mutable state | Book 15.5 |
| mem_swap | 2 | `mem::swap`, `mem::replace`, `mem::take` | std |
| drop_early | 2 | `drop(x)` early, with a Drop impl | Book 15.3 |
| weak_tree | 3 | `Weak` parent pointers in a tree | Book 15.6 |
| cell | 3 | `Cell` `get`, `set` | std |
| box_tree | 3 | a binary tree `Option<Box<Node>>` insert and in-order walk | std |
| rc_graph | 3 | `Vec<Rc<RefCell<Node>>>` adjacency | std |
| size_of | 4 | `mem::size_of::<T>()` | std |

#### 18. other collections (`coll/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| btreemap | 2 | `BTreeMap` insert, get, sorted iteration, entry | std |
| vecdeque | 2 | `VecDeque` `push_back`, `push_front`, `pop_front` (a BFS) | std |
| btreeset | 3 | `BTreeSet` insert, iteration in order, `range` | std |
| binaryheap | 3 | `BinaryHeap` push and pop, `Reverse` for a min-heap (Dijkstra) | std |
| btree_range | 3 | `BTreeMap::range`, `first_key_value`, `last_key_value` | std |
| from_array | 3 | `BTreeMap::from`, `BTreeSet::from`, `VecDeque::from`, `BinaryHeap::from` on arrays (G3, G36) | std |
| linkedlist | 4 | `LinkedList` | std |

#### 19. modules and attributes (`modules/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| inline_mod | 2 | `mod m { pub fn f() }`, `m::f()` | Book 7.2 |
| use_paths | 2 | `use` of a module's items, nested `{a, b}`, glob `*` | Book 7.4 |
| use_enum_variants | 2 | `use Shape::*` / `use self::Dir::{Up, Down}` | RBE 3.2.1 |
| pub_fields | 2 | `pub struct` with private fields and a constructor | Book 7.3 |
| mod_file | 2 | `mod helper;` in a second file | Book 7.5 |
| attributes | 2 | `#[allow(dead_code)]`, `#[allow(unused)]`, `#[inline]`, `#[cfg(test)] mod tests` | RBE 17 |
| super_self | 3 | `super::` and `self::` paths | Book 7.3 |
| use_as | 3 | `use std::fmt::Result as FmtResult` | Book 7.4 |
| pub_crate | 3 | nested modules, `pub(crate)`, `pub use` re-export | Book 7.4 |
| cfg_macro | 3 | `cfg!(debug_assertions)`, `#[cfg(...)]` on fns | RBE 17.3 |

#### 20. macro_rules (`macros/`)

Out of scope (the user's decision, 2026-11-29): these 4 probes are
`//@ by-design:` and count as unsupported by design. Built-in macros stay
in their own areas.

| Probe | Rank | Item | Source |
|---|---|---|---|
| simple | 3 | a `macro_rules!` with one `$x:expr` arm | Book 19.5 |
| repetition | 3 | `$($x:expr),*` repetition (a `vec!`-like macro) | Book 19.5 |
| multi_arm | 3 | several arms, `ident`, `ty`, `tt` designators | RBE 17.1 |
| recursive | 4 | a recursive macro (`max!(a, b, c)`) | RBE 17.1.3 |

#### 21. advanced (`advanced/`)

| Probe | Rank | Item | Source |
|---|---|---|---|
| never_type | 3 | `continue`, `panic!` and `return` as match arm values; `-> !` fns | Book 19.4 |
| raw_ptr | 4 | `*const T` and `*mut T` deref in `unsafe` | Book 19.1 |
| unsafe_fn | 4 | `unsafe fn` and an `unsafe` block | Book 19.1 |
| static_mut | 4 | `static mut COUNTER` | Book 19.1 |
| extern_c | 4 | `extern "C" { fn abs(x: i32) -> i32; }` | Book 19.1 |
| union | 4 | a `union` | RBE |

#### 22. unsupported by design (`design/`)

Probed so they're ranked with the rest; each carries `//@ by-design:`,
except the three thread probes: threads came into scope on 2026-12-01, and
on 09073f40 (G245) their `by-design` lines were dropped. They keep their
names, so the history columns still line up.

| Probe | Rank | Item | Source |
|---|---|---|---|
| thread_spawn | 2 | `thread::spawn` and `join` | Book 16.1 |
| const_generic | 2 | `fn sum<const N: usize>(a: [i32; N])`, `impl<const N: usize>` | std |
| mpsc | 3 | `mpsc::channel` | Book 16.2 |
| arc_mutex | 3 | `Arc<Mutex<T>>` | Book 16.3 |
| instant | 3 | `std::time::Instant::now()`, `Duration` | std |
| async | 3 | `async fn` (no executor in std; probed as declared only) | Book 17 |
| command | 4 | `std::process::Command` | RBE 20.5 |

#### 23. threads (`threads/`)

Added on 72b1ba66 (2026-12-01), once threads came into scope (G236's
design; G240–G248). Real programs, beyond section 22's three Book probes.
Each prints only what doesn't depend on scheduling: results are joined,
sorted or counted.

| Probe | Rank | Item | Source |
|---|---|---|---|
| join_handles | 2 | spawn in a loop, `sleep`, join every handle | Book 16.1 |
| move_vec | 2 | a `move` closure takes a Vec into the thread | Book 16.1 (16-5) |
| channel_producers | 3 | cloned `Sender`s, `drop(tx)`, `for x in rx` | Book 16.2 (16-11) |
| mutex_counter | 3 | `Arc<Mutex<i32>>` over 10 threads; `{:?}` of a Mutex; `strong_count` | Book 16.3 (16-12, 16-15) |
| scope | 3 | `thread::scope` borrowing locals, shared and `mut` | std |
| static_atomic | 3 | `static` `AtomicUsize`/`AtomicBool`, `fetch_add`, `compare_exchange` | std |
| thread_pool | 3 | the Book's ThreadPool: `Box<dyn FnOnce() + Send>` jobs over `Arc<Mutex<Receiver>>`, Drop joins | Book 21.2–21.3 |
| condvar | 4 | `Condvar` wait until a flag is set | std |
| once_rwlock | 4 | `OnceLock` in a static, `RwLock`, `Barrier`, named threads | std |

## 2. The matrix

The class columns are for **plan head 72b1ba66** (2026-12-01), on all
**388 probes**: the 379, plus the 9 `threads/` probes added on 72b1ba66
(section 1, area 23). The history columns stay on the old 358 and the
379. It was run natively, in a heavy.sh slot. The results are
in `rsc/tests/coverage/results.tsv`.

**The tables are generated from the `.tsv` files** since f6ae0086, and
that corrected two columns: 0808d081 and 49dc1592's old-358 counts were
one too high (rank 2 and all; basics in 2.1). `basics/array_by_value` is
one of the 21 probes added after d4cd7ebe, not one of the old 358. The
379 counts were right.

The earlier heads are kept as works counts, on the old 358 (630d2355's
on all 379 too):
- e2644aa0, in `results-e2644aa0.tsv`, native (365/379);
- 09073f40, in `results-09073f40.tsv`, native (1c9af17d had the same
  class for every probe);
- 5273d62f, in `results-5273d62f.tsv`, native (e7e72177 and 870b4d3e had
  the same class for every probe);
- 06a96406, in `results-06a96406.tsv`, native (e88c478e, 52b4f7b0,
  04c7daf9, b27b345b and 934ff314 had the same class for every probe);
- f22f947e, in `results-f22f947e.tsv`, native (21c10ee1, 363df87b,
  b5171d0e, c648d38f and f03a0cc9 had the same class for every probe);
- e8a375d7, in `results-e8a375d7.tsv`, native (f6ae0086, 40cad54f, 1e904b7f
  and 8062fc82 had the same class for every probe; on e8a375d7
  `design/instant` gets past `Duration` (G141) and fails only at
  `Instant`, gap #36);
- 49dc1592, in `results-49dc1592.tsv`, native (4ce48f7f, 2570b9a9 and
  76fa1929 had the same class for every probe; on 76fa1929 only
  `design/const_generic`'s errors changed: it fails only at its struct,
  gap #17);
- 0808d081, in `results-0808d081.tsv`, native (5f46938e matched it probe for probe);
- ec4ef0c3, in `results-ec4ef0c3.tsv`, native;
- d43a3e19, in `results-d43a3e19.tsv`, native;
- e013d460, in `results-e013d460.tsv`, native;
- 0e5b5990, in `results-0e5b5990.tsv`, native;
- 630d2355, in `results-630d2355.tsv`, native;
- d4cd7ebe (batch 9b), in `results-d4cd7ebe.tsv`, native;
- 72919300, in `results-72919300.tsv`, native;
- b52272e4, in `results-b52272e4.tsv`, native;
- ddfacfec, in `results-ddfacfec.tsv`, native;
- 61fafed, in `results-61fafed.tsv`, Docker;
- c281289, in `results-c281289.tsv`, Docker.

**The 21 probes added after d4cd7ebe's run** joined the tables on
630d2355. Sections 2.1 and 2.2 still count the old 358 on their own, so
every head stays comparable:
- 17 for the idioms of batch 9b and 10: G3's `[T; N]` impls (9 probes),
  G110 `env::var` (1), G133 `impl Trait for dyn X` (1, plus the by-design
  inherent `impl dyn X`), and `Box<dyn Error>` chains (5, with #21);
- 4 after the error-idioms research: `errors/io_error_new` (G156),
  `main_io_result`, `fromstr_custom_err` (rank 2) and `err_question_stmt`
  (G155, rank 3).

**No preview since batch 6.** The coordinator asks for the head only,
under the Mac's load limit. The last preview, ddfacfec + std 13fa2e95 + sema
00681530 + codegen b6ad3631, matches b52272e4 probe for probe: the same
class and the same first error or difference for all 358. Everything it
showed has landed.

**Runner.** Since 2026-11-29 the programs run natively: the oracle and the
candidates under armrun (Unicorn), linked by the host-built cross tcc
(`rsc/harness/native.sh`, through `runner.sh`), with no Docker runs. On
ddfacfec, the native run matched the Docker run (qemu-arm) probe for
probe. A run takes about 30 seconds at `JOBS=3`. Each `.tsv` has each
probe's class, its first error and every other error rsc reported.

### 2.1 By area

Areas are in section 1.3's order, by commonness.

| Area | Probes (358) | works c281289 | works 61fafed | works ddfacfec | works b52272e4 | works 72919300 | works d4cd7ebe | works 630d2355 | works 0e5b5990 | works e013d460 | works d43a3e19 | works ec4ef0c3 | works 0808d081 | works 49dc1592 | works e8a375d7 | works f22f947e | works 06a96406 | works 5273d62f | works 09073f40 | works e2644aa0 | works (358) | Probes (all) | works | wrong | rejects (compiler) | rejects (std) | by design |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| basics | 22 | 20 | 20 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 21 | 23 | 22 | 0 | 0 | 0 | 1 |
| control | 10 | 9 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 0 | 0 | 0 | 0 |
| own | 10 | 9 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 0 | 0 | 0 | 0 |
| structs | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 0 | 0 | 0 | 0 |
| patterns | 22 | 19 | 21 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 0 | 0 | 0 | 0 |
| str | 31 | 8 | 18 | 20 | 20 | 24 | 25 | 26 | 26 | 30 | 30 | 30 | 30 | 30 | 30 | 31 | 31 | 31 | 31 | 31 | 31 | 31 | 31 | 0 | 0 | 0 | 0 |
| vec | 26 | 10 | 11 | 11 | 12 | 17 | 20 | 20 | 21 | 25 | 25 | 26 | 26 | 26 | 26 | 26 | 26 | 26 | 26 | 26 | 26 | 30 | 29 | 0 | 0 | 1 | 0 |
| fmt | 20 | 16 | 16 | 18 | 18 | 18 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | 0 | 0 | 0 | 0 |
| iter | 30 | 8 | 17 | 20 | 21 | 23 | 25 | 26 | 26 | 27 | 27 | 27 | 27 | 27 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | 0 | 0 | 0 | 0 |
| closures | 12 | 7 | 7 | 9 | 10 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 0 | 0 | 0 | 0 |
| optres | 10 | 3 | 5 | 6 | 7 | 8 | 8 | 9 | 9 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 0 | 0 | 0 | 0 |
| errors | 16 | 11 | 11 | 13 | 13 | 13 | 13 | 13 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 16 | 25 | 24 | 0 | 0 | 1 | 0 |
| hash | 14 | 9 | 12 | 12 | 12 | 12 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 14 | 16 | 16 | 0 | 0 | 0 | 0 |
| traits | 40 | 23 | 25 | 28 | 32 | 32 | 33 | 36 | 36 | 38 | 39 | 39 | 39 | 39 | 39 | 39 | 39 | 39 | 39 | 39 | 39 | 43 | 41 | 0 | 0 | 1 | 1 |
| num | 22 | 6 | 6 | 7 | 8 | 10 | 19 | 19 | 21 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 22 | 0 | 0 | 0 | 0 |
| io | 17 | 10 | 14 | 14 | 14 | 14 | 14 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 16 | 17 | 17 | 17 | 17 | 18 | 18 | 0 | 0 | 0 | 0 |
| ptr | 13 | 9 | 11 | 11 | 11 | 11 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 13 | 12 | 0 | 0 | 1 | 0 |
| coll | 6 | 0 | 0 | 0 | 0 | 0 | 3 | 3 | 3 | 4 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 7 | 7 | 0 | 0 | 0 | 0 |
| modules | 10 | 8 | 8 | 8 | 9 | 9 | 9 | 9 | 9 | 9 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 0 | 0 | 0 | 0 |
| macros | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 4 |
| advanced | 6 | 1 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 4 | 5 | 5 | 5 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 6 | 0 | 0 | 0 | 0 |
| design | 7 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 3 | 3 | 7 | 3 | 0 | 0 | 0 | 4 |
| threads | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 9 | 0 | 0 | 0 | 0 |
| **total** | **358** | **196** | **234** | **253** | **263** | **279** | **303** | **310** | **316** | **331** | **336** | **337** | **337** | **338** | **341** | **342** | **343** | **344** | **346** | **347** | **347** | **388** | **374** | **0** | **0** | **4** | **10** |

### 2.2 By rank

**The old 358**, every head:

| Rank | Probes | works c281289 | works 61fafed | works ddfacfec | works b52272e4 | works 72919300 | works d4cd7ebe | works 630d2355 | works 0e5b5990 | works e013d460 | works d43a3e19 | works ec4ef0c3 | works 0808d081 | works 49dc1592 | works e8a375d7 | works f22f947e | works 06a96406 | works 5273d62f | works 09073f40 | works e2644aa0 | works | wrong | rejects (compiler) | rejects (std) | by design |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 98 | 75 (77%) | 86 (88%) | 89 (91%) | 91 (93%) | 94 (96%) | 95 (97%) | 97 (99%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 0 | 0 | 0 | 0 |
| 2 | 155 | 82 (53%) | 102 (66%) | 112 (72%) | 118 (76%) | 126 (81%) | 138 (89%) | 141 (91%) | 145 (94%) | 149 (96%) | 150 (97%) | 151 (97%) | 151 (97%) | 151 (97%) | 151 (97%) | 151 (97%) | 151 (97%) | 151 (97%) | 152 (98%) | 152 (98%) | 152 (98%) | 0 | 0 | 2 | 1 |
| 3 | 82 | 35 (43%) | 41 (50%) | 46 (56%) | 48 (59%) | 53 (65%) | 60 (73%) | 62 (76%) | 63 (77%) | 70 (85%) | 72 (88%) | 72 (88%) | 72 (88%) | 72 (88%) | 73 (89%) | 73 (89%) | 74 (90%) | 75 (91%) | 76 (93%) | 77 (94%) | 77 (94%) | 0 | 0 | 0 | 5 |
| 4 | 23 | 4 (17%) | 5 (22%) | 6 (26%) | 6 (26%) | 6 (26%) | 10 (43%) | 10 (43%) | 10 (43%) | 14 (61%) | 16 (70%) | 16 (70%) | 16 (70%) | 17 (74%) | 19 (83%) | 20 (87%) | 20 (87%) | 20 (87%) | 20 (87%) | 20 (87%) | 20 (87%) | 0 | 0 | 0 | 3 |
| **all** | **358** | **196 (55%)** | **234 (65%)** | **253 (71%)** | **263 (73%)** | **279 (78%)** | **303 (85%)** | **310 (87%)** | **316 (88%)** | **331 (92%)** | **336 (94%)** | **337 (94%)** | **337 (94%)** | **338 (94%)** | **341 (95%)** | **342 (96%)** | **343 (96%)** | **344 (96%)** | **346 (97%)** | **347 (97%)** | **347 (97%)** | **0** | **0** | **2** | **9** |

**All 379**:

| Rank | Probes | works 630d2355 | works 0e5b5990 | works e013d460 | works d43a3e19 | works ec4ef0c3 | works 0808d081 | works 49dc1592 | works e8a375d7 | works f22f947e | works 06a96406 | works 5273d62f | works 09073f40 | works e2644aa0 | works | wrong | rejects (compiler) | rejects (std) | by design |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 98 | 97 (99%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 98 (100%) | 0 | 0 | 0 | 0 |
| 2 | 166 | 144 (87%) | 153 (92%) | 157 (95%) | 159 (96%) | 160 (96%) | 161 (97%) | 161 (97%) | 161 (97%) | 161 (97%) | 161 (97%) | 161 (97%) | 162 (98%) | 162 (98%) | 162 (98%) | 0 | 0 | 3 | 1 |
| 3 | 90 | 63 (70%) | 65 (72%) | 74 (82%) | 79 (88%) | 79 (88%) | 79 (88%) | 79 (88%) | 80 (89%) | 80 (89%) | 82 (91%) | 83 (92%) | 84 (93%) | 85 (94%) | 85 (94%) | 0 | 0 | 0 | 5 |
| 4 | 25 | 10 (40%) | 10 (40%) | 14 (56%) | 16 (64%) | 16 (64%) | 16 (64%) | 17 (68%) | 19 (76%) | 20 (80%) | 20 (80%) | 20 (80%) | 20 (80%) | 20 (80%) | 20 (80%) | 0 | 0 | 1 | 4 |
| **all** | **379** | **314 (83%)** | **326 (86%)** | **343 (91%)** | **352 (93%)** | **353 (93%)** | **354 (93%)** | **355 (94%)** | **358 (94%)** | **359 (95%)** | **361 (95%)** | **362 (96%)** | **364 (96%)** | **365 (96%)** | **365 (96%)** | **0** | **0** | **4** | **10** |

**All 388** (the 379 plus `threads/`; no history yet):

| Rank | Probes (all) | works | wrong | rejects (compiler) | rejects (std) | by design |
|---|---|---|---|---|---|---|
| 1 | 98 | 98 (100%) | 0 | 0 | 0 | 0 |
| 2 | 168 | 164 (98%) | 0 | 0 | 3 | 1 |
| 3 | 95 | 90 (95%) | 0 | 0 | 0 | 5 |
| 4 | 27 | 22 (81%) | 0 | 0 | 1 | 4 |
| **all** | **388** | **374 (96%)** | **0** | **0** | **4** | **10** |

### 2.3 Reading it

On the old 358:
- **Rank 1:** 75 of 98 work on c281289, then 86, 89, 91, 94, 95, 97 and
  98 (0e5b5990), and **all 98** since.
- **Rank 2:** 82 of 155, then 102, 112, 118, 126, 138, 141, 145, 149,
  150, 151 (from ec4ef0c3), then **152 (98%)**.
- **All probes:** 196, then 234, 253, 263, 279, 303, 310, 316, 331, 336,
  337, 337, 338, 341, 342, 343, 344, 346, then **347 (97%)**.

On all 379: rank 1 **98/98**, rank 2 **162/166**, all **365/379 (96%)**.
On all 388: rank 2 **164/168**, rank 3 **90/95**, all **374/388 (96%)**.

- **What 72b1ba66 brings:** no class change on the 379. **The 9 new
  `threads/` probes all work**, first run: the Book's ch16 listings
  (16-5, 16-11, 16-12, 16-15), its ch21 ThreadPool, `thread::scope`,
  static atomics, Condvar, OnceLock, RwLock, Barrier and named threads.
  Their output matches rustc's, Debug of `Mutex` and `RwLock` included.

**On e2644aa0** (r1 98/98, r2 162/166, all 365/379):

- **What e2644aa0 brings** (+1 over 09073f40, no drops): L's G246
  (`mpsc`: `channel`, `sync_channel`, `Sender`, `Receiver`, its iterators
  and errors; `Condvar`), so `design/mpsc` works. G247 (RwLock, Barrier,
  Once/OnceLock, park), G248, G255, G256, G257 and G262 in between changed
  no probe. **Every threads probe works now**; G249 (E0277 for `!Send`)
  is the one threads item left, deferred.
- **Left (4, all std):** rank 2's three `Box<[T]>`/`Box<str>` probes
  (`vec/from_array`, `ptr/box_basic`, `traits/std_from`, G149) and rank
  4's `errors/downcast` (Any, G178).

**On 09073f40** (r1 98/98, r2 162/166, all 364/379):

- **What 09073f40 brings** (+2 over 5273d62f, no drops): L's G245,
  `std::thread` (spawn, Builder, JoinHandle, scope, current, sleep) and
  `std::sync` (atomics, Arc/Weak, Mutex), on C's G244 runtime (contract
  3.5.7) and G240's armrun threads. Threads are in scope now, so the three
  thread probes lost their `//@ by-design:` lines:
  - `design/thread_spawn` (rank 2) and `design/arc_mutex` (rank 3) work;
  - `design/mpsc` (rank 3) is a std reject until L's G246 (`mpsc`,
    `Condvar`).

  By design drops from 13 to 10: const generics on structs, `Instant`,
  async, `Command`, inherent `impl dyn`, i128 and `macro_rules!` (4).
  G242 (const fn calls in statics), G243 (`Box<dyn FnOnce>` calls), G252–G254
  and the `--version` change in between changed no probe.

**On 5273d62f** (r1 98/98, r2 161/166, all 362/379):

- **What 5273d62f brings** (+1 over 06a96406, no drops): L's G171,
  `std::path` (`Path`, `PathBuf`, `Components`, Display) and `ffi::OsStr`,
  on S's G234 unsized newtype structs, so `io/path` works. G237
  (`size_of_val`), G238, G241 (Send/Sync as markers) and G250 in between
  changed no probe. G240 (armrun green threads, the first threads item,
  G236) is in too; the three thread probes stay by design until L's G245.

**On 06a96406** (r1 98/98, r2 161/166, all 361/379):

- **What 06a96406 brings** (+2 over f22f947e, no drops): L's G167
  (`env::set_var`, `remove_var`, `var_os`) and G170 (`fs::create_dir`,
  `create_dir_all`, `remove_dir`, `read_dir`), on C's G195 runtime calls,
  so `io/env_var_default` and `io/open_options` work.

**On f22f947e** (r1 98/98, r2 161/166, all 359/379):

- **What f22f947e brings** (+1 over e8a375d7, no drops): L's G144,
  `std::borrow::Cow` and `ToOwned`, so `str/cow` works. G210 (`TryFrom<Vec<T>>
  for [T; N]`), G206, G215 and G217 in between changed no probe.
- **i128/u128 are out of scope** (the user's decision, 2026-12-01):
  `basics/i128` is `//@ by-design:` now, so it counts as by design, not
  as a compiler reject. G142 is excluded. **No compiler rejects are
  left.**

**On f6ae0086** (r1 98/98, r2 161/166, all 358/379):

- **What f6ae0086 brings** (+3 over 49dc1592, no drops): L's G192,
  `cycle`, `scan`, `map_while`, `iter::successors` and `repeat_with`, so
  `iter/cycle` (rank 3), `iter/iter_fns` and `iter/scan_inspect` (rank 4)
  work, and `iter/` is 30 of 30. L held `Duration` (G141) and `fuse`
  (G212) back for memcheck headroom.
- **Still failing at rank 2** (3, all std): `vec/from_array`,
  `ptr/box_basic` and `traits/std_from`, all `Box<[T]>`/`Box<str>`
  (G149).

**On 49dc1592** (r1 98/98, r2 161/166, all 355/379):

- **What 49dc1592 brings** (+1 over 0808d081, no drops): S's G176, a
  minimal `union` of Copy fields, so `advanced/union` works. The one
  compiler reject left is i128 (G142, deferred). In between, 5f46938e
  (C's G202 and G200, S's G196) changed no probe.

**On 0808d081** (r1 98/98, r2 161/166, all 354/379):

- **What 0808d081 brings** (+1 over ec4ef0c3, no drops): L's G158,
  `[T; N]::map` as the prelude trait `ArrayMapExt`, so
  `basics/array_by_value` works. `std::array::from_fn` is split off,
  after S's G209 (const parameters on fns).

**On ec4ef0c3** (r1 98/98, r2 160/166, all 353/379):

- **What ec4ef0c3 brings** (+1 over d43a3e19, no drops): L's
  `Iterator::rposition` (G138's rest, after S's G189), so `vec/iter_pos`
  works. G207, filed for it on d43a3e19, was a duplicate.

**On d43a3e19** (r1 98/98, r2 159/166, all 352/379):

- **What d43a3e19 brings** (+9 over e013d460, no drops), mostly S's
  batch:
  - G169 `static mut`, G168 `cfg!`, G177 multi-segment qualified paths
    (`<i32 as std::str::FromStr>::from_str`), G133 `impl Tr for dyn X`,
    G155 `Err(x)?;`.
  - G36's `From<[T; N]>` for VecDeque, BTreeSet, BTreeMap and BinaryHeap
    (compiler-known), so `coll/` is 7 of 7.
  - G197 with G76-S: the slice comparisons, so `vec/eq_array` works.
- **Compiler rejects left** (2, rank 4): union (G176, by design
  recommended) and i128 (G142, deferred).

**On e013d460** (r1 98/98, r2 157/166, all 343/379):

- **What e013d460 brings** (+17 over 0e5b5990, no drops), mostly L's
  batch:
  - G166 `rotate_left`/`right`, `shrink_to_fit`, `splice`; G160 `concat`
    of arrays; G159 Hash for arrays; G163 `Extend<&T>`; G161
    `AsRef<[T]>` for arrays; G173 `as_mut_ptr` and
    `slice::from_raw_parts_mut`.
  - G165 `split_terminator`/`match_indices`, and G138's `replacen`,
    `rsplit_once`, `partition` and `unzip`.
  - G164 `is_ok_and`/`is_err_and`; G162's `From<char> for String` (the
    inherent `String::from` gone), so `str/char_to_string` works and
    `traits/std_from` is down to `Into<Box<str>>` (G149).
  - G174 LinkedList, G172 Wrapping, G175 PhantomData.
- **Every gap has an item.**
- **No crashes, no wrong outputs.**
- **The class split is a heuristic.** classify.py calls a missing method,
  trait impl or std path "std". The owners in section 3 are checked by
  hand.
- **Cascades.** A missing method can cause later errors in the same probe.
  These are left out of section 3. A fix can also expose the next error,
  as G83 did for the `cfg!` macro (#33).
- **How to rerun:**
  - `HEAVY_LABEL=A ~/.cache/rsc-heavy/heavy.sh rsc/tests/coverage/run.sh`
    for the head.
  - `RSC_TREE=DIR/rsc RESULTS=results-preview` for another tree.
  - `python3 rsc/tests/coverage/gaps.py [DIR [NAME]]` for the weighted
    error keys.
  - `python3 rsc/tests/coverage/tables.py --write` regenerates 2.1 and
    2.2's tables (first copy the previous head's results.tsv to
    `results-HEAD.tsv` and add HEAD to its HIST list).

## 3. The top 30 gaps

The list was ranked on c281289's preview, and the numbers never change
or get reused.
- A row whose fix reaches a plan head leaves the table for section 3.2.
- Newly found or newly exposed gaps are added at the end, from #31 on.
- The Status column gives each row's state on plan head d4cd7ebe, and
  on 630d2355 or 0e5b5990 where it changed. The Items column names the queue items
  (`~/.cache/rsc-queue/items/`) that cover the row's open parts.

**How it's ranked:** commonness × effort.
- **Commonness** is the gaps.py weight: the probes a gap blocks, at 8, 4, 2
  or 1 for rank 1, 2, 3 or 4. It's adjusted by hand where one probe
  stands for an idiom that's far more common than one item, such as `let
  n: i32 = s.parse()?`.
- **Effort** is the size: S (small, under a day), M (medium), L (large).
- **False rejects** move up.
- **By-design items** (const generics, `Instant`, `Command`) are ranked
  like the rest, as asked, and marked by design.

**Owners:** S = sema, B = borrowck, C = codegen/runtime, L = std-lite.
They're my best guess, except where a G number already routes the gap.
The coordinator routed every row of the list on 2026-11-29: the G
numbers are in the Gap column, and the owners of routed rows are the
coordinator's.
"Planned" means a docs/rsc-m6-plan.md item covers it.

**Columns:** Probes is the count blocked on c281289 (or, for #31 on, on
ddfacfec; for #37 on, the batch 9b probes on d4cd7ebe), with rank-1
probes in brackets.

| # | Gap | Minimal repro | Class | Owner | Size | Probes (r1) | Status | Items | Note |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 9 | slice methods: `windows`, `chunks`, `chunks_exact`, `is_sorted` and `get(a..b)` (**G60**), `binary_search_by`, `partition_point`, `rotate_left`/`right`, `drain`, `splice`, `dedup_by_key`, `shrink_to_fit`, `into_boxed_slice`, `as_mut_ptr` | `fn main() { println!("{}", [1, 2, 3].windows(2).count()); }` | std | L | S–M | 9 (2) | partly: everything listed is in (e013d460) but `into_boxed_slice` | G149 (`into_boxed_slice`) | `windows`/`chunks` are everyday Advent-of-Code tools. `get(range)` needs SliceIndex |
| 17 | const generics, **by design for now** | `fn sum<const N: usize>(a: [i32; N]) -> i32 { a.iter().sum() }` | by design | S + C | L | 1 (0) | partly (76fa1929): const parameters on impls (G3, G153) and on fns (**G209**: `fn sum<const N: usize>`, turbofish) are in; on structs (`struct Buf<const N: usize>`) by design | by design (structs); G209, G153 | rank 2. **G3** (plan 3.9, batch 10) was the minimal part: `const N: usize` on impls only, for std's `[T; N]` impls (gap #37). G209 added fns, for `std::array::from_fn`. `design/const_generic` now fails only at its const-generic struct
| 18 | std conversions: **G85** (`TryFrom`/`TryInto` from the 2021 prelude, `From<char> for String`, `from_utf8`); `char::from_u32` (**G41**); `from_str_radix` (**G54**); and `Into<Vec<u8>>`/`Box<str>`/`Option<T>` | `fn main() { println!("{:?}", u8::try_from(300i32).is_err()); }` | std | L | S | 4 (0) | partly: all of it is in (e013d460) but `Into<Box<str>>` | G149 (`Box<str>`) | |
| 36 | `std::time::Instant` / `Duration`, **by design for now** | `fn main() { let t = std::time::Instant::now(); println!("{}", t.elapsed().as_secs() < 60); }` | by design | L + C (a clock call) | S–M | 1 (0) | partly (e8a375d7): `Duration` is in (G141); `Instant` by design | by design (`Instant`) | rank 3. The highest by-design item after const generics (#17). `design/instant` now fails only at `Instant::now()` |
| 37 | **G3**: std's `[T; N]` impls: `Vec/VecDeque/HashMap/BTreeMap/BinaryHeap::from([..])`, `Box<[T]>::from`, `Hash` for arrays, `Vec<T> == [T; N]` and `&[T] == [T; N]` (G76), `[[T; N]].concat()`, `<[T; N]>::try_from(&[T])`, `array.map`, and user `impl<const N: usize> Tr for [T; N]` | `use std::collections::HashSet; fn main() { let s: HashSet<[i32; 2]> = [[0, 0]].into_iter().collect(); println!("{}", s.len()); }` → "`[i32; 2]: Hash` is not satisfied" | compiler + std | S (G3) + L | M | 8 (0), batch 9b probes | partly: G3, `HashMap::from`/`HashSet::from`, Hash, `concat` and `try_from(&[T])` (e013d460), the slice comparisons (G197, G76-S) and `From<[T; N]>` for VecDeque/BTreeSet (G36) (d43a3e19), and `arr.map` (G158, 0808d081) are in; `Box<[T]>::from` is open | G149 (`Box<[T]>`) | probes: `vec/from_array`, `eq_array`, `slice_to_array` (rank 2), `concat_arrays`, `hash/array_key`, `coll/from_array`, `traits/impl_for_array` (rank 3), `basics/array_by_value` (rank 2, `arr.map`) |

### 3.1 Wrong output

| # | Gap | Repro | Owner | Size |
|---|---|---|---|---|
| W1 (**G57**), **closed on d4cd7ebe** | No niche layout for Option. `size_of::<Option<Box<i32>>>()` is 8 (rustc: 4). `Option<&T>` is the same; `Option<bool>` is 2 (rustc: 1); `Option<char>` is 8; `Option<Vec<T>>` and `Option<String>` are 16 (rustc: 12). Wrong through 72919300; on d4cd7ebe all of these match rustc (section 2.3) | `fn main() { println!("{}", std::mem::size_of::<Option<Box<i32>>>()); }` | C, plan 3.10 (C 3287f5a9) | M |
| W2 (**G65**), **resolved on 72919300** (reverted), **closed on 630d2355** (the full G65: `str/case` works) | `str::to_uppercase`/`to_lowercase` mapped ASCII only. `"Hello, Wörld!".to_uppercase()` gives `HELLO, WöRLD!` (rustc: `HELLO, WÖRLD!`), and `"ß".to_uppercase()` gave `ß` (rustc: `SS`). **On plan head b52272e4 only** (std 13fa2e95; on ddfacfec it was a reject) | probe `str/case`, **G65's acceptance test**. It's a reject again on 72919300 (the revert). It now also checks final sigma (`"ΟΔΟΣ ΣΑΣ".to_lowercase()` is `οδος σας`, with ς), `"İ".to_lowercase()` expanding to 2 chars, and titlecase `ǅ` → `Ǆ` | L. **Decided:** revert the ASCII-only methods on rsc6/std, so the call is rejected again (done in 72919300). Then the full G65, with core's Unicode tables (decision (c), disk cost only), after C's F0a. It counted as wrong on b52272e4 | M |

Only `size_of` showed it in output, so it was rank 4 as output. As memory it
mattered more: each `Option<Box<Node>>` link in a list or tree was twice the
size, on the board's heap, and nullable pointers didn't have rustc's ABI.
**Section 3.1 has no open rows on d4cd7ebe.**

### 3.2 Fixed

**On plan head 72b1ba66 (since e2644aa0).** No change on the 379; nine
`threads/` probes added, all working.

**On plan head e2644aa0 (since 09073f40).** No row retired: `mpsc`
(G246) was below the list (3.3).

**On plan head 09073f40 (since 5273d62f).** No row retired: threads were
by design, outside the list (3.3).

**On plan head 5273d62f (since 06a96406).** No row retired: `Path`
(G171) was below the list (3.3).

**On plan head 06a96406 (since f22f947e).** Row #35 is retired:
- **#35 G110/G167**, `env::var` and the rest: `var_os`, `set_var` and
  `remove_var` (G167, on C's G195 runtime calls).
- **Not in the list:** G170's `fs::create_dir`, `read_dir` (3.3).

**On plan head f22f947e (since e8a375d7).** No row retired: `Cow` (G144)
was below the list (3.3). i128 is by design now (2026-12-01).

**On plan head e8a375d7 (since f6ae0086).** No class changed. Partial
fixes: L's G141 `Duration` (#36: only `Instant` is left), and G211
`std::array::from_fn` (#37, no probe uses it).

**On plan head f6ae0086 (since 76fa1929).** Row #10 is retired:
- **#10 G138/G192**, the Iterator adapters: `cycle`, `scan`, `map_while`,
  `successors` and `repeat_with` were the last open ones (with
  `rposition` on ec4ef0c3).

**On plan head 76fa1929 (since 49dc1592).** No class changed. Partial
fix: G209, const parameters on fns (#17). Only `design/const_generic`'s
struct is still rejected.

**On plan head 49dc1592 (since 0808d081).** No row retired: union was
G176, outside the list.

**On plan head 0808d081 (since ec4ef0c3).** No row retired.
- **Partial fixes:** `arr.map` (#37, G158).

**On plan head ec4ef0c3 (since d43a3e19).** No row retired.
- **Partial fixes:** `rposition` (#10).

**On plan head d43a3e19 (since e013d460).** Rows #8, #22, #23, #32, #33
and #38 are retired:
- **#8** G76 (G197 with G76-S: `&s[..] == v`, `v[1..] == [..]`);
  **#22** and **#23** G36's `From<[T; N]>` for VecDeque and BTreeSet;
  **#32** G169 `static mut`; **#33** G168 `cfg!`; **#38** G133 `impl Tr
  for dyn X` (the inherent `impl dyn X` stays by design,
  `traits/inherent_dyn`).
- **Partial fixes:** the slice comparisons and `From<[T; N]>` (#37).
- **Not in the list:** G177 multi-segment qualified paths
  (`traits/qualified_path`), G155 `Err(x)?;` (`errors/err_question_stmt`).

**On plan head e013d460 (since 0e5b5990).** Rows #14, #15, #31 and #34
are retired:
- **#14** G164 `is_ok_and`/`is_err_and`; **#15** G40's `split_terminator`,
  `match_indices` (G165), `replacen` and `rsplit_once` (G138); **#31**
  G163 `Extend<&T>` for Vec; **#34** G161 `AsRef<[T]>` for arrays.
- **Partial fixes:** `rotate_*`, `splice`, `shrink_to_fit`, `as_mut_ptr`
  (#9); `partition`, `unzip` (#10); `From<char> for String` and the
  other Intos but `Box<str>` (#18); Hash and `concat` for arrays (#37).
- **Not in the list:** G174 LinkedList, G172 Wrapping, G175 PhantomData,
  `slice::from_raw_parts_mut` (G173).

**On plan head 0e5b5990 (since 630d2355).** Rows #20 and #21 are
retired:
- **#20** `f64::consts` (L-consts), the last of the float and int
  methods.
- **#21 G157**, `std::error::Error` and `Box<dyn Error>`; with G156's
  `io::Error::new`. Only `errors/downcast` (rank 4) is left: it needs
  Any/TypeId (G178).
- **Partial fixes:** G76-L, tier 1 (#8: `assert_eq!(vec, [..])`, rank 1
  is complete); G152 `<[T; N]>::try_from(&[T])` (#37).

**On plan head 630d2355 (since d4cd7ebe).** Row #4 is retired:
- **#4 G65**, Unicode case conversion: `to_uppercase`/`to_lowercase` on
  str, String and char, with final sigma and the expanding cases.
- **Partial fixes:** G110 `env::var` (#35); G3's user impls on `[T; N]`
  (#37); `AsRef<str>` and `AsRef<[T]>` for Vec through generic bounds
  (#34, only arrays are left).

**On plan head d4cd7ebe (since 72919300).** Rows #7, #16, #24, #25 and
#27 are retired, and W1 is closed:
- **#7 G84** float math (libm); **#16** `zip(1..)` and `drain(..)`;
  **#24 G78** set operations, `HashMap::retain`, `HashSet::drain`; **#25
  G79** `BinaryHeap`; **#27 G81** the Formatter API; **W1 G57** the
  niche layout.
- **Partial fixes:**
  - `binary_search_by`, `partition_point`, `drain` (#9);
  - `TryFrom`/`TryInto` (#18);
  - every float and int method in #20 (only `f64::consts` is left);
  - `BTreeMap`/`BTreeSet` (#23);
  - `make_ascii_uppercase` (#4).

**On plan head 72919300 (since b52272e4).** Rows #3, #5 and #12 are
retired:
- **#3** `cmp::Reverse` (`then_with` was already in); **#5 G50** bool and
  char `FromStr` (the float one was already in); **#12** `dyn Trait`
  (3.4): `&dyn`, `Box<dyn Trait>` in a Vec, `Box<dyn Fn>`. `Box<dyn
  Error>` still waits on `std::error::Error` (#21).
- **Partial fixes:**
  - G60 `get(range)` and `is_sorted`, `windows`/`chunks`/`chunks_exact`,
    `dedup_by_key` (#9);
  - `flatten`, `max_by`/`min_by`, `inspect`, G87 `Iterator::eq`, G64
    `next_if`, G43 `iter::once`/`repeat`/`empty`, `from_fn` (#10);
  - `Option::flatten` (#14);
  - G25 closure patterns and G67 `trim_*_matches` (#15).
- **Reverted:** the ASCII-only `to_uppercase`/`to_lowercase` (W2 → #4, as
  decided). 4 probes that worked with ASCII text are rejects until G65.

**On plan head b52272e4 (since ddfacfec).** Rows #26, #28 and #30 are
retired:
- **#26 G80** fn pointers; **#28 G82** trait associated consts; **#30**
  `impl` inside fn bodies.
- **Partial fixes:** G42 `then_with` (#3); G54 `from_str_radix` (#18).
- **Also:** `to_uppercase`/`to_lowercase`, ASCII only (#4). That's W2, a
  wrong output, and it's being reverted in the next batch (rejected
  again until the full G65 lands).

**On plan head ddfacfec (since 61fafed).** Rows #1, #2, #6, #11, #13, #19
and #29 are retired:
- **#1 G38** `join`/`concat`; **#2 G73** `for m in &["x"]`; **#6 G75** `?`
  through From; **#11 G53** collect into `Result<Vec<_>, _>`; **#13 G35**
  return-position `impl Trait`; **#19 G77** patterns in fn parameters;
  **#29 G83** `#[cfg]` on items (the `cfg!` macro it exposed is #33).
- **Partial fixes:**
  - G50's float `FromStr` (#5);
  - G39 `as_deref` and `Option<&T>::cloned` (#14);
  - `find_map` (#10);
  - `str::matches` (#15);
  - G41 `char::from_u32` (#18);
  - `VecDeque` (#22).
- **Not in the list:** G37 u8 ASCII methods; the raw-pointer methods
  `add`, `offset`, `is_null`.

**On plan head 61fafed (since c281289):**
- **str iteration and splitting (3.7.1):** `chars`, `bytes`,
  `char_indices`, `split`, `split_whitespace`, `lines`, `splitn`, `rsplit`,
  `split_once`. Char patterns in `contains`/`find`. `replace`,
  `strip_prefix`/`strip_suffix`, `String::retain`, `String::from_utf8`,
  `str::from_utf8`. On c281289, these blocked 36 probes, nine of them
  rank 1.
- **`a..=b` as a value (3.7.4).**
- **Most Option/Result combinators (3.7.2).**
- **`split_first`, `split_last`, `split_at_mut`; `mem::take`; `extern "C"`
  (3.8).**

### 3.3 Below the list

In rough order. Each one blocks a single rank-3 or rank-4 probe, or is by
design.
- **`Path`/`PathBuf`** (L, M): in (G171 on S's G234 unsized newtypes, 5273d62f).
- **`OpenOptions`, `fs::create_dir`, `read_dir`** (L+C, M): in (G170 on C's G195, 06a96406).
- **`std::num::Wrapping`** (L, S): in (G172, e013d460).
- **`Cow`** (L, M): in (G144, f22f947e).
- **`PhantomData`** (L+S, S): in (G175, e013d460).
- **`LinkedList`** (L, M): in (G174, e013d460).
- **i128/u128, by design**: out of scope (the user's decision, 2026-12-01; G142 excluded).
- **`union`** (S+C, M): a minimal one is in (G176, 49dc1592).
- **Qualified paths `<T as Trait>::f`** (S, M): in (G177, d43a3e19).
- **`std::process::Command`, by design** (rank 4).
- **The inherent `impl dyn X {}`, by design until revisited** (dyn draft
  3.4.1; rank 4, `traits/inherent_dyn`).
- **Threads** (in scope since 2026-12-01: G236's design, `~/.cache/rsc-share/threads-design/`, items G240–G249): `thread::spawn`/`join` and `Arc<Mutex<T>>` are in (G245, 09073f40), and `mpsc` (G246, e2644aa0). Only G249, E0277 for `!Send`/`!Sync`, is left (deferred).
- **By design, all of them rank 3–4:** async,
  and `macro_rules!` (out of scope, decided 2026-11-29; its 4 probes carry
  `//@ by-design:`).
- **G33 and G34** (a const array length in a type alias; an `as` cast's
  target leaking into operand inference) didn't show up in any probe.
  Both are in 61fafed now.

- **`slice::from_raw_parts_mut`, `as_mut_ptr`** (L, S): in (G173, e013d460).

### 3.4 Items filed from the 630d2355 run

Each failing probe's gap now has a queue item. These 21 had none, and
were filed on 2026-11-30 (status `new`, for the coordinator to triage).
Each repro, rustc's output and rsc's errors are in
`~/.cache/rsc-share/coverage-630d2355/`.

| Item | Owner | Rank | Probes | Gap |
|---|---|---|---|---|
| G158 | L | 2 | basics/array_by_value | [T; N]::map and std::array::from_fn (g3-gaps d01/d02; after G153's N as a value) |
| G159 | L | 3 | hash/array_key | Hash for [T; N] (HashSet<[i32; 2]>, HashMap<[u8; 3], _>) |
| G160 | L | 3 | vec/concat_arrays | [[T; N]]::concat() / join (SliceConcatExt over arrays) |
| G161 | L | 3 | traits/as_ref | AsRef<[T]> for [T; N] (AsRef<str> and AsRef<[T]> for Vec already work; old G70) |
| G162 | L | 2 | traits/std_from str/char_to_string | From<char> for String, Into<Vec<u8>> / Into<Box<str>> for &str, From<T> for Option<T> (old G85 rest) |
| G163 | L | 2 | vec/extend | Extend<&T> for Vec (v.extend(slice.iter()), v.extend(&other)) (old G107) |
| G164 | L | 2 | optres/result_more | Result::is_ok_and / is_err_and |
| G165 | L | 3 | str/matches_count | str::split_terminator and match_indices (the rest of old G40 after G138's replacen/rsplit_once) |
| G166 | L | 3 | vec/rotate vec/capacity vec/splice_dedup_key | Vec/slice rotate_left/rotate_right, shrink_to_fit, splice |
| G167 | L | 3 | io/env_var_default | env::var_os, set_var, remove_var (old G110 rest; env::var works) |
| G168 | S | 3 | modules/cfg_macro | the cfg!(..) macro (old G109): fold to a bool from the same table #[cfg] uses |
| G169 | S | 4 | advanced/static_mut | static mut (old G108): read/write inside unsafe |
| G170 | L | 3 | io/open_options | fs::OpenOptions (append), fs::create_dir, fs::read_dir |
| G171 | L | 3 | io/path | std::path::Path / PathBuf (file_name, extension, parent, join, push, display) |
| G172 | L | 3 | num/wrapping_types | std::num::Wrapping (Add/Sub/Mul, Display) |
| G173 | L | 4 | advanced/unsafe_fn | slice::as_mut_ptr and std::slice::from_raw_parts(_mut) |
| G174 | L | 4 | coll/linkedlist | std::collections::LinkedList |
| G175 | L | 4 | traits/phantom | std::marker::PhantomData |
| G176 | S | 4 | advanced/union | union (declare, write a field, read in unsafe) |
| G177 | S | 4 | traits/qualified_path | qualified paths <Type as Trait>::f (disambiguating assoc fns, Book 19.3) |
| G178 | S | 4 | errors/downcast | Any / TypeId for Box<dyn Error>::downcast_ref / is (gap21-error leaves it out; by design until Any) |

### 3.5 Already working

These are worth knowing before anyone files them as gaps.
- **The language:** shadowing, labeled loops and labeled blocks, slice
  patterns, `@` bindings, `matches!`.
- **Traits and generics:** derive (Debug, Clone, Copy, PartialEq, Eq,
  PartialOrd, Ord, Default including `#[default]`, Hash), `impl Add`,
  blanket impls,
  supertraits, generic traits, default generic params, `impl Deref`,
  `impl Drop` and drop order.
- **Closures:** FnMut, FnOnce and move closures, closures in struct fields,
  `impl Fn` and `impl Into<String>` parameters.
- **Smart pointers:** `Rc`/`Weak` trees, `Rc<RefCell<..>>` graphs, `Cell`.
- **io:** stdin `read_line` and `lines()`; `BufWriter`; `writeln!` to
  stdout and to Files; `File::open` + `BufReader::lines`; `ErrorKind`
  matching; `env::args`; `process::exit`; `read_to_string`,
  `lock().lines()` and `fs::read_to_string` (since 61fafed).
- **fmt:** width, fill, alignment, `+`, `#x`/`#b`, `{:e}`, named,
  positional and `$` arguments, `{:#?}`, and the float edge cases.
- **HashMap and HashSet,** apart from gap 24.
- **Panics:** messages, `expect`, the RefCell double borrow, overflow, and
  division by zero, each with the oracle's location.
