# rsc M5: `format!`, `write!` to a String, `to_string` (design note)

Workstream H (std-lite), for the coordinator, E (sema) and F (runtime,
codegen) before code. Scope: plan §3.1's `format!` and §7's String sink,
std-lite item 9 of the M5 gap list: `format!(..)`, `write!`/`writeln!`
into a String, and `ToString::to_string` over `Display`. Probed on plan
b6a8548.

## 1. What exists already

- **The runtime's String sink** (runtime/rsrt.h, io.c), unused so far:
  - `rs_string` `{ptr, cap, len}`, which is std-lite's `String { vec:
    Vec<u8> { ptr, cap, len } }` byte for byte;
  - `rs_string_sink` `{write, s}` (8 bytes), with `rs_string_sink_init(k,
    s)`, and `rs_string_push` / `rs_string_reserve` (doubling, at least 8,
    through `rs_realloc(ptr, cap, 1, new)`).
  - It matches std-lite's allocation: `Vec::<u8>::new()` holds
    `rs_alloc(0, 1)`'s dangling pointer with cap 0, `rs_realloc` with old
    size 0 allocates fresh, and Vec's drop frees `cap * 1` bytes with align
    1, the size the runtime keeps in `cap`.
  - **No runtime work is needed.**
- **Formatting plans:** typeck's `fmt_plan` (the format string checked
  against its arguments, `need_fmt` for each) and ir/build's
  `write_fmt(sink, plan, newline)` (the pieces and `rs_fmt_*` calls on a
  sink operand). `println!` passes `&rs_stdout`; `write!(f, ..)` passes the
  Formatter's `out`.
- **Generic `{}`:** `fn g<T: Display + ?Sized>(x: &T) { println!("{}", x) }`
  works (probed: i32, str, String, char, f64).
- **Blanket impls:** `impl<T: Display + ?Sized> Tr for T` is selected for
  i32, str, String, char and a user Display type (probed), except as in
  §4's gap C.

## 2. `format!` (E: typeck and ir/build)

- **typeck** (`macro_call`): a `format` arm, like `println`'s: `fmt_plan`
  when there is a format string, and the type is String
  (`lang_string`). `format!()` with no arguments is rustc's error
  ("requires at least a format string argument").
- **ir/build** (fmt.rs's macro lowering), `format!(..)` into `dest`:
  1. `s` = a String temporary, made by std's `String::new` (a call to the
     inherent fn, found on `lang_string` in the methods table);
  2. `k` = an `rs_string_sink` temporary: a synthetic 8-byte struct
     `{write: *const u8, s: *mut u8}`, made like `rs_spec`'s
     (`synthetic_struct`), or simply `[usize; 2]`;
  3. `rs_string_sink_init(&mut k, &mut s as *mut u8)` (a new
     `RtFn::StringSinkInit`);
  4. `write_fmt(&mut k as *mut u8, plan, false)`, unchanged;
  5. `dest = move s`, then StorageDead `k`.

  Borrowck sees only raw pointers to `s` (no loan). `s` is a plain owned
  temporary, dropped if the statement unwinds, as everywhere else.
- **Capacity:** the runtime doubles from 8, while rustc's `format!` first
  reserves an estimate from the pieces. Contents always match. `capacity()`
  right after `format!` can differ, as it already can for any
  growth-dependent capacity; no test should print it.

## 3. `write!` / `writeln!` into a String (E)

- `use std::fmt::Write;` fails today with "this part of the standard
  library is not supported". The compiler-known `std::fmt` needs a `Write`
  trait: `write_str(&mut self, s: &str) -> fmt::Result`, plus `write_char`
  and `write_fmt` as names.
- typeck's `write` arm accepts a destination of type `String` or `&mut
  String` (autoref, as `s.write_fmt(..)` would) as well as a Formatter.
- ir/build: the same sink as `format!` over that String's place, then
  `Ok(())`.
- A user `impl fmt::Write for T` as a sink (rsrt.h describes it) is out of
  scope here; it needs a sink whose `write` calls the user's `write_str`.

## 4. `to_string` (H: std; one typeck gap for E)

- **std** (std/string.rs, exported in the prelude):

  ```rust
  pub trait ToString {
      fn to_string(&self) -> String;
  }
  impl<T: Display + ?Sized> ToString for T {
      fn to_string(&self) -> String {
          format!("{}", self)
      }
  }
  ```

  This covers ints, floats, bool, char, str, String and user Display types,
  through the compiler-known Display. StrExt's own `to_string` goes, since
  it would be ambiguous with the blanket impl. `to_owned` stays.
  - rustc specializes str and String to a copy; here they format, with the
    same result.
- **Gap C (E's typeck): a method of a blanket impl on an integer-literal
  receiver.** `let x = 5; x.to_string()` and `5.to_string()` give E0599
  "no method named `to_string` found for `{integer}`". The same probe with
  `5i32` works. rustc finds the method (the impl applies to any T) and the
  literal defaults to i32. This is the most common `to_string` call, so it
  has to land with ToString. Floats (`{float}`) likely need the same.
- **std-tests:** under host rustc, `x.to_string()` reaches alloc's
  ToString, so the run-pass programs are `oracle-only` there, and
  host/ext_check.rs calls `stdlite::string::ToString::to_string`
  against alloc's over ints, chars, strs and a Display type.

## 5. Board text (estimates; the std side costs no board text)

| piece | owner | board text |
|---|---|---|
| typeck: `format` arm (fmt_plan reused, type String) | E | ~100–150 B |
| typeck: `write!` destination String / `&mut String` | E | ~100 B |
| ir/build: `format!` (String::new call, sink temp, init call, move) | E | ~400–600 B |
| `rs_string_sink` type (a synthetic struct; ~0 B as `[usize; 2]`) | E | ~0–150 B |
| `RtFn::StringSinkInit` (rt.rs table entry) | E | ~40 B |
| compiler-known `fmt::Write` (names, the `use` accepted) | E | ~50–100 B |
| gap C: blanket-impl method on an int or float variable | E | ~100–300 B |
| **total** | | **~0.8–1.5 KiB** |
| ToString, its impl, prelude, StrExt::to_string removed | H | 0 (std.rmeta ~+1 KiB) |
| runtime | — | 0 (exists; librsrt, not rsc text) |

The macro path is the cost: each `format!` lowers to the same pieces as a
`println!` with the same plan, so code per use is a `println!`'s plus
about three calls. No codegen change is expected (F): the calls are
ordinary, and the sink is a stack temporary.

## 6. Order and tests

1. E: `format!` (§2) and gap C (§4), one commit each.
2. H, on top: ToString in std, the prelude, StrExt::to_string removed,
   and run-pass tests checked against rustc:
   - `std_format`: pieces, every spec (width, fill, alignment, precision,
     `+`, `#`, `0`, `x`/`X`/`b`/`o`, `{:?}` of derived types), nested
     `format!` arguments, an empty format, a String moved out and pushed to;
   - `std_to_string`: i8–u64, f32 and f64, bool, char, str, String, a user
     Display type, and an int literal receiver (gap C);
   - plus ext_check for the host.
3. E: `write!`/`writeln!` into a String (§3), with a test.

Each lands with its board text measured, as usual.
