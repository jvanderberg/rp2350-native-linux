/*
 * rsrt.h: the runtime that rsc-compiled programs link against (librsrt.a),
 * and the ABI contract between it and rsc's code generator.
 *
 * Target: ATRANS v3, Thumb-2 ARMv7-M, AAPCS soft-float (no VFP). Every
 * function here follows the base AAPCS exactly:
 *   - arguments in r0-r3, then the stack (8-byte aligned at the call);
 *   - a 64-bit argument (uint64_t, int64_t, double) takes an even/odd
 *     register pair (r0:r1 or r2:r3, low word in the even register), and
 *     if r2:r3 is not free it goes on the stack, 8-byte aligned, and no
 *     later argument goes in a register;
 *   - float travels as its bits in one core register, double as two;
 *   - results: 32-bit scalars in r0, 64-bit scalars in r0:r1 (low word in
 *     r0). No function here returns a composite by value;
 *   - r4-r11 and sp are preserved; r0-r3, r12, lr and the flags are not.
 * Each prototype below notes where its arguments go. "[stack+0]" is the
 * first word on the stack at the call.
 *
 * usize/isize are 32 bits. size_t is uint32_t.
 *
 * Functions marked RS_NORETURN never return. Panics write to stderr, flush
 * stdout and exit with status 101. There is no unwinding, so the caller
 * may treat a call to them as the end of a block (no landing pad, no
 * cleanup).
 *
 * Fallible formatting functions return int: 0 for Ok, nonzero for
 * fmt::Error. Writing to stdout, stderr or a String never fails (a failed
 * write to stdout panics, as print! does), so code formatting into those
 * may ignore the result.
 */
#ifndef RSRT_H
#define RSRT_H

#include <stddef.h>
#include <stdint.h>

#if defined(__GNUC__) || defined(__TINYC__)
#define RS_NORETURN __attribute__((noreturn))
#else
#define RS_NORETURN
#endif

/* ------------------------------------------------------------------ */
/* Records the code generator emits                                   */

/*
 * rs_loc: a source location for panics, a static in .rodata. 16 bytes,
 * 4-byte aligned. file is not NUL-terminated. line and col are 1-based,
 * col counted in chars as rustc counts it.
 *   +0 file   +4 file_len   +8 line   +12 col
 */
typedef struct rs_loc {
	const char *file;
	uint32_t file_len;
	uint32_t line;
	uint32_t col;
} rs_loc;

/*
 * rs_spec: one format spec, `{:<fill><align><+><#><0><width>.<prec><type>}`.
 * 16 bytes, 4-byte aligned, normally a static in .rodata. A spec whose width
 * or precision is an argument (`{:1$}`, `{:.*}`) is copied to the stack and
 * filled in at run time. A spec pointer is never NULL: plain `{}` uses
 * &rs_spec_display and `{:?}` &rs_spec_debug.
 *   +0  fill       Unicode scalar value, ' ' when not given
 *   +4  width      valid when flags & RS_F_WIDTH
 *   +8  precision  valid when flags & RS_F_PREC
 *   +12 flags      RS_F_*
 *   +13 align      RS_ALIGN_*
 *   +14 type       0 (Display), '?', 'x', 'X', 'o', 'b', 'e', 'E'
 *   +15 zero
 * `{:x?}` is type '?' with RS_F_DBG_LHEX, `{:X?}` type '?' with
 * RS_F_DBG_UHEX. `{:#?}` is type '?' with RS_F_ALT.
 */
typedef struct rs_spec {
	uint32_t fill;
	uint32_t width;
	uint32_t precision;
	uint8_t flags;
	uint8_t align;
	uint8_t type;
	uint8_t reserved;
} rs_spec;

#define RS_F_PLUS     0x01 /* '+' */
#define RS_F_MINUS    0x02 /* '-' (accepted, no effect, as in Rust) */
#define RS_F_ALT      0x04 /* '#' */
#define RS_F_ZERO     0x08 /* '0' */
#define RS_F_DBG_LHEX 0x10 /* x? */
#define RS_F_DBG_UHEX 0x20 /* X? */
#define RS_F_WIDTH    0x40 /* width is set */
#define RS_F_PREC     0x80 /* precision is set */

#define RS_ALIGN_UNKNOWN 0 /* none given: the type's default */
#define RS_ALIGN_LEFT    1 /* '<' */
#define RS_ALIGN_RIGHT   2 /* '>' */
#define RS_ALIGN_CENTER  3 /* '^' */

extern const rs_spec rs_spec_display; /* {}   */
extern const rs_spec rs_spec_debug;   /* {:?} */

/* ------------------------------------------------------------------ */
/* Sinks                                                              */

/*
 * rs_sink: where formatted output goes. A sink is any struct whose first
 * word is its write function; the function gets the sink's own address.
 * write returns 0 on success, nonzero for fmt::Error. A user
 * `impl fmt::Write` becomes a sink whose write calls its write_str.
 * The write pointer is a Thumb address (bit 0 set).
 */
typedef struct rs_sink rs_sink;
typedef int (*rs_write_fn)(rs_sink *self, const char *p, size_t n);
struct rs_sink {
	rs_write_fn write;
};

/*
 * rs_stdout: line-buffered (Rust's stdout is a LineWriter with a 1024-byte
 * buffer). It flushes on each newline written, when the buffer fills,
 * on rs_stdout_flush, on rs_exit and at the end of a panic. A failed write
 * panics with "failed printing to stdout", as print! does (EPIPE included:
 * SIGPIPE is ignored, as Rust ignores it). EBADF counts as success.
 * rs_stderr: unbuffered; errors are ignored.
 * Both are data symbols: pass their address (movw/movt) as the sink.
 */
extern rs_sink rs_stdout;
extern rs_sink rs_stderr;

/* io::stdout().flush(). Panics on a write error. */
void rs_stdout_flush(void);

/* w->write(w, p, n): r0 w, r1 p, r2 n. For the literal pieces of a format
 * string. */
int rs_write(rs_sink *w, const char *p, size_t n);

/*
 * rs_string: the layout of String (and Vec<u8>) that the runtime assumes.
 * 12 bytes: +0 ptr, +4 cap, +8 len. An empty String is {(char *)1, 0, 0}
 * (a dangling, non-null pointer). The buffer comes from rs_alloc with
 * align 1, and grows by doubling.
 */
typedef struct rs_string {
	char *ptr;
	size_t cap;
	size_t len;
} rs_string;

/* rs_string_sink: a sink that appends to a String (format!, write! to a
 * String). 8 bytes: +0 write, +4 string. Initialise it, then pass
 * &sink->base (== sink) as the rs_sink. */
typedef struct rs_string_sink {
	rs_sink base;
	rs_string *s;
} rs_string_sink;

void rs_string_sink_init(rs_string_sink *k, rs_string *s); /* r0 k, r1 s */
void rs_string_push(rs_string *s, const char *p, size_t n); /* r0 s, r1 p, r2 n */
void rs_string_reserve(rs_string *s, size_t extra);         /* r0 s, r1 extra */

/* ------------------------------------------------------------------ */
/* Formatter: what Display::fmt and Debug::fmt receive                */

/*
 * rs_formatter: fmt::Formatter. 8 bytes: +0 out, +4 spec. `fmt(&self,
 * f: &mut Formatter)` gets (r0 self, r1 f). spec is never NULL.
 */
typedef struct rs_formatter {
	rs_sink *out;
	const rs_spec *spec;
} rs_formatter;

/* A fmt function: Display::fmt or Debug::fmt of some type. r0 self, r1 f. */
typedef int (*rs_fmt_fn)(const void *self, rs_formatter *f);

/* ------------------------------------------------------------------ */
/* Formatting primitives                                              */
/*
 * Each formats one value with a spec, as Rust's impl for the type does for
 * the spec's type (Display, Debug, LowerHex, ...). They all take
 * (r0 sink, r1 spec, value...). The spec's type picks the trait; a type the
 * value has no impl for (rustc rejects it) is formatted as Display.
 *
 * Integers: u8, u16, u32 and usize use rs_fmt_u32 (zero-extended);
 * i8, i16 pass sign-extended to their own entry, since `{:x}` of a
 * negative value prints its two's complement in the type's width; isize
 * uses rs_fmt_i32. Precision is ignored except with 'e'/'E'.
 */
int rs_fmt_u32(rs_sink *w, const rs_spec *s, uint32_t v); /* r2 v */
int rs_fmt_i8(rs_sink *w, const rs_spec *s, int32_t v);   /* r2 v */
int rs_fmt_i16(rs_sink *w, const rs_spec *s, int32_t v);  /* r2 v */
int rs_fmt_i32(rs_sink *w, const rs_spec *s, int32_t v);  /* r2 v */
int rs_fmt_u64(rs_sink *w, const rs_spec *s, uint64_t v); /* r2:r3 v */
int rs_fmt_i64(rs_sink *w, const rs_spec *s, int64_t v);  /* r2:r3 v */

/* bool: "true"/"false", padded as a str (Debug is the same). r2 b: 0 or 1. */
int rs_fmt_bool(rs_sink *w, const rs_spec *s, uint32_t b);

/* char, a Unicode scalar value in r2. Display pads it as a one-char str;
 * Debug writes it quoted and escaped ('\n', '\'', '\u{301}') and ignores
 * width, as Rust does. */
int rs_fmt_char(rs_sink *w, const rs_spec *s, uint32_t c);
/* char Display whatever s->type (a formatter's spec is its caller's:
 * Display::fmt of a char inside a Debug impl pads it, G147). */
int rs_fmt_char_pad(rs_sink *w, const rs_spec *s, uint32_t c);

/* &str: r2 ptr, r3 len. Display pads by chars and truncates to precision;
 * Debug writes it quoted and escaped and ignores width and precision. */
int rs_fmt_str(rs_sink *w, const rs_spec *s, const char *p, size_t n);

/* f32 (bits in r2) and f64 (r2:r3). Display: shortest round-trip digits,
 * never an exponent; `1` for 1.0. Debug: the same with at least one
 * fractional digit (`1.0`), but in exponent form below 1e-4 or from 1e16
 * up (`1e16`, `1e-5`). 'e'/'E': shortest digits in exponent form (`1.5e3`).
 * A precision gives exactly that many fractional digits, correctly
 * rounded (ties to even on the exact binary value). NaN is "NaN" (never
 * signed), infinities "inf" and "-inf". -0.0 prints as "-0". */
int rs_fmt_f32(rs_sink *w, const rs_spec *s, float v);
int rs_fmt_f64(rs_sink *w, const rs_spec *s, double v);

/* f.pad(s): pad a str to the formatter's spec (as Display for str).
 * Debug for () is rs_fmt_pad(f, "()", 2). r0 f, r1 p, r2 n. */
int rs_fmt_pad(rs_formatter *f, const char *p, size_t n);
/* a str's Debug through a formatter, whatever its spec's type (G147) */
int rs_fmt_str_dbg(rs_formatter *f, const char *p, size_t n);

/* ------------------------------------------------------------------ */
/* Debug for derived types (#[derive(Debug)], and the debug_* builders) */
/*
 * The generated Debug::fmt(&self, f) for
 *   struct P { x: i32, y: Q }:
 *       rs_dbg d;
 *       rs_dbg_struct_begin(&d, f, "P", 1);
 *       rs_fmt_i32((g = rs_dbg_field(&d, "x", 1))->out, g->spec, self->x);
 *       Q_debug_fmt(&self->y, rs_dbg_field(&d, "y", 1));
 *       return rs_dbg_end(&d);
 *   struct T(i32, Q) or an enum variant B(..):
 *       rs_dbg_tuple_begin(&d, f, "T", 1); then rs_dbg_entry per field.
 *   a tuple (a, b): rs_dbg_tuple_begin(&d, f, "", 0); one-element tuples
 *       get the trailing comma: "(1,)".
 *   () : rs_fmt_pad(f, "()", 2).
 *   a unit struct or fieldless variant: rs_write(f->out, "None", 4)
 *       (Rust writes the name without padding).
 *   [T], Vec<T>: rs_dbg_list_begin, rs_dbg_entry per element.
 *   sets: rs_dbg_set_begin, rs_dbg_entry. maps: rs_dbg_map_begin, then
 *       rs_dbg_key and rs_dbg_value per entry.
 * Each field/entry/key/value call writes the separator and returns the
 * formatter to format that value with: the value's own fmt function gets
 * it. With `{:#?}` (RS_F_ALT) the output is Rust's pretty form, and the
 * returned formatter indents. The field's formatter carries the
 * parent's spec, so `{:5?}` and `{:x?}` reach every field, as in Rust.
 *
 * rs_dbg is the builder's state: 32 bytes, 4-byte aligned, in the caller's
 * frame. Its contents are private to the runtime, and it must not move
 * between begin and end. rs_dbg_end returns nonzero if one of the
 * builder's own writes failed; the caller ORs in the results of the
 * fields' fmt calls (Rust's builders stop at the first error; for
 * stdout, stderr and String nothing fails).
 */
typedef struct rs_pad {
	rs_sink base;
	rs_sink *out;
	uint32_t on_newline;
} rs_pad;

typedef struct rs_dbg {
	rs_formatter *f;
	rs_formatter inner;
	rs_pad pad;
	uint32_t fields;
	uint8_t kind, pretty, err, empty_name;
} rs_dbg;

void rs_dbg_struct_begin(rs_dbg *d, rs_formatter *f, const char *name, size_t n); /* r0-r3 */
void rs_dbg_tuple_begin(rs_dbg *d, rs_formatter *f, const char *name, size_t n);  /* r0-r3 */
void rs_dbg_list_begin(rs_dbg *d, rs_formatter *f);                               /* r0, r1 */
void rs_dbg_set_begin(rs_dbg *d, rs_formatter *f);                                /* r0, r1 */
void rs_dbg_map_begin(rs_dbg *d, rs_formatter *f);                                /* r0, r1 */
rs_formatter *rs_dbg_field(rs_dbg *d, const char *name, size_t n); /* struct: r0-r2 */
rs_formatter *rs_dbg_entry(rs_dbg *d);  /* tuple, list, set: r0 */
rs_formatter *rs_dbg_key(rs_dbg *d);    /* map: r0 */
rs_formatter *rs_dbg_value(rs_dbg *d);  /* map: r0, after its key */
int rs_dbg_end(rs_dbg *d);              /* r0 */

/* ------------------------------------------------------------------ */
/* Panics: all RS_NORETURN                                            */
/*
 * The layout is rustc 1.97's, on stderr:
 *
 *     \n
 *     thread 'main' (PID) panicked at FILE:LINE:COL:\n
 *     MESSAGE\n
 *     note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n
 *
 * (rustc prints the thread id; the main thread's id on Linux is the PID).
 * Then stdout is flushed, errors ignored, and the process exits with
 * status 101. A panic while a panic message is being written (a Debug
 * impl that panics) aborts with SIGABRT, as Rust's double panic does.
 */

/* "index out of bounds: the len is LEN but the index is INDEX".
 * r0 index, r1 len, r2 loc. */
RS_NORETURN void rs_panic_bounds(size_t index, size_t len, const rs_loc *loc);

/* "attempt to add with overflow" and the rest, by kind. r0 kind, r1 loc. */
#define RS_OV_ADD      0 /* attempt to add with overflow */
#define RS_OV_SUB      1 /* attempt to subtract with overflow */
#define RS_OV_MUL      2 /* attempt to multiply with overflow */
#define RS_OV_NEG      3 /* attempt to negate with overflow */
#define RS_OV_SHL      4 /* attempt to shift left with overflow */
#define RS_OV_SHR      5 /* attempt to shift right with overflow */
#define RS_OV_DIV      6 /* attempt to divide with overflow (MIN / -1) */
#define RS_OV_REM      7 /* attempt to calculate the remainder with overflow */
#define RS_OV_DIV_ZERO 8 /* attempt to divide by zero */
#define RS_OV_REM_ZERO 9 /* attempt to calculate the remainder with a divisor of zero */
RS_NORETURN void rs_panic_overflow(uint32_t kind, const rs_loc *loc);

/* The message is the str. panic!("literal"), Option::expect(msg),
 * assert!(c) ("assertion failed: c", built by rsc), unreachable!()
 * ("internal error: entered unreachable code"), todo!() ("not yet
 * implemented"), unimplemented!() ("not implemented").
 * r0 ptr, r1 len, r2 loc. */
RS_NORETURN void rs_panic_str(const char *p, size_t n, const rs_loc *loc);

/* "called `Option::unwrap()` on a `None` value". r0 loc. */
RS_NORETURN void rs_panic_unwrap_none(const rs_loc *loc);

/* "called `Result::unwrap()` on an `Err` value: {err:?}". dbg is E's
 * Debug::fmt; err points at the E. r0 err, r1 dbg, r2 loc. */
RS_NORETURN void rs_panic_unwrap_err(const void *err, rs_fmt_fn dbg, const rs_loc *loc);

/* "called `Result::unwrap_err()` on an `Ok` value: {ok:?}". r0 ok, r1 dbg, r2 loc. */
RS_NORETURN void rs_panic_unwrap_err_ok(const void *ok, rs_fmt_fn dbg, const rs_loc *loc);

/* Result::expect(msg) on Err: "MSG: {err:?}". Result::expect_err on Ok
 * uses it too, with the Ok value.
 * r0 msg ptr, r1 msg len, r2 err, r3 dbg, [stack+0] loc. */
RS_NORETURN void rs_panic_expect_err(const char *p, size_t n, const void *err,
	rs_fmt_fn dbg, const rs_loc *loc);

/* Slice indexing v[a..b] (rsc checks a <= b first, then b <= len, as core
 * does; v[a..] checks a <= len). For a..=b, rsc passes the exclusive end
 * b+1, or b itself when b is usize::MAX. Each prints the values it gets.
 *   "slice index starts at START but ends at END"              r0 start, r1 end, r2 loc
 *   "range end index END out of range for slice of length LEN" r0 end, r1 len, r2 loc
 *   "range start index START out of range for slice of length LEN" r0 start, r1 len, r2 loc */
RS_NORETURN void rs_panic_slice_order(size_t start, size_t end, const rs_loc *loc);
RS_NORETURN void rs_panic_slice_end(size_t end, size_t len, const rs_loc *loc);
RS_NORETURN void rs_panic_slice_start(size_t start, size_t len, const rs_loc *loc);

/* &s[begin..end] on a str when the range is out of bounds, reversed, or
 * not on char boundaries (rsc checks; this picks the message rustc 1.97
 * gives, in its order: start out of bounds, end out of bounds, reversed,
 * start not a boundary, end not a boundary). `s[a..]` passes end = len,
 * `s[..b]` begin = 0.
 * r0 s ptr, r1 s len, r2 begin, r3 end, [stack+0] loc. */
RS_NORETURN void rs_panic_str_slice(const char *s, size_t n, size_t begin,
	size_t end, const rs_loc *loc);

/* assert_eq!(l, r) / assert_ne!(l, r) without a message:
 *   "assertion `left == right` failed\n  left: {l:?}\n right: {r:?}"
 * op: 0 for ==, 1 for !=.
 * r0 op, r1 l, r2 lf, r3 r, [stack+0] rf, [stack+4] loc. */
RS_NORETURN void rs_panic_assert(uint32_t op, const void *l, rs_fmt_fn lf,
	const void *r, rs_fmt_fn rf, const rs_loc *loc);

/*
 * Any other message (panic!("{} {}", a, b), assert_eq! with a message):
 *     rs_sink *w = rs_panic_begin(&LOC);   writes the header
 *     ... rs_write / rs_fmt_* the message to w ...
 *     rs_panic_end();                     newline, note, flush, exit(101)
 * assert_eq!(l, r, "fmt", args):
 *     w = rs_panic_begin(&LOC);
 *     rs_write(w, "assertion `left == right` failed: ", 34); the message;
 *     rs_panic_assert_end(l, lf, r, rf);  the left/right lines, then end
 */
rs_sink *rs_panic_begin(const rs_loc *loc);   /* r0 loc; returns stderr */
RS_NORETURN void rs_panic_end(void);
RS_NORETURN void rs_panic_assert_end(const void *l, rs_fmt_fn lf, const void *r,
	rs_fmt_fn rf);                          /* r0 l, r1 lf, r2 r, r3 rf */

/* ------------------------------------------------------------------ */
/* Allocation                                                         */
/*
 * Over musl malloc; posix_memalign when align > 8. align is a power of
 * two. size 0 returns the dangling pointer (void *)align, and dealloc of
 * size 0 does nothing, so rsc and std need no special case for empty
 * allocations or zero-sized types. Failure calls rs_oom, so these never
 * return NULL.
 */
void *rs_alloc(size_t size, size_t align);        /* r0 size, r1 align */
void *rs_alloc_zeroed(size_t size, size_t align); /* r0 size, r1 align */
/* r0 ptr, r1 old size, r2 align, r3 new size. Either size may be 0. */
void *rs_realloc(void *p, size_t old_size, size_t align, size_t new_size);
void rs_dealloc(void *p, size_t size, size_t align); /* r0 ptr, r1 size, r2 align */
/* "memory allocation of SIZE bytes failed", then abort (SIGABRT), as
 * Rust's default alloc error hook. r0 size, r1 align. */
RS_NORETURN void rs_oom(size_t size, size_t align);

/* ------------------------------------------------------------------ */
/* dyn Trait (plan 3.4)                                               */
/*
 * A vtable, in .rodata: the type's drop glue (fn(&mut T); 0 when it has
 * none), its size and alignment, then the trait's methods in order
 * (rsc's codegen: Cx::vtable). A `&dyn Trait` is two words, the data
 * pointer then the vtable's address.
 */
typedef struct rs_vtable {
	void (*drop)(void *);
	size_t size;
	size_t align;
	/* the methods follow */
} rs_vtable;
/* Drop a Box<dyn Trait>: the vtable's drop on p (if any), then
 * rs_dealloc(p, size, align) (nothing for a zero-sized type).
 * r0 p, r1 vtable. */
void rs_box_dyn_drop(void *p, const rs_vtable *vt);

/* ------------------------------------------------------------------ */
/* Process                                                            */
/*
 * The runtime defines main(argc, argv). It saves the arguments, ignores
 * SIGPIPE, calls the program's entry point, flushes stdout and exits with
 * the status the entry returns.
 *
 * rsc emits the entry point, `rs_user_main`, as a wrapper around the
 * program's `fn main`:
 *   fn main()                   -> calls it, returns 0
 *   fn main() -> Result<(), E>  -> on Err(e), rs_main_err(&e, E_debug_fmt);
 *                                  on Ok, returns 0
 * It takes nothing and returns the exit status in r0.
 */
int rs_user_main(void);

/* std::process::exit: flush stdout (errors ignored), then libc exit(code),
 * so atexit handlers run; a second call (from a handler) _exits. r0 code. */
RS_NORETURN void rs_exit(int32_t code);

/* "Error: {err:?}\n" to stderr, flush stdout, exit status 1, as rustc's
 * Termination for Result. r0 err, r1 dbg. */
RS_NORETURN void rs_main_err(const void *err, rs_fmt_fn dbg);

/* std::env::args: the count, and argument i: its bytes (argv's, not
 * copied and not checked for UTF-8) with the length in *len. Out of range
 * gives NULL and 0. */
uint32_t rs_args_len(void);
const uint8_t *rs_arg(uint32_t i, size_t *len); /* r0 i, r1 len */

/* ------------------------------------------------------------------ */
/* I/O for std's io, fs and env (contract 3.5.1; sys.c, io.c)         */
/*
 * Each returns >= 0 for success or -errno, and retries EINTR. Paths are
 * not NUL-terminated and may be any length (std rejects a path with a
 * NUL before calling).
 */
/* bytes read, 0 at EOF. r0 fd, r1 p, r2 n */
int32_t rs_read(int32_t fd, uint8_t *p, size_t n);
/* writes all n bytes (retrying short writes): n. r0 fd, r1 p, r2 n */
int32_t rs_write_fd(int32_t fd, const uint8_t *p, size_t n);
/* a new fd (O_CLOEXEC, permissions 0666). mode 0: read (File::open); 1:
 * write, create, truncate (File::create); 2: write, create, append; or
 * 0x100 | OpenOptions' bits: read 1, write 2, append 4, truncate 8,
 * create 16, create_new 32, as std's open(2) flags; -EINVAL for what
 * std rejects (no access mode; truncate, create or create_new without
 * write or append; truncate with append but not create_new) and any
 * other mode. r0 path, r1 len, r2 mode */
int32_t rs_open(const uint8_t *path, size_t len, uint32_t mode);
/* 0. An EINTR counts as success (Linux has freed the fd). r0 fd */
int32_t rs_close(int32_t fd);
/* 0. r0 path, r1 len */
int32_t rs_unlink(const uint8_t *path, size_t len);
/* std::env::var_os (env.c): the value's length, *out its bytes (not
 * NUL-terminated for the caller: environ's, valid until the environment
 * changes); -1 when unset (not an error, so not -errno), as for a name
 * that is empty or holds '=' or a NUL. r0 name, r1 len, r2 out */
intptr_t rs_getenv(const uint8_t *name, size_t len, const uint8_t **out);
/* std::env::set_var (env.c): 0, or -EINVAL for a key that is empty or
 * holds '=' or a NUL, or a value with a NUL (std panics on those first).
 * r0 key, r1 klen, r2 value, r3 vlen */
int32_t rs_setenv(const uint8_t *k, size_t klen, const uint8_t *v, size_t vlen);
/* std::env::remove_var (env.c): 0, -EINVAL as rs_setenv. r0 key, r1 klen */
int32_t rs_unsetenv(const uint8_t *k, size_t klen);
/* fs::create_dir: 0. r0 path, r1 len, r2 mode (0777 for std's) */
int32_t rs_mkdir(const uint8_t *path, size_t len, uint32_t mode);
/* fs::remove_dir: 0. r0 path, r1 len */
int32_t rs_rmdir(const uint8_t *path, size_t len);
/* fs::read_dir: a directory fd (O_RDONLY | O_DIRECTORY | O_CLOEXEC), for
 * rs_getdents, closed by rs_close. r0 path, r1 len */
int32_t rs_opendir(const uint8_t *path, size_t len);
/* getdents64 into buf: the bytes of whole records (u64 ino, i64 off, u16
 * reclen, u8 type, the name NUL-terminated, each padded to 8), 0 at the
 * end, -EINVAL when one record doesn't fit. "." and ".." are among them.
 * r0 fd, r1 buf, r2 cap */
int32_t rs_getdents(int32_t fd, uint8_t *buf, size_t cap);
/* readlink(2): the target's length (not NUL-terminated; truncated to cap).
 * r0 path, r1 len, r2 out, r3 cap */
int32_t rs_readlink(const uint8_t *path, size_t len, uint8_t *out, size_t cap);
/* fcntl(2) with an int argument (F_GETFL: 3): its result. r0 fd, r1 cmd,
 * r2 arg */
int32_t rs_fcntl(int32_t fd, int32_t cmd, int32_t arg);
/* BufRead::fill_buf for stdin: the buffered bytes (*len of them), read
 * into the buffer (4 KiB) when it is empty; *len 0 at EOF (and when stdin
 * is closed). An error gives NULL with the errno in *len. r0 len */
const uint8_t *rs_stdin_fill(size_t *len);
/* BufRead::consume: n bytes of what fill gave (at most all of it). r0 n */
void rs_stdin_consume(size_t n);
/* into print!'s line buffer, so the two keep their order: n. Errors are
 * returned, never a panic. r0 p, r1 n */
int32_t rs_stdout_write(const uint8_t *p, size_t n);
/* flush print!'s buffer: 0. Never panics */
int32_t rs_stdout_try_flush(void);
/* unbuffered: n. A closed stderr (EBADF) counts as success. r0 p, r1 n */
int32_t rs_stderr_write(const uint8_t *p, size_t n);
/* musl's strerror text for an errno, its length in *len. r0 code, r1 len */
const uint8_t *rs_strerror(int32_t code, size_t *len);

/* ------------------------------------------------------------------ */
/* Float-to-int `as` casts: saturating, NaN -> 0, truncating toward zero */
/*
 * The float travels as its bits (f32 in r0, f64 in r0:r1). 8- and 16-bit
 * results come back sign- or zero-extended in r0, 32-bit in r0, 64-bit in
 * r0:r1. Pure integer code: they do not depend on libgcc's conversion
 * edge cases.
 */
int32_t rs_f32_to_i8(float x);
int32_t rs_f32_to_i16(float x);
int32_t rs_f32_to_i32(float x);
int64_t rs_f32_to_i64(float x);
uint32_t rs_f32_to_u8(float x);
uint32_t rs_f32_to_u16(float x);
uint32_t rs_f32_to_u32(float x);
uint64_t rs_f32_to_u64(float x);
int32_t rs_f64_to_i8(double x);
int32_t rs_f64_to_i16(double x);
int32_t rs_f64_to_i32(double x);
int64_t rs_f64_to_i64(double x);
uint32_t rs_f64_to_u8(double x);
uint32_t rs_f64_to_u16(double x);
uint32_t rs_f64_to_u32(double x);
uint64_t rs_f64_to_u64(double x);

/* ------------------------------------------------------------------ */
/* 64-bit multiply overflow (mulo.c)                                  */

/*
 * 1 when a * b overflows u64 (i64), else 0. a in r0:r1, b in r2:r3, the
 * answer in r0. The code generator computes the wrapping product itself.
 */
uint32_t rs_mulo_u64(uint64_t a, uint64_t b);
uint32_t rs_mulo_i64(int64_t a, int64_t b);

/* ------------------------------------------------------------------ */
/* Threads (thread.c; contract 3.5.7, G244): std::thread and std::sync */

/*
 * A spawned thread runs f(arg) on a stack of `stack` bytes (0: 64 KiB,
 * at least 16 KiB) that the runtime allocates; name[0..nlen] is its name
 * for a panic (nlen 0: "<unnamed>"). *h gets the handle; 0 or the errno.
 * r0 f, r1 arg, r2 stack, r3 name, then nlen and h on the stack.
 */
typedef void (*rs_thread_fn)(uint8_t *arg);
#define RS_THREAD_STACK (64u << 10)
#define RS_THREAD_STACK_MIN (16u << 10)
int32_t rs_thread_spawn(rs_thread_fn f, uint8_t *arg, size_t stack,
	const uint8_t *name, size_t nlen, uint32_t *h);
/* JoinHandle::join: waits, frees the stack; 0 or the errno. r0 h */
int32_t rs_thread_join(uint32_t h);
/* a dropped JoinHandle: never detached, reaped by a later spawn. r0 h */
void rs_thread_drop(uint32_t h);
/*
 * futex(FUTEX_WAIT_PRIVATE): sleep while *a == expect, at most timeout_ns
 * (~0: no limit); 0 (woken, or spuriously), else EAGAIN (*a != expect) or
 * ETIMEDOUT. r0 a, r1 expect, r2:r3 timeout_ns
 */
uint32_t rs_futex_wait(uint32_t *a, uint32_t expect, uint64_t timeout_ns);
/* futex(FUTEX_WAKE_PRIVATE): wakes up to n waiters on a. r0 a, r1 n */
void rs_futex_wake(uint32_t *a, uint32_t n);
/*
 * Atomics, SeqCst whatever the Ordering (one core). cas: the previous
 * value (== old when it stored new_). rmw: the previous value, *p set to
 * op(previous, v), op one of RS_RMW_*. The 8 forms are AtomicBool's,
 * AtomicU8's and AtomicI8's (one byte, the value in r1/r2's low byte).
 */
#define RS_RMW_XCHG 0
#define RS_RMW_ADD 1
#define RS_RMW_SUB 2
#define RS_RMW_AND 3
#define RS_RMW_OR 4
#define RS_RMW_XOR 5
#define RS_RMW_NAND 6
#define RS_RMW_MAX 7	/* signed */
#define RS_RMW_MIN 8
#define RS_RMW_UMAX 9
#define RS_RMW_UMIN 10
uint32_t rs_atomic_cas(uint32_t *p, uint32_t old, uint32_t new_);
uint32_t rs_atomic_rmw(uint32_t *p, uint32_t op, uint32_t v);
uint32_t rs_atomic_load(const uint32_t *p);
void rs_atomic_store(uint32_t *p, uint32_t v);
uint32_t rs_atomic_cas8(uint8_t *p, uint32_t old, uint32_t new_);
uint32_t rs_atomic_rmw8(uint8_t *p, uint32_t op, uint32_t v);
uint32_t rs_atomic_load8(const uint8_t *p);
void rs_atomic_store8(uint8_t *p, uint32_t v);
/* thread::sleep (EINTR resumed). r0:r1 secs, r2 nanos */
void rs_sleep(uint64_t secs, uint32_t nanos);
/* thread::yield_now */
void rs_yield(void);
/*
 * Around each print!, println!, eprint! and eprintln! (rsc puts them
 * there; io.c): one lock for stdout and stderr, reentrant (a Display that
 * prints), a no-op until the first spawn. io::Stdout's writes take it too.
 */
void rs_out_lock(void);
void rs_out_unlock(void);

#endif
