# rsc coverage: what common Rust does rsc handle?

Owner: worker A (M6 coverage audit), branch `rsc6/coverage`. The probes,
the runner and the raw results are in `rsc/tests/coverage/`
([README](../rsc/tests/coverage/README.md)).

This note answers "what common Rust does rsc still not handle?" with a list,
so the gaps can be worked as a list. It has three parts:

1. **The checklist** (section 1): common Rust usage, ranked by how common it is.
2. **The matrix** (section 2): each probe's result, counted by area, on
   the plan head and on a preview merge of the worker branches.
3. **The gaps** (section 3): the top 30 still open, ranked by commonness ×
   effort.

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
  Chapter 16's threads and chapter 17.x's async are unsupported by design.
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
//@ by-design: threads         (only for items rsc leaves out on purpose)
//@ run-args: a b c            (optional, as in run-pass)
```

`NAME.stdin`, if present, is the probe's standard input.

### 1.3 Counts per area

Areas are listed by how common their items are overall.

| # | Area | Items | Rank 1 | Rank 2 | Rank 3 | Rank 4 |
|---|---|---|---|---|---|---|
| 1 | basics | 22 | 13 | 5 | 3 | 1 |
| 2 | control flow | 10 | 6 | 2 | 2 | 0 |
| 3 | ownership, borrowing, slices, lifetimes | 10 | 6 | 4 | 0 | 0 |
| 4 | structs and methods | 10 | 6 | 2 | 2 | 0 |
| 5 | enums, match and patterns | 22 | 6 | 10 | 5 | 1 |
| 6 | String, &str and char | 31 | 12 | 13 | 5 | 1 |
| 7 | Vec and slices | 26 | 8 | 11 | 6 | 1 |
| 8 | formatting | 20 | 6 | 8 | 4 | 2 |
| 9 | iterators | 30 | 7 | 15 | 6 | 2 |
| 10 | closures and fn pointers | 12 | 1 | 5 | 6 | 0 |
| 11 | Option and Result methods | 10 | 3 | 5 | 2 | 0 |
| 12 | errors and panics | 16 | 5 | 9 | 1 | 1 |
| 13 | HashMap and HashSet | 14 | 5 | 8 | 1 | 0 |
| 14 | traits and generics | 40 | 6 | 22 | 9 | 3 |
| 15 | numbers and math | 22 | 5 | 10 | 5 | 2 |
| 16 | io, env, fs, process | 17 | 3 | 8 | 6 | 0 |
| 17 | Box, Rc, RefCell, Cell, mem | 13 | 0 | 8 | 4 | 1 |
| 18 | other collections | 6 | 0 | 2 | 3 | 1 |
| 19 | modules and attributes | 10 | 0 | 6 | 4 | 0 |
| 20 | macro_rules | 4 | 0 | 0 | 3 | 1 |
| 21 | advanced | 6 | 0 | 0 | 1 | 5 |
| 22 | unsupported by design | 7 | 0 | 2 | 4 | 1 |
| | **Total** | **358** | **98** | **155** | **82** | **23** |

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
| static_items | 3 | `static` items (immutable) | Book 19.1 |
| type_alias | 3 | `type Km = i32;`, a generic alias | Book 19.3 |
| nested_fn | 3 | a fn declared inside a fn | RBE 9 |
| i128 | 4 | i128/u128 arithmetic and printing | std |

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
| binary_search | 3 | `binary_search` | std |
| windows_chunks | 3 | `windows(2)`, `chunks(3)`, `chunks_exact` | std |
| drain | 3 | `drain(..)`, `drain(1..3)` | std |
| capacity | 3 | `with_capacity`, `capacity`, `reserve` | std |
| fill | 3 | `fill`, `iter_mut` assignment | std |
| rotate | 3 | `rotate_left`, `rotate_right` | std |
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
| expect_msg | 3 | `expect("msg")` panic message and location | Book 9.2 |
| refcell_panic | 4 | `RefCell` double `borrow_mut` panic | Book 15.5 |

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
| retain | 3 | `retain`, `drain`, `extend` | std |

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
| qualified_path | 4 | `<Dog as Animal>::name()`, `Trait::method(&x)` | Book 19.2 |
| phantom | 4 | `PhantomData` marker types | RBE 16.8 |
| default_generic | 4 | default generic params `trait Add<Rhs = Self>` of the user's own | Book 19.2 |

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

Probed so they're ranked with the rest; each carries `//@ by-design:`.

| Probe | Rank | Item | Source |
|---|---|---|---|
| thread_spawn | 2 | `thread::spawn` and `join` | Book 16.1 |
| const_generic | 2 | `fn sum<const N: usize>(a: [i32; N])`, `impl<const N: usize>` | std |
| mpsc | 3 | `mpsc::channel` | Book 16.2 |
| arc_mutex | 3 | `Arc<Mutex<T>>` | Book 16.3 |
| instant | 3 | `std::time::Instant::now()`, `Duration` | std |
| async | 3 | `async fn` (no executor in std; probed as declared only) | Book 17 |
| command | 4 | `std::process::Command` | RBE 20.5 |

## 2. The matrix

There are four runs, and each column says which one it is from.
- **Plan head ddfacfec** (green 2026-11-29). This is the unlabelled class
  columns. rsc-host and std come from it, and librsrt.a is rebuilt. The
  results are in `rsc/tests/coverage/results.tsv`.
- **61fafed and c281289**, the earlier plan heads, kept as works counts.
  The results are in `results-61fafed.tsv` and `results-c281289.tsv`.
- **Preview.** This is ddfacfec merged with rsc6/std **13fa2e95**,
  rsc6/sema **00681530** and rsc6/codegen **b6ad3631**, run as
  `RSC_TREE`, with its own rsc-host, std and librsrt.a. The results are in
  `results-preview.tsv`. It isn't a gated merge; it only shows which gaps
  the branches have already closed.
  - **rsc6/sema conflicts with ddfacfec** in `src/sema/stdmeta.rs`. The
    plan decodes std's FnInfo records lazily (`De::src()`), while sema's
    branch still has the old inline decoder, with its new FnSrc tags 21
    (ClosureFn) and 22 (StrFn).
  - For the preview only, I took the plan's side and added tags 21 and 22
    to `De::src()`. Sema's own synthesized-fn list doesn't include either
    tag, so nothing else changes. S and C still have to make this merge
    for real.
  - std and codegen merged cleanly.

All 358 probes run in about 30 seconds. Each `.tsv` has each probe's class,
its first error and every other error rsc reported.

**Runner.** Since 2026-11-29 the programs run natively: the oracle and the
candidates under armrun (Unicorn), linked by the host-built cross tcc
(`rsc/harness/native.sh`, through `runner.sh`). There are no Docker runs
any more. On ddfacfec and its preview, the native run matched the Docker
run (qemu-arm) probe for probe: the same class and the same first error or
difference for all 358, in both columns. The earlier heads' columns
are from Docker.

### 2.1 By area

Areas are in section 1.3's order, by commonness.

| Area | Probes | works c281289 | works 61fafed | works | wrong | rejects (compiler) | rejects (std) | by design | works (preview) | wrong (preview) | rejects (preview) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| basics | 22 | 20 | 20 | 21 | 0 | 1 | 0 | 0 | 21 | 0 | 1 |
| control | 10 | 9 | 10 | 10 | 0 | 0 | 0 | 0 | 10 | 0 | 0 |
| own | 10 | 9 | 10 | 10 | 0 | 0 | 0 | 0 | 10 | 0 | 0 |
| structs | 10 | 10 | 10 | 10 | 0 | 0 | 0 | 0 | 10 | 0 | 0 |
| patterns | 22 | 19 | 21 | 22 | 0 | 0 | 0 | 0 | 22 | 0 | 0 |
| str | 31 | 8 | 18 | 20 | 0 | 1 | 10 | 0 | 20 | 1 | 10 |
| vec | 26 | 10 | 11 | 11 | 0 | 2 | 13 | 0 | 12 | 0 | 14 |
| fmt | 20 | 16 | 16 | 18 | 0 | 0 | 2 | 0 | 18 | 0 | 2 |
| iter | 30 | 8 | 17 | 20 | 0 | 1 | 9 | 0 | 21 | 0 | 9 |
| closures | 12 | 7 | 7 | 9 | 0 | 3 | 0 | 0 | 10 | 0 | 2 |
| optres | 10 | 3 | 5 | 6 | 0 | 0 | 4 | 0 | 7 | 0 | 3 |
| errors | 16 | 11 | 11 | 13 | 0 | 1 | 2 | 0 | 13 | 0 | 3 |
| hash | 14 | 9 | 12 | 12 | 0 | 0 | 2 | 0 | 12 | 0 | 2 |
| traits | 40 | 23 | 25 | 28 | 0 | 7 | 5 | 0 | 32 | 0 | 8 |
| num | 22 | 6 | 6 | 7 | 0 | 1 | 14 | 0 | 8 | 0 | 14 |
| io | 17 | 10 | 14 | 14 | 0 | 0 | 3 | 0 | 14 | 0 | 3 |
| ptr | 13 | 9 | 11 | 11 | 1 | 0 | 1 | 0 | 11 | 1 | 1 |
| coll | 6 | 0 | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 6 |
| modules | 10 | 8 | 8 | 8 | 0 | 2 | 0 | 0 | 9 | 0 | 1 |
| macros | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 0 | 0 | 0 |
| advanced | 6 | 1 | 2 | 3 | 0 | 2 | 1 | 0 | 3 | 0 | 3 |
| design | 7 | 0 | 0 | 0 | 0 | 0 | 0 | 7 | 0 | 0 | 0 |
| **total** | **358** | **196** | **234** | **253** | **1** | **21** | **72** | **11** | **263** | **2** | **82** |

### 2.2 By rank

| Rank | Probes | works c281289 | works 61fafed | works | wrong | rejects (compiler) | rejects (std) | by design | works (preview) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 98 | 75 (77%) | 86 (88%) | 89 (91%) | 0 | 2 | 7 | 0 | 91 (93%) |
| 2 | 155 | 82 (53%) | 102 (66%) | 112 (72%) | 0 | 7 | 34 | 2 | 118 (76%) |
| 3 | 82 | 35 (43%) | 41 (50%) | 46 (56%) | 0 | 8 | 21 | 7 | 48 (59%) |
| 4 | 23 | 4 (17%) | 5 (22%) | 6 (26%) | 1 | 4 | 10 | 2 | 6 (26%) |
| **all** | **358** | **196 (55%)** | **234 (65%)** | **253 (71%)** | **1** | **21** | **72** | **11** | **263 (73%)** |

### 2.3 Reading it

- **Rank 1:** 75 of 98 work on c281289, 86 on 61fafed, 89 on ddfacfec and
  91 in the preview.
- **Rank 2:** 82 of 155, then 102, then 112, then 118.
- **Nothing regressed.** Every probe that worked on a head works on every
  later head and in the preview.
- **What ddfacfec brings** (+19 over 61fafed):
  - G73 (`for m in &["x"]`), G75 (`?` through From), G77 (patterns in fn
    parameters), G35 (return-position `impl Trait`), G38 (`join`/`concat`),
    G53 (collect into Result/Option).
  - G50's float `FromStr`, G39 `as_deref`, G41 `char::from_u32`, G37 u8
    ASCII, `Option<&T>::cloned`, `find_map`, the raw-pointer methods.
  - G83 `#[cfg]` on items.
- **What the preview adds** (+10): G80 fn pointers, G54 `from_str_radix`,
  G82 trait associated consts, G42 `then_with`, `impl` inside fn bodies,
  and `to_uppercase`/`to_lowercase`. The last of these is ASCII only, which
  gives a wrong output (W2). L is redoing it with full tables (decision
  (c)).
- **Still failing at rank 1 on ddfacfec** (9):
  - G76: `assert_eq!(vec, [..])`.
  - G84: `sqrt`.
  - `to_uppercase`, which blocks two probes (in the preview, as W2).
  - G50: bool/char `FromStr`.
  - the closure pattern `find(char::is_whitespace)`.
  - G60: `v.get(1..3)` and `is_sorted`.
  - `cmp::Reverse` in a sort key.

  The preview has 7 of these still failing.
- **No crashes** in any run.
- **Wrong outputs:**
  - G57, the Option niche layout, in every run.
  - In the preview, also W2: `to_uppercase` on non-ASCII text (section 3.1).
- **The class split is a heuristic.** classify.py calls a missing method,
  trait impl or std path "std". The owners in section 3 are checked by
  hand.
- **Cascades.** A missing method can cause later errors in the same probe.
  These are left out of section 3. A fix can also expose the next error,
  as G83 did for the `cfg!` macro (#33).
- **How to rerun:**
  - `rsc/tests/coverage/run.sh` for the head.
  - `RSC_TREE=DIR/rsc RESULTS=results-preview rsc/tests/coverage/run.sh`
    for another tree. DIR must be under this repository, with its
    `runtime/librsrt.a` built.
  - `python3 rsc/tests/coverage/gaps.py [DIR [NAME]]` for the weighted
    error keys.

## 3. The top 30 gaps

The list was ranked on c281289's preview, and the numbers never change
or get reused.
- A row whose fix reaches a plan head leaves the table for section 3.2.
- Newly found or newly exposed gaps are added at the end, from #31 on.
- The Status column gives each row's state on plan head ddfacfec and in
  the current preview.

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
ddfacfec), with rank-1 probes in brackets.

| # | Gap | Minimal repro | Class | Owner | Size | Probes (r1) | Status | Note |
|---|---|---|---|---|---|---|---|---|
| 3 | `Ordering::then_with` (**G42**) and `cmp::Reverse` | `fn main() { println!("{:?}", 1.cmp(&1).then_with(\|\| 2.cmp(&3))); }`; `v.sort_by_key(\|&x\| std::cmp::Reverse(x))` | std | L | S | 5 (1) | open on the head; **fixed in the preview** for `then_with` (G42). `cmp::Reverse` is still open | the two-key sort (`vec/sort_by`, rank 1 now) and min-heaps |
| 4 | case conversion: `to_uppercase`/`to_lowercase` (str, String, char), `make_ascii_uppercase`/`lowercase` | `fn main() { println!("{}", "ab".to_uppercase()); }` | std | L | M | 6 (2) | open on the head; **wrong in the preview**: ASCII only (G65, W2) | Unicode case needs rustc 1.97's tables, as `is_alphabetic` has |
| 5 | **G50**: float `FromStr`: `parse::<f64>()`, `parse::<f32>()`; bool and char `FromStr` | `fn main() { let x: f64 = "1.5".parse().unwrap(); println!("{x}"); }` | std | L (+S: the message) | M | 2 (1) | partly: float `FromStr` is in on ddfacfec; bool and char are open | rsc says E0282 "type annotations needed". Correct rounding needs Eisel-Lemire or a big-decimal fallback |
| 7 | **G84**: float math needing libm: `sqrt`, `powf`, `sin`/`cos`/`tan`/`asin`/`atan2`, `exp`, `ln`, `log10`/`log2`, `hypot`, `cbrt`, `mul_add` | `fn main() { println!("{}", 2.0f64.sqrt()); }` | std + runtime | L, binding musl's libm through `extern "C"` (high) | M | 3 (1) | open | known gap (3.6). `sqrt` alone is small and correctly rounded, and it's the rank-1 one |
| 8 | **G76**: `Vec<T> == [T; N]`, `assert_eq!(v, [1, 2])` | `fn main() { assert_eq!(vec![1, 2], [1, 2]); }` → E0308 | std (const generics) | L | M | 2 (1) | open | rustc's impl is `PartialEq<[U; N]> for Vec<T>`. Tests compare with array literals all the time |
| 9 | slice methods: `windows`, `chunks`, `chunks_exact`, `is_sorted` and `get(a..b)` (**G60**), `binary_search_by`, `partition_point`, `rotate_left`/`right`, `drain`, `splice`, `dedup_by_key`, `shrink_to_fit`, `into_boxed_slice`, `as_mut_ptr` | `fn main() { println!("{}", [1, 2, 3].windows(2).count()); }` | std | L | S–M | 9 (2) | open | `windows`/`chunks` are everyday Advent-of-Code tools. `get(range)` needs SliceIndex |
| 10 | Iterator adapters: `flatten`, `find_map`, `max_by`/`min_by`, `rposition`, `cycle`, `partition`, `unzip`, `scan`, `inspect`, `map_while`, `Iterator::eq` (**G87**), `Peekable::next_if` (**G64**); `iter::{once, repeat, empty}` (**G43**), `from_fn`, `successors`, `repeat_with` | `fn main() { let v: Vec<i32> = vec![Some(1), None].into_iter().flatten().collect(); println!("{:?}", v); }` | std | L | S each | 12 (0) | partly: `find_map` is in on ddfacfec; the rest are open | `inspect` and `unzip` are planned 3.7.3 |
| 12 | `dyn Trait`: `&dyn`, `Box<dyn Trait>` in a Vec, `Box<dyn Fn>`, `Box<dyn Error>` | `trait A { fn f(&self) -> i32; } struct B; impl A for B { fn f(&self) -> i32 { 1 } } fn main() { let b: Box<dyn A> = Box::new(B); println!("{}", b.f()); }` | compiler | S + C | L | 6 (0) | open (3.4) | **3.4, in progress** |
| 14 | Option/Result, the rest: `Option::flatten`, `as_deref` (**G39**), `Option<&T>::cloned`; `Result::is_ok_and`, `is_err_and` | `fn main() { println!("{:?}", Some(Some(1)).flatten()); }` | std | L | S | 5 (0) | partly: `as_deref` and `cloned` are in on ddfacfec; `flatten`, `is_ok_and` and `is_err_and` are open | planned 3.7.2 |
| 15 | str patterns, the rest: closure patterns (`find(char::is_whitespace)`, `trim_start_matches(char::is_numeric)`), `trim_start_matches`/`trim_end_matches` (**G67**), `replacen`, `rsplit_once`; `matches`, `match_indices`, `split_terminator` (**G40**) | `fn main() { println!("{:?}", "a b".find(char::is_whitespace)); }` → "`fn item: Pattern` is not satisfied" | std | L | S | 5 (1) | partly: `matches` is in on ddfacfec; closure patterns, `trim_*_matches`, `split_terminator`, `match_indices`, `replacen` and `rsplit_once` are open | closure patterns wait for G25 |
| 16 | RangeFrom and RangeFull as values: `zip(1..)`, `drain(..)` (slicing `&v[..]` already works) | `fn main() { let v: Vec<(char, i32)> = "ab".chars().zip(1..).collect(); println!("{:?}", v); }` | compiler + std | S (hook) + L | S | 2 (0) | open | `zip(1..)` is the usual numbering idiom |
| 17 | const generics, **by design for now** | `fn sum<const N: usize>(a: [i32; N]) -> i32 { a.iter().sum() }` | by design | S + C | L | 1 (0) | by design | rank 2. It would also unblock gap 8, `Hash for [T; N]` and the `to/from_*_bytes` methods. It ranks highest of the by-design items |
| 18 | std conversions: **G85** (`TryFrom`/`TryInto` from the 2021 prelude, `From<char> for String`, `from_utf8`); `char::from_u32` (**G41**); `from_str_radix` (**G54**); and `Into<Vec<u8>>`/`Box<str>`/`Option<T>` | `fn main() { println!("{:?}", u8::try_from(300i32).is_err()); }` | std | L | S | 4 (0) | partly: `from_utf8` and `char::from_u32` are in on ddfacfec, and `from_str_radix` (G54) in the preview. TryFrom, `From<char>` and the Intos are open | |
| 20 | float and int methods: float `rem_euclid`, `clamp`, `total_cmp`, `is_finite`, `is_sign_*`; int `unsigned_abs`, `count_zeros`, `rotate_*`, `swap_bytes`, `next_power_of_two`, `isqrt`, `ilog*`, `to/from_le/be_bytes`; `f64::consts` (`PI`, `E`, `TAU`) | `fn main() { println!("{} {}", 2.5f64.clamp(0.0, 1.0), std::f64::consts::PI); }` | std | L (consts: +C/S, std consts in .rmeta, G14) | S | 10 (0) | open | |
| 21 | `std::error::Error` | `use std::error::Error; #[derive(Debug)] struct E; impl std::fmt::Display for E { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "e") } } impl Error for E {} fn main() {}` | std | L (+S: "this standard library trait is not supported") | S | 2 (0) | open | `Box<dyn Error>` also needs 3.4 |
| 22 | **G36**: `VecDeque` | `use std::collections::VecDeque; fn main() { let mut q = VecDeque::new(); q.push_back(1); println!("{:?}", q.pop_front()); }` | std | L | M | 1 (0) | partly: `VecDeque` is in on ddfacfec; `From<[T; N]>` is open | routed. Every BFS |
| 23 | `BTreeMap` / `BTreeSet` (`range`, `first_key_value`, ordered iteration) | `use std::collections::BTreeMap; fn main() { let mut m = BTreeMap::new(); m.insert(2, 'b'); m.insert(1, 'a'); println!("{:?}", m); }` | std | L | L (M as a sorted Vec) | 4 (0) | open | a sorted Vec matches rustc's observable behaviour |
| 24 | **G78**: HashSet set operations: `union`, `intersection`, `difference`, `symmetric_difference`; `HashMap::retain`, `HashSet::drain` | `use std::collections::HashSet; fn main() { let a: HashSet<i32> = [1, 2].into_iter().collect(); println!("{}", a.union(&a).count()); }` | std | L | S | 2 (0) | open | |
| 25 | **G79**: `BinaryHeap` | `use std::collections::BinaryHeap; fn main() { let mut h = BinaryHeap::new(); h.push(3); h.push(5); println!("{:?}", h.pop()); }` | std | L | S–M | 1 (0) | open | with gap 3's `Reverse`, Dijkstra |
| 26 | **G80**: fn pointers: calling through `&fn`, a non-capturing closure coerced to `fn` | `fn inc(x: i32) -> i32 { x + 1 } fn main() { let t = [inc]; for f in t.iter() { println!("{}", f(1)); } let g: fn(i32) -> i32 = \|x\| x * 2; println!("{}", g(2)); }` | compiler | S | S | 1 (0) | **fixed in the preview** | E0618 "expected function, found `&fn(i32) -> i32`"; E0308 on the coercion |
| 27 | **G81**: Formatter API in user impls: `f.pad`, `f.alternate()`, `f.width()`, `f.precision()`, `debug_struct`, `debug_list` | `use std::fmt; struct N; impl fmt::Display for N { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.pad("n") } } fn main() { println!("[{:>3}]", N); }` | compiler (built-in fmt) | L | M | 2 (0) | open | a struct's Display printed with a width needs `pad` |
| 28 | **G82**: associated consts in traits | `trait T { const N: u32; } struct A; impl T for A { const N: u32 = 3; } fn main() { println!("{}", A::N); }` | compiler | S | M | 1 (0) | **fixed in the preview** | inherent associated consts work |
| 30 | `impl` blocks inside fn bodies | `fn main() { struct X; impl X { fn f(&self) -> i32 { 1 } } println!("{}", X.f()); }` → "an `impl` inside a function body is not supported" | compiler | S | S | 1 (0) | **fixed in the preview** | the local struct is accepted; its impl isn't. Moved up when macro_rules left the list |
| 31 | **G107**: `Extend<&T>` for Vec: `v.extend(slice.iter())`, `v.extend(&other)` | `fn main() { let mut v = vec![1]; v.extend([2, 3].iter()); println!("{:?}", v); }` → E0277 "`Iter<i32>: IntoIterator<..>` is not satisfied" | std | L | S | 1 (0) | open | new in the list; rank 2. `extend_from_slice` works |
| 32 | **G108**: `static mut` | `static mut N: u32 = 0; fn main() { unsafe { N += 1; println!("{}", N); } }` | compiler | S | S | 1 (0) | open | the Book's 19.1. Immutable statics work |
| 33 | **G109**: the `cfg!(..)` macro | `fn main() { println!("{}", cfg!(target_os = "linux")); }` → "the macro `cfg!` is not supported" | compiler | S | S | 1 (0) | open | exposed by G83 (`#[cfg]` items work now) |
| 34 | **G70**: `AsRef<str>` / `AsRef<[T]>` bounds | `fn f<S: AsRef<str>>(s: S) -> usize { s.as_ref().len() } fn main() { println!("{}", f("ab")); }` → "this standard library trait is not supported" | std + compiler | L | S | 1 (0) | open | `impl Into<String>` params work |
| 35 | **G110**: `env::var` | `fn main() { println!("{}", std::env::var("X").is_err()); }` | std + runtime | L | S | 1 (0) | open | the Book's 12.5 |
| 36 | `std::time::Instant` / `Duration`, **by design for now** | `fn main() { let t = std::time::Instant::now(); println!("{}", t.elapsed().as_secs() < 60); }` | by design | L + C (a clock call) | S–M | 1 (0) | by design | rank 3. The highest by-design item after const generics (#17) |

### 3.1 Wrong output

| # | Gap | Repro | Owner | Size |
|---|---|---|---|---|
| W1 (**G57**) | No niche layout for Option. `size_of::<Option<Box<i32>>>()` is 8 (rustc: 4). `Option<&T>` is the same; `Option<bool>` is 2 (rustc: 1); `Option<char>` is 8; `Option<Vec<T>>` and `Option<String>` are 16 (rustc: 12). The preview is the same | `fn main() { println!("{}", std::mem::size_of::<Option<Box<i32>>>()); }` | C (routed, priority medium) | M |
| W2 (**G65**) | `str::to_uppercase`/`to_lowercase` map ASCII only. `"Hello, Wörld!".to_uppercase()` gives `HELLO, WöRLD!` (rustc: `HELLO, WÖRLD!`), and `"ß".to_uppercase()` gives `ß` (rustc: `SS`). Preview only (std 13fa2e95) | probe `str/case`, **G65's acceptance test**. It now also checks final sigma (`"ΟΔΟΣ ΣΑΣ".to_lowercase()` is `οδος σας`, with ς), `"İ".to_lowercase()` expanding to 2 chars, and titlecase `ǅ` → `Ǆ` | L. **Decided (c):** full Unicode case mapping with core's tables (disk cost only, the user's call). L is redoing G65; until it lands, the probe counts as wrong | M |

Only `size_of` shows it in output, so it's rank 4 as output. As memory it
matters more: each `Option<Box<Node>>` link in a list or tree is twice the
size, on the board's heap, and nullable pointers don't have rustc's ABI.

### 3.2 Fixed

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

**In the preview only** (std 13fa2e95, sema 00681530, codegen b6ad3631).
Don't route these again:
- G80 fn pointers (#26); G82 trait associated consts (#28); `impl` inside
  fn bodies (#30).
- G42 `then_with` (#3); G54 `from_str_radix` (#18).
- `to_uppercase`/`to_lowercase`, ASCII only (#4, W2).

### 3.3 Below the list

In rough order. Each one blocks a single rank-3 or rank-4 probe, or is by
design.
- **`Path`/`PathBuf`.** Known: there are no custom DSTs.
- **`OpenOptions`, `fs::create_dir`, `read_dir`** (L+C, M).
- **`std::num::Wrapping`** (L, S).
- **`Cow`** (L, M).
- **`PhantomData`** (L+S, S).
- **`LinkedList`** (L, M).
- **i128/u128** (S+C, L).
- **`union`** (S+C, M).
- **Qualified paths `<T as Trait>::f`** (S, M).
- **`std::process::Command`, by design** (rank 4).
- **By design, all of them rank 3–4:** threads, mpsc, Arc/Mutex, async,
  and `macro_rules!` (out of scope, decided 2026-11-29; its 4 probes carry
  `//@ by-design:`).
- **G33 and G34** (a const array length in a type alias; an `as` cast's
  target leaking into operand inference) didn't show up in any probe.
  Both are in 61fafed now.

- **`slice::from_raw_parts_mut`, `as_mut_ptr`** (L, S).

### 3.4 Already working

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
  matching; `env::args`; `process::exit`. `read_to_string`,
  `lock().lines()` and `fs::read_to_string` work in the preview; the head
  stops at the missing str methods first.
- **fmt:** width, fill, alignment, `+`, `#x`/`#b`, `{:e}`, named,
  positional and `$` arguments, `{:#?}`, and the float edge cases.
- **HashMap and HashSet,** apart from gap 24.
- **Panics:** messages, `expect`, the RefCell double borrow, overflow, and
  division by zero, each with the oracle's location.
