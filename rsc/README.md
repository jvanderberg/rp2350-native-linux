# rsc

rsc compiles Rust programs directly on a Raspberry Pi RP2350 running this repository's Linux port. From the board's shell you can compile a source file, link it with the board's TinyCC linker, and run the resulting executable. The compiler targets the Cortex-M33 and works within a few MiB of PSRAM on a machine with no MMU.

The compiler is written in `no_std` Rust with `alloc`. Its host build, `rsc-host`, uses the same compiler and emits the same target's code.

Design goals:

- **rustc is the authority.** rustc decides what valid Rust means. For the Rust that rsc accepts, the goal is the same behaviour as a rustc build: which programs compile, what they print, how they exit and where they panic. The output doesn't have to match rustc's in every detail. Anything outside the subset can still be built with rustc on a host.
- **Fit the board.** The compiler binary has a fixed code-size budget (768 KiB of text). Compiling a small program must stay within about 2.5 MiB of memory.
- **Safe by default.** Overflow checks are on (`-C overflow-checks=off` turns them off). The default edition is 2021, and `--edition 2024` is accepted.
- **Reuse the board's toolchain.** rsc writes ELF objects and links them with the board's TinyCC `cc`. It has no linker of its own.

[Compiler design and decisions](../docs/rust-compiler-plan.md)

## What you can write

- **Language.** Structs, enums, pattern matching, references and slices, moves and borrowing, generics, traits, closures, and iterator chains. Supported trait features include associated types and dynamic dispatch through `dyn Trait`.
- **Library.** The bundled Rust library, std-lite, provides familiar types including `Vec`, `String`, `Box`, `Rc`, `RefCell`, `Option`, `Result`, `HashMap`, and `HashSet`. It includes formatting, file I/O, and Unix path operations using `Path` and `PathBuf`. [Library source](std/)
- **Systems code.** Unsized newtypes such as `Path` work. Programs can call C functions and pass pointers to `#[repr(C)]` structs, for example to give libc a buffer with the layout it expects. [Unsized newtype example](tests/run-pass/unsized_newtype.rs) · [C layout example](tests/run-pass/repr_c_ffi.rs)

**Limits.** User-defined `macro_rules!` macros, `i128`/`u128`, and async Rust are outside the subset. Built-in macros such as `println!` work. The standard library API is partial. Thread support is in progress. The coverage audit records individual programs and their outcomes, and the language plan describes the supported forms of features such as closures and iterators. [Coverage audit](../docs/rsc-coverage.md) · [Language details](../docs/rsc-m6-plan.md)

Some accepted programs differ from rustc. For example, a caller can see the concrete type returned by `-> impl Trait`, iterating an array by value allocates, and panic columns can differ after wide characters. Trait upcasting and by-value calls on trait objects are unsupported. [Known differences from rustc](CONTRIBUTING.md#known-differences-from-rustc-accepted)

## Build and use

On the host, run these commands from the repository root with the pinned Rust toolchain. This example compiles the supplied hello program to an Arm object using the embedded std-lite source.

```sh
rsc/build.sh --host
rsc/target/release/rsc-host -Z std=source -c rsc/tests/run-pass/hello.rs -o hello.o
```

For the board, first build the board runtime archive, then run `rsc/harness/pack-board.sh` from the repository root. It builds the compiler and packages it with matching library files in `rsc/target/rsc-board.tar`. Unpack the archive under `/mnt/sd/extras/` on the SD card. The compiler lives at `rsc/rsc` inside that directory, with `std.rmeta`, `libstd.a`, and `librsrt.a` in the adjacent `rsc/lib/`. [Runtime build instructions](runtime/README.md#build) · [Packaging script](harness/pack-board.sh)

From a writable directory on the board, compile and run the packaged example:

```sh
/mnt/sd/extras/rsc/rsc /mnt/sd/extras/rsc/tests/run-pass/hello.rs -o hello
./hello
```

## How a compile works

1. The lexer and parser turn source into syntax trees with source spans. [Syntax](src/syntax/)
2. Semantic analysis resolves names, checks types, and instantiates generic functions. [Semantic analysis](src/sema/)
3. The IR builder represents each function body as a control-flow graph. [Intermediate representation](src/ir/)
4. The borrow checker checks initialization, moves, and loans. Drop elaboration inserts the operations that destroy values. [Borrow checking](src/borrowck/)
5. The backend lowers the IR to Thumb-2 instructions, allocates registers, and writes a relocatable ELF object. [Code generation](src/codegen/)
6. The driver invokes the board's `cc` to link the object with compiled std-lite (`libstd.a`) and the C runtime (`librsrt.a`), producing a Linux ATRANS executable. [Driver](src/driver.rs) · [Runtime ABI](runtime/rsrt.h)

## Memory and program size

The compiler processes function bodies individually so it can release their IR as it goes. The memory test budgets **2.5 MiB (2,560 KiB) peak** for compiling a small run-pass program of **200 source lines or fewer** to an object. It measures the board compiler under emulation and reports larger programs separately. [Memory test and measurement method](harness/memcheck.sh)

On the board, rsc compiled **mc-rs**, a roughly **6,700-line** Rust port of a Midnight Commander–style file manager, in **36.7 seconds** at a **3,108 KiB peak**. The port exercised slice splitting, integer type inference around casts, UTF-8 encoding, and C callbacks for signal handlers. It uncovered gaps in all four that have since been fixed. rsc compiles a user crate as a whole, so a larger program needs a sufficiently large free memory block. One low-memory build attempt hung the board.

## Testing

From the repository root, run:

```sh
(cd rsc && cargo test)       # compiler unit tests
rsc/std-tests/run.sh         # std-lite against Rust's standard library
rsc/harness/run.sh           # run-pass and borrow-checker comparisons
```

For the differential suites, set up the native runner or Docker environment first. Run-pass compares program output and exit or panic behavior against a 32-bit Arm rustc build. The borrow-checker suite compares acceptance and diagnostics, recording cases where rsc misses an error. [Harness setup and test commands](harness/README.md)

The fuzzer generates programs and minimizes differences from rustc. The coverage suite uses small, named probes so you can look up a particular language feature or library method. [Differential fuzzer](harness/fuzz/README.md) · [Running coverage probes](tests/coverage/README.md)

## Working on rsc

The contributor guide covers ownership, compiler interfaces, runtime layout, and development conventions. [CONTRIBUTING.md](CONTRIBUTING.md)
