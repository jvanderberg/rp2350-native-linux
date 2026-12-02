//! The driver: the command line and the passes it runs, shared by the board
//! binary (`src/bin/rsc/`) and the host one (`src/bin/host.rs`). Everything
//! it touches goes through [`crate::sys::Sys`]. Owner: the infra workstream.
//!
//! Phase 1: it parses the options, reads the input and reports on it. It
//! compiles nothing yet: with an output requested (`-o`, `-c`, `--emit`)
//! it says so and exits 1.
//!
//! No `core::fmt` here (plan 6.1): text is built with `Out`.

use alloc::string::String;
use alloc::vec::Vec;
use crate::sys::{errno_text, Sys};

/// `rsc --version` (build.rs: the package version and BUILD_ID).
pub use crate::meta::VERSION;

/// Exit statuses, as rustc's: 0 success, 1 a compile error; 2 a usage
/// error; 101 an internal error (a panic in rsc).
pub const EXIT_OK: i32 = 0;
pub const EXIT_ERROR: i32 = 1;
pub const EXIT_USAGE: i32 = 2;

const USAGE: &str = "usage: rsc [OPTIONS] INPUT.rs [FILE.c|FILE.o..]
  -o PATH                 output file (default: INPUT without .rs)
  -c                      object file only (--emit=obj)
  --emit=KIND[,KIND]      link (default), obj, metadata, ir, lir, listing
  --parse-only            parse, then stop
  --edition 2021|2024     the language edition (default 2021)
  -C overflow-checks=on|off
  -O, -C opt-level=N      accepted and ignored: rsc has one level
  -g                      keep the symbol table at link time
  -W unchecked            say where borrow checking was skipped
  -Z time-passes          pass times and peak memory, to stderr
  -Z spawn -- PROG ARG..  run PROG, wait, report its status (a test of spawn)
  -Z alloc-stress         exercise the allocator, check it, report (a test)
  -Z regalloc=off         lowering v0: every local in a frame slot (the reference; host only)
  -V, --version
  -h, --help
";

pub use crate::syntax::Edition;

pub const EMIT_LINK: u8 = 1;
pub const EMIT_OBJ: u8 = 2;
pub const EMIT_METADATA: u8 = 4;
pub const EMIT_IR: u8 = 8;
pub const EMIT_LIR: u8 = 16;
pub const EMIT_LISTING: u8 = 32;

#[derive(Debug)]
pub struct Options<'a> {
    pub input: Option<&'a str>,
    /// `.c` and `.o` inputs, passed to cc at link time (after the object)
    pub link_inputs: Vec<&'a str>,
    pub output: Option<&'a str>,
    /// EMIT_* bits; 0 means "not given" (link, or nothing in phase 1)
    pub emit: u8,
    pub parse_only: bool,
    pub edition: Edition,
    pub overflow_checks: bool,
    pub debug: bool,
    pub warn_unchecked: bool,
    pub time_passes: bool,
    pub spawn: Option<&'a [&'a str]>,
    pub alloc_stress: bool,
    /// the LIR (the default); `-Z regalloc=off`: every local in a frame
    /// slot (lowering v0)
    pub regalloc: bool,
    /// `-Z build-std -o DIR`: std-lite as a library, DIR/libstd.a and
    /// DIR/std.rmeta, with no input (host only)
    pub build_std: bool,
    /// `-Z std=source`: std from the source embedded in rsc-host, not from
    /// RUNTIME/std.rmeta and libstd.a (host only; for one step:
    /// docs/rsc-m5-rmeta.md)
    pub std_source: bool,
    pub help: bool,
    pub version: bool,
}

/// Text built without core::fmt.
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn new() -> Out {
        Out(Vec::new())
    }
    pub fn s(&mut self, s: &str) -> &mut Out {
        self.0.extend_from_slice(s.as_bytes());
        self
    }
    pub fn u(&mut self, mut v: u64) -> &mut Out {
        let mut b = [0u8; 20];
        let mut i = b.len();
        loop {
            i -= 1;
            b[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.0.extend_from_slice(&b[i..]);
        self
    }
    pub fn i(&mut self, v: i64) -> &mut Out {
        if v < 0 {
            self.s("-");
        }
        self.u(v.unsigned_abs())
    }
    pub fn as_str(&self) -> &str {
        // only ever extended with str and ASCII digits
        core::str::from_utf8(&self.0).unwrap_or("")
    }
}

fn err(sys: &mut dyn Sys, msg: &str) {
    sys.stderr("rsc: error: ");
    sys.stderr(msg);
    sys.stderr("\n");
}

fn usage_err(sys: &mut dyn Sys, msg: &str, arg: &str) -> Result<Options<'static>, i32> {
    let mut o = Out::new();
    o.s(msg).s(": ").s(arg).s("\n");
    sys.stderr("rsc: error: ");
    sys.stderr(o.as_str());
    sys.stderr("try 'rsc --help'\n");
    Err(EXIT_USAGE)
}

fn on_off(v: &str) -> Option<bool> {
    match v {
        "on" | "yes" | "y" | "true" => Some(true),
        "off" | "no" | "n" | "false" => Some(false),
        _ => None,
    }
}

fn emit_kind(k: &str) -> u8 {
    match k {
        "link" => EMIT_LINK,
        "obj" => EMIT_OBJ,
        "metadata" => EMIT_METADATA,
        "ir" => EMIT_IR,
        "lir" => EMIT_LIR,
        "listing" => EMIT_LISTING,
        _ => 0,
    }
}

/// `args` without the program name.
pub fn parse<'a>(sys: &mut dyn Sys, args: &'a [&'a str]) -> Result<Options<'a>, i32> {
    let mut o = Options {
        input: None,
        link_inputs: Vec::new(),
        output: None,
        emit: 0,
        parse_only: false,
        edition: Edition::E2021,
        overflow_checks: true,
        debug: false,
        warn_unchecked: false,
        time_passes: false,
        spawn: None,
        alloc_stress: false,
        regalloc: true,
        build_std: false,
        std_source: false,
        help: false,
        version: false,
    };
    let mut i = 0;
    // the value of an option given as "-x V", "-xV" or "--opt=V"
    fn value<'a>(args: &'a [&'a str], i: &mut usize, flag: &str) -> Option<&'a str> {
        let a = args[*i];
        if a.len() > flag.len() {
            let rest = &a[flag.len()..];
            return Some(rest.strip_prefix('=').unwrap_or(rest));
        }
        *i += 1;
        args.get(*i).copied()
    }
    while i < args.len() {
        let a = args[i];
        match a {
            "-h" | "--help" => o.help = true,
            "-V" | "--version" => o.version = true,
            "-c" => o.emit |= EMIT_OBJ,
            "-g" => o.debug = true,
            "-O" => {}
            "--parse-only" => o.parse_only = true,
            _ if a.starts_with("-o") => match value(args, &mut i, "-o") {
                Some(v) if !v.is_empty() => o.output = Some(v),
                _ => return usage_err(sys, "-o needs a path", a),
            },
            _ if a.starts_with("--emit") => {
                let Some(v) = value(args, &mut i, "--emit") else {
                    return usage_err(sys, "--emit needs a kind", a);
                };
                for k in v.split(',') {
                    match emit_kind(k) {
                        0 => return usage_err(sys, "unknown --emit kind", k),
                        b => o.emit |= b,
                    }
                }
            }
            _ if a.starts_with("--edition") => match value(args, &mut i, "--edition") {
                Some("2021") => o.edition = Edition::E2021,
                Some("2024") => o.edition = Edition::E2024,
                Some(v) => return usage_err(sys, "unsupported edition (2021 or 2024)", v),
                None => return usage_err(sys, "--edition needs a year", a),
            },
            _ if a.starts_with("-C") => {
                let v = value(args, &mut i, "-C").unwrap_or("");
                let (k, val) = match v.find('=') {
                    Some(p) => (&v[..p], &v[p + 1..]),
                    None => (v, ""),
                };
                match k {
                    "overflow-checks" => match on_off(if val.is_empty() { "on" } else { val }) {
                        Some(b) => o.overflow_checks = b,
                        None => return usage_err(sys, "-C overflow-checks takes on or off", val),
                    },
                    "opt-level" => {}
                    "debuginfo" => o.debug = val != "0",
                    _ => return usage_err(sys, "unknown -C option", v),
                }
            }
            _ if a.starts_with("-W") => match value(args, &mut i, "-W") {
                Some("unchecked") => o.warn_unchecked = true,
                Some(v) => return usage_err(sys, "unknown -W option", v),
                None => return usage_err(sys, "-W needs a name", a),
            },
            _ if a.starts_with("-Z") => match value(args, &mut i, "-Z") {
                Some("time-passes") => o.time_passes = true,
                Some("alloc-stress") => o.alloc_stress = true,
                Some("regalloc=off") => o.regalloc = false,
                Some("build-std") if cfg!(not(feature = "board")) => o.build_std = true,
                // (the board has no embedded std)
                Some("std=source") if cfg!(not(feature = "board")) => o.std_source = true,
                // the LIR, the default (`lir` from when it wasn't)
                Some("regalloc=on" | "regalloc=lir") => o.regalloc = true,
                Some("spawn") => {
                    let rest = &args[i + 1..];
                    let rest = match rest.first() {
                        Some(&"--") => &rest[1..],
                        _ => rest,
                    };
                    if rest.is_empty() {
                        return usage_err(sys, "-Z spawn needs a program", a);
                    }
                    o.spawn = Some(rest);
                    i = args.len();
                    continue;
                }
                Some(v) => return usage_err(sys, "unknown -Z option", v),
                None => return usage_err(sys, "-Z needs a name", a),
            },
            "-" => return usage_err(sys, "reading the input from stdin is not supported", a),
            _ if a.starts_with('-') => return usage_err(sys, "unknown option", a),
            _ if a.ends_with(".c") || a.ends_with(".o") => o.link_inputs.push(a),
            _ => {
                if o.input.is_some() {
                    return usage_err(sys, "more than one input", a);
                }
                o.input = Some(a);
            }
        }
        i += 1;
    }
    Ok(o)
}

/// `INPUT` without its `.rs` and directories: the default output name.
pub fn default_output(input: &str) -> &str {
    let base = match input.rfind('/') {
        Some(p) => &input[p + 1..],
        None => input,
    };
    base.strip_suffix(".rs").unwrap_or(base)
}

fn spawn_test(sys: &mut dyn Sys, argv: &[&str]) -> i32 {
    match sys.spawn_wait(argv, &[("RSC_SPAWN_TEST", "1")]) {
        Ok(st) => {
            let mut o = Out::new();
            o.s("spawn: ").s(argv[0]).s(": status ").i(st as i64).s("\n");
            sys.stdout(&o.0);
            EXIT_OK
        }
        Err(e) => {
            let mut o = Out::new();
            o.s("cannot run ").s(argv[0]).s(": ").s(errno_text(e));
            err(sys, o.as_str());
            EXIT_ERROR
        }
    }
}

fn report_heap(sys: &mut dyn Sys, what: &str) {
    if let Some((now, peak)) = sys.heap_stats() {
        let mut o = Out::new();
        o.s("heap ").s(what).s(": mapped ").u(now as u64 / 1024).s(" KiB, peak ").u(peak as u64 / 1024).s(" KiB\n");
        sys.stdout(&o.0);
    }
}

/// Random allocations, growth, shrinking and frees in any order, each
/// block filled with a pattern that is checked before it is freed. Then
/// everything is freed: on the board, the mapped bytes must fall back.
fn alloc_stress(sys: &mut dyn Sys) -> i32 {
    const SLOTS: usize = 250; // a peak of about 1.5 MiB: the board has 4 MiB
    let mut seed: u32 = 12345;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    fn fill(v: &mut Vec<u8>, tag: u8) {
        for (i, b) in v.iter_mut().enumerate() {
            *b = tag ^ (i as u8);
        }
    }
    fn ok(v: &[u8], tag: u8) -> bool {
        v.iter().enumerate().all(|(i, &b)| b == tag ^ (i as u8))
    }
    report_heap(sys, "before");
    let mut slots: Vec<Option<(Vec<u8>, u8)>> = Vec::new();
    slots.resize_with(SLOTS, || None);
    let mut bad = 0u32;
    for round in 0..60_000u32 {
        let r = rand();
        let i = (r as usize >> 8) % SLOTS;
        let size = match r & 15 {
            0 => (rand() % 64_000) as usize,
            1..=3 => (rand() % 8_000) as usize,
            _ => (rand() % 600) as usize,
        };
        let tag = round as u8;
        match (r >> 4) & 3 {
            // a new block, or a replacement
            0 | 1 => {
                if let Some((v, t)) = &slots[i] {
                    bad += !ok(v, *t) as u32;
                }
                let mut v = alloc::vec![0u8; size];
                fill(&mut v, tag);
                slots[i] = Some((v, tag));
            }
            // growth by push, as a Vec grows
            2 => {
                if let Some((v, t)) = &mut slots[i] {
                    let t = *t;
                    for _ in 0..(size % 3000) {
                        let n = v.len();
                        v.push(t ^ (n as u8));
                    }
                    bad += !ok(v, t) as u32;
                }
            }
            // shrinking, or a free
            _ => {
                if let Some((v, t)) = &mut slots[i] {
                    let t = *t;
                    if r & 0x100 != 0 {
                        v.truncate(v.len() / 3);
                        v.shrink_to_fit();
                        bad += !ok(v, t) as u32;
                    } else {
                        bad += !ok(v, t) as u32;
                        slots[i] = None;
                    }
                }
            }
        }
    }
    report_heap(sys, "busy");
    for s in slots.iter() {
        if let Some((v, t)) = s {
            bad += !ok(v, *t) as u32;
        }
    }
    drop(slots);
    report_heap(sys, "after");
    // everything is free: what stays mapped is the kept empty chunks and
    // the driver's own few blocks, not the 1-2 MiB the test used
    let mut leaked = false;
    if let Some((now, _)) = sys.heap_stats() {
        leaked = now > 128 * 1024;
    }
    let mut o = Out::new();
    o.s("alloc-stress: ").s(if bad != 0 { "CORRUPT" } else if leaked { "NOT RETURNED" } else { "ok" });
    o.s(", ").u(bad as u64).s(" bad blocks\n");
    sys.stdout(&o.0);
    if bad == 0 && !leaked { EXIT_OK } else { EXIT_ERROR }
}

/// The whole driver: `args` without the program name; the exit status.
pub fn run(sys: &mut dyn Sys, args: &[&str]) -> i32 {
    let t0 = sys.now_us();
    let opts = match parse(sys, args) {
        Ok(o) => o,
        Err(st) => return st,
    };
    if opts.help {
        sys.stdout(USAGE.as_bytes());
        return EXIT_OK;
    }
    if opts.version {
        sys.stdout(VERSION.as_bytes());
        sys.stdout(b"\n");
        return EXIT_OK;
    }
    if let Some(argv) = opts.spawn {
        return spawn_test(sys, argv);
    }
    if opts.alloc_stress {
        return alloc_stress(sys);
    }
    if cfg!(not(feature = "board")) && opts.build_std {
        return build_std(sys, &opts);
    }
    let Some(input) = opts.input else {
        err(sys, "no input file");
        sys.stderr(USAGE);
        return EXIT_USAGE;
    };
    let src = match sys.read_file(input) {
        Ok(s) => s,
        Err(e) => {
            let mut o = Out::new();
            o.s("cannot read ").s(input).s(": ").s(errno_text(e));
            err(sys, o.as_str());
            return EXIT_ERROR;
        }
    };
    if core::str::from_utf8(&src).is_err() {
        let mut o = Out::new();
        o.s(input).s(": not valid UTF-8");
        err(sys, o.as_str());
        return EXIT_ERROR;
    }
    let t1 = sys.now_us();
    let lines = src.iter().filter(|&&b| b == b'\n').count()
        + (!src.is_empty() && src[src.len() - 1] != b'\n') as usize;

    let mut o = Out::new();
    o.s(input).s(": ").u(src.len() as u64).s(" bytes, ").u(lines as u64).s(" lines; edition ");
    o.s(match opts.edition {
        Edition::E2021 => "2021",
        Edition::E2024 => "2024",
    });
    o.s(", overflow checks ").s(if opts.overflow_checks { "on" } else { "off" });
    let wants_output = opts.emit != 0 || opts.output.is_some();
    if wants_output {
        let out: String = match opts.output {
            Some(p) => String::from(p),
            None => {
                let mut s = String::from(default_output(input));
                if opts.emit & EMIT_OBJ != 0 {
                    s.push_str(".o");
                }
                s
            }
        };
        o.s("; output ").s(&out);
    }
    o.s("\n");
    if opts.emit & EMIT_IR == 0 {
        sys.stdout(&o.0);
    }

    if opts.time_passes {
        let mut t = Out::new();
        t.s("time: read ").u((t1 - t0) / 1000).s(" ms; peak memory ").u(sys.peak_kib() as u64).s(" KiB\n");
        sys.stderr(t.as_str());
    }
    if opts.parse_only {
        return parse_only(sys, input, src, opts.edition, opts.time_passes);
    }
    if wants_output {
        let out: String = match opts.output {
            Some(p) => String::from(p),
            None => {
                let mut s = String::from(default_output(input));
                if opts.emit & (EMIT_OBJ | EMIT_LINK) == EMIT_OBJ {
                    s.push_str(".o");
                }
                s
            }
        };
        // --emit=ir or --emit=metadata alone: checked, nothing to build
        let codegen = !(opts.emit & (EMIT_OBJ | EMIT_LINK) == 0 && (opts.output.is_none() || opts.emit & EMIT_METADATA != 0));
        let Some(fe) = front_end(sys, &opts, input, src, codegen) else {
            return EXIT_ERROR;
        };
        let Some(session) = fe.session else {
            return EXIT_OK;
        };
        let mut tcx = fe.tcx;
        let t0 = sys.now_us();
        let mut r = fe.cg_err.map_or_else(|| session.finish_obj(&mut tcx), Err);
        // a std fn decoded on demand that could not be read (the file
        // changed or went away mid-compile): a placeholder was used
        if tcx.fns.load_failed() || tcx.data.load_failed() {
            r = Err(String::from("std.rmeta: a read failed during the compile"));
        }
        if opts.emit & (EMIT_OBJ | EMIT_LINK) == EMIT_OBJ {
            // nothing runs after the object is written: the process's
            // exit frees the tables (std's: about 1.3M instructions to
            // free one by one)
            core::mem::forget(tcx);
        } else {
            // a link spawns cc: freed chunks go back to the system first
            drop(tcx);
        }
        let cg_us = fe.cg_us + (sys.now_us() - t0);
        return build(sys, &opts, r, cg_us, &out);
    }
    EXIT_OK
}

// ----------------------------------------------------------------------
// Objects and the link (workstream F: -c, -o)

/// What [`front_end`] hands to the build.
struct FrontEnd {
    tcx: crate::ty::Tcx,
    /// Code generation with every body lowered (None: not asked for).
    session: Option<crate::codegen::lower::Session>,
    /// Code generation's first error, if a body could not be lowered.
    cg_err: Option<String>,
    /// Time spent lowering bodies.
    cg_us: u64,
    /// `-Z build-std`: the library's `.rmeta`.
    rmeta: Option<Vec<u8>>,
}

/// Source to checked IR to code, one body at a time (plan 4): semantic
/// analysis (workstream E) hands each body to `Front`, which prints it
/// for `--emit=ir` (to stdout, or to `-o` when IR is the only output),
/// runs move and borrow checking (workstream G) on it, lowers it into
/// the object (workstream F's `Session`, when `codegen`) and drops it.
/// After the first error of any kind it only checks. Prints the
/// diagnostics, analysis's before borrowck's (as rustc).
fn front_end(sys: &mut dyn Sys, opts: &Options, input: &str, src: Vec<u8>, codegen: bool) -> Option<FrontEnd> {
    let t0 = sys.now_us();
    // (no library builds on the board: none of the writer is there)
    let lib = cfg!(not(feature = "board")) && opts.build_std;
    let sopts = crate::sema::Options { edition: opts.edition, overflow_checks: opts.overflow_checks, probe: None, all_std: lib, lib };
    let mut diags = Vec::new();
    // the source for diagnostics and panic columns (sema owns `src`)
    let keep = src.clone();
    let only_ir = opts.emit & !EMIT_IR == 0;
    let ir_to_file = opts.emit & EMIT_IR != 0 && only_ir && opts.output.is_some();
    let cg = crate::codegen::lower::CgOpts { regalloc: opts.regalloc, lib };
    let std = if lib || opts.std_source { None } else { Some(open_std(sys)?) };
    let mut front = Front {
        sys,
        emit_ir: opts.emit & EMIT_IR != 0,
        ir_text: if ir_to_file { Some(Vec::new()) } else { None },
        session: if codegen { Some(crate::codegen::lower::Session::new(&cg)) } else { None },
        cg_err: None,
        cg_us: 0,
        spill: Vec::new(),
        spill_file: None,
        spill_lens: Vec::new(),
        out: opts.output.unwrap_or(input),
        blob: Vec::new(),
        bc_diags: Vec::new(),
        bc_errors: 0,
        failed: false,
        bc_us: 0,
        ir_bodies: 0,
        warn_unchecked: opts.warn_unchecked,
        loaded: Vec::new(),
        files: Vec::new(),
        #[cfg(not(feature = "board"))]
        rmeta: lib.then(|| crate::meta::RmetaWriter::new(crate::meta::rmeta::STD)),
    };
    let krate = crate::sema::analyze_with_std(input, src, sopts, std, &mut diags, &mut front);
    let Front { sys, ir_text, mut session, mut cg_err, mut cg_us, spill, spill_file, spill_lens, bc_diags, bc_errors, bc_us, loaded, files, .. } = front;
    let t1 = sys.now_us();
    let srcs = DiagFiles { input, root: &keep, loaded: &loaded, files: &files };
    print_diags(sys, &srcs, &diags);
    print_diags(sys, &srcs, &bc_diags);
    if opts.time_passes {
        let mut t = Out::new();
        t.s("time: analysis ").u((t1 - t0 - bc_us - cg_us) / 1000).s(" ms, borrowck ").u(bc_us / 1000).s(" ms; peak memory ").u(sys.peak_kib() as u64).s(" KiB\n");
        sys.stderr(t.as_str());
    }
    if let (Some(text), Some(path)) = (ir_text, opts.output) {
        if write_out(sys, path, &text) != EXIT_OK {
            return None;
        }
    }
    let mut krate = krate?;
    if bc_errors > 0 {
        return None;
    }
    // codegen, analysis's tables gone (G190): the bodies in the order they
    // came, the scratch file's chunks first (read back into one buffer),
    // each chunk of the spill freed once lowered
    if let Some(s) = &mut session {
        let t0 = sys.now_us();
        let mut lower = |chunk: &[u8], cg_err: &mut Option<String>| {
            let mut rd = crate::meta::leb::Rd::new(chunk);
            while cg_err.is_none() && !rd.at_end() {
                let r = rd.bytes().and_then(|b| crate::meta::decode_body(b, &Default::default())).map_err(|e| String::from(e.msg())).and_then(|b| s.add_body(&mut krate.tcx, &b, &[&keep]));
                if let Err(e) = r {
                    *cg_err = Some(e);
                }
            }
        };
        if let Some(mut f) = spill_file {
            let (mut buf, mut off) = (Vec::new(), 0);
            for n in spill_lens {
                buf.resize(n as usize, 0);
                if let Err(e) = f.read_at(off, &mut buf) {
                    cg_err.get_or_insert_with(|| {
                        let mut m = String::from("cannot read the scratch file: ");
                        m.push_str(errno_text(e));
                        m
                    });
                }
                off += n as u64;
                lower(&buf, &mut cg_err);
            }
        }
        for chunk in spill {
            lower(&chunk, &mut cg_err);
        }
        cg_us += sys.now_us() - t0;
    }
    if cg_err.is_some() {
        session = None;
    }
    let session = if codegen { session.or_else(|| Some(crate::codegen::lower::Session::new(&cg))) } else { None };
    // the .rmeta's tables, and sema's section (Crate::std_sema)
    #[cfg(not(feature = "board"))]
    let rmeta = front.rmeta.map(|w| {
        // twice: the second without the types no reader of the first asks for
        let first = w.finish(&krate.tcx, &krate.sy, &krate.std_sema, None);
        match crate::sema::Sema::std_tys_used(first.clone()) {
            Ok(keep) => w.finish(&krate.tcx, &krate.sy, &krate.std_sema, Some(&keep)),
            Err(_) => first,
        }
    });
    #[cfg(feature = "board")]
    let rmeta = None;
    Some(FrontEnd { tcx: krate.tcx, session, cg_err, cg_us, rmeta })
}

/// The size of a chunk of `Front::spill`.
const SPILL_CHUNK: usize = 8 * 1024;

/// The driver's `BodySink`.
struct Front<'a> {
    sys: &'a mut dyn Sys,
    emit_ir: bool,
    /// The IR text when it goes to a file (else each body goes to stdout).
    ir_text: Option<Vec<u8>>,
    /// Code generation, until the first error of any kind.
    session: Option<crate::codegen::lower::Session>,
    cg_err: Option<String>,
    cg_us: u64,
    /// The bodies for `session`, encoded (meta::encode_body, length first)
    /// as analysis hands them over, in chunks of about SPILL_CHUNK: they
    /// are lowered once analysis is done and its tables are freed. Each
    /// full chunk goes to a scratch file where the system has one (G216:
    /// std_btree's 162 KB held from analysis through codegen); `spill`
    /// then holds the one being filled, and chunks after a failed write.
    spill: Vec<Vec<u8>>,
    spill_file: Option<alloc::boxed::Box<dyn crate::sys::FileAt>>,
    /// The lengths of the chunks in `spill_file`, in order.
    spill_lens: Vec<u32>,
    /// The output (or the input): its directory is the scratch space's
    /// last choice ([`scratch_dir`]).
    out: &'a str,
    blob: Vec<u8>,
    /// Borrowck's diagnostics, printed after analysis's.
    bc_diags: Vec<crate::diag::Diag>,
    bc_errors: usize,
    failed: bool,
    bc_us: u64,
    ir_bodies: u32,
    /// `-W unchecked`: print borrowck's `unchecked:` notes (as warnings).
    warn_unchecked: bool,
    /// The files of `mod NAME;` items, as (path, text).
    loaded: Vec<(String, Vec<u8>)>,
    /// Analysis's file table (for the diagnostics' file names).
    files: Vec<crate::ty::SourceFile>,
    /// `-Z build-std`: the `.rmeta` being written, with each generic
    /// body as borrowck leaves it (its drops elaborated). Not on the
    /// board: no library builds there, and none of the writer.
    #[cfg(not(feature = "board"))]
    rmeta: Option<crate::meta::RmetaWriter>,
}

impl Front<'_> {
    fn print_ir(&mut self, tcx: &crate::ty::Tcx, sy: &crate::syntax::intern::Interner, body: &crate::ir::Body) {
        if self.emit_ir {
            // a blank line between bodies, as print_crate
            let mut text = String::new();
            if self.ir_bodies > 0 {
                text.push('\n');
            }
            self.ir_bodies += 1;
            text.push_str(&crate::ir::print::print_body(tcx, sy, body));
            match &mut self.ir_text {
                Some(t) => t.extend_from_slice(text.as_bytes()),
                None => self.sys.stdout(text.as_bytes()),
            }
        }
    }

    /// Borrow-check `body` and, without errors, elaborate its drops (the
    /// Drop terminators codegen sees always find their place initialized).
    fn borrowck(&mut self, tcx: &mut crate::ty::Tcx, body: &mut crate::ir::Body) {
        use crate::diag::Level;
        let t0 = self.sys.now_us();
        let mut diags = crate::borrowck::check_and_elaborate(tcx, body);
        self.bc_us += self.sys.now_us() - t0;
        // the `unchecked:` notes are `-W unchecked`'s: warnings with it,
        // dropped without it
        let unchecked = |d: &crate::diag::Diag| d.level == Level::Note && d.msg.starts_with("unchecked:");
        if self.warn_unchecked {
            for d in diags.iter_mut().filter(|d| unchecked(d)) {
                d.level = Level::Warning;
            }
        } else {
            diags.retain(|d| !unchecked(d));
        }
        let errs = diags.iter().filter(|d| d.level == Level::Error).count();
        self.bc_errors += errs;
        self.bc_diags.extend(diags);
        if errs > 0 {
            crate::sema::BodySink::failed(self);
        }
    }
}

impl crate::sema::BodySink for Front<'_> {
    fn load_file(&mut self, path: &str) -> Option<Vec<u8>> {
        let src = self.sys.read_file(path).ok()?;
        self.loaded.push((String::from(path), src.clone()));
        Some(src)
    }
    fn files(&mut self, files: &[crate::ty::SourceFile]) {
        self.files = files.to_vec();
    }
    fn body(&mut self, tcx: &mut crate::ty::Tcx, sy: &crate::syntax::intern::Interner, mut body: crate::ir::Body) {
        self.print_ir(tcx, sy, &body);
        // an instance was borrow-checked (and its drops elaborated) as its
        // generic body
        if tcx.func(body.func).instance_of.is_none() {
            self.borrowck(tcx, &mut body);
        }
        if self.failed {
            return;
        }
        if self.session.is_some() {
            self.blob.clear();
            crate::meta::encode_body(&body, &mut self.blob);
            drop(body);
            let n = self.blob.len() + 5;
            if self.spill.last().is_none_or(|c| c.len() + n > c.capacity()) && !self.spill_out(n) {
                self.spill.push(Vec::with_capacity(n.max(SPILL_CHUNK)));
            }
            if let Some(c) = self.spill.last_mut() {
                crate::meta::leb::bytes(c, &self.blob);
            }
        }
    }

    fn generic_body(&mut self, tcx: &mut crate::ty::Tcx, sy: &crate::syntax::intern::Interner, body: &mut crate::ir::Body) {
        self.print_ir(tcx, sy, body);
        self.borrowck(tcx, body);
        #[cfg(not(feature = "board"))]
        if let (false, Some(w)) = (self.failed, &mut self.rmeta) {
            w.body(body);
        }
    }

    fn failed(&mut self) {
        self.failed = true;
        self.session = None;
        self.spill = Vec::new();
        self.spill_file = None;
    }
}

impl Front<'_> {
    /// The full chunk being filled (the only one in memory) to the scratch
    /// file, its buffer emptied for `n` more bytes; false: it stays (no
    /// scratch file, a failed write, or chunks in memory already).
    fn spill_out(&mut self, n: usize) -> bool {
        let [c] = &mut self.spill[..] else { return false };
        if self.spill_file.is_none() {
            let d = scratch_dir(self.sys, self.out);
            match self.sys.scratch_file(&d) {
                Ok(f) => self.spill_file = Some(f),
                // (no file is tried again: `spill` grows past one chunk)
                Err(_) => return false,
            }
        }
        if self.spill_file.as_mut().is_none_or(|f| f.append(c).is_err()) {
            return false;
        }
        self.spill_lens.push(c.len() as u32);
        c.clear();
        c.reserve(n);
        true
    }
}

/// The crate's files, for diagnostics: the root is `input`, file 0.
struct DiagFiles<'a> {
    input: &'a str,
    root: &'a [u8],
    loaded: &'a [(String, Vec<u8>)],
    files: &'a [crate::ty::SourceFile],
}

impl DiagFiles<'_> {
    /// The name, line and column of byte `at` of file `f`.
    fn place(&self, f: crate::diag::FileId, at: u32) -> (&str, u64, u64) {
        let i = f.0 as usize;
        if i == 0 || i >= self.files.len() {
            let (l, c) = line_col(self.root, at);
            return (self.input, l, c);
        }
        let sf = &self.files[i];
        if let Some((_, src)) = self.loaded.iter().find(|x| x.0 == sf.name) {
            let (l, c) = line_col(src, at);
            return (&sf.name, l, c);
        }
        let (line, start) = sf.line_of(at);
        (&sf.name, line as u64 + 1, (at - start) as u64 + 1)
    }
}

/// Diagnostics, rustc-style: `FILE:LINE:COL: error[CODE]: message`.
fn print_diags(sys: &mut dyn Sys, srcs: &DiagFiles, diags: &[crate::diag::Diag]) {
    use crate::diag::Level;
    for d in diags {
        let (name, l, c) = srcs.place(d.span.file, d.span.lo);
        let mut o = Out::new();
        o.s(name).s(":").u(l).s(":").u(c).s(": ");
        o.s(match d.level {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Note => "note",
        });
        if let Some(code) = d.code {
            o.s("[").s(code).s("]");
        }
        o.s(": ").s(&d.msg).s("\n");
        sys.stderr(o.as_str());
    }
}

/// An object bigger than this is linked with TCC_LINK_SCRATCH (plan 4.1).
const LINK_SCRATCH_OVER: usize = 256 * 1024;

/// The directory of `path` ("." for a bare name).
fn dir_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(p) => &path[..p],
        None => ".",
    }
}

fn join(dir: &str, name: &str) -> String {
    let mut s = String::from(dir);
    if !s.ends_with('/') {
        s.push('/');
    }
    s.push_str(name);
    s
}

/// The runtime archive. `RSC_LIB=DIR` names its directory; otherwise it
/// is found from rsc's own path (plan 6.1): `PREFIX/bin/rsc` uses
/// `PREFIX/lib/rsc/` (the rootfs: /usr/bin/rsc, /usr/lib/rsc/), and rsc
/// anywhere else uses `lib/` beside it (the SD extras:
/// /mnt/sd/extras/rsc/rsc, /mnt/sd/extras/rsc/lib/). Without its own
/// path, /mnt/sd/extras/rsc/lib.
pub fn runtime_dir(sys: &mut dyn Sys) -> String {
    if let Some(d) = sys.getenv("RSC_LIB") {
        if !d.is_empty() {
            return d;
        }
    }
    match sys.exe_path() {
        Some(exe) => runtime_dir_for(&exe),
        None => String::from("/mnt/sd/extras/rsc/lib"),
    }
}

pub fn runtime_dir_for(exe: &str) -> String {
    let d = dir_of(exe);
    if d == "/bin" || d.ends_with("/bin") {
        join(dir_of(d), "lib/rsc")
    } else {
        join(d, "lib")
    }
}

/// Scratch space (plan 4.1): RSC_TMP, else /mnt/sd/.rsc-tmp when /mnt/sd
/// is mounted, else beside the output. Never /tmp.
pub fn scratch_dir(sys: &mut dyn Sys, out: &str) -> String {
    if let Some(d) = sys.getenv("RSC_TMP") {
        if !d.is_empty() {
            let _ = sys.mkdir(&d);
            return d;
        }
    }
    if let Ok(m) = sys.read_file("/proc/mounts") {
        if m.split(|&b| b == b'\n').any(|l| l.split(|&b| b == b' ').nth(1) == Some(b"/mnt/sd")) {
            let d = "/mnt/sd/.rsc-tmp";
            if sys.mkdir(d).is_ok() {
                return String::from(d);
            }
        }
    }
    String::from(dir_of(out))
}

/// Write the object (code generation's result, which took `cg_us`), and
/// link it unless only an object was asked for. The object is streamed
/// from its tables to the file ([`Sys::write_file_with`]): the board never
/// holds its bytes.
fn build(sys: &mut dyn Sys, opts: &Options, r: Result<(crate::codegen::elf::Obj, crate::codegen::lower::Stats), String>, cg_us: u64, out: &str) -> i32 {
    let (mut obj, stats) = match r {
        Ok(x) => x,
        Err(e) => {
            err(sys, &e);
            return EXIT_ERROR;
        }
    };
    let t1 = sys.now_us();
    let obj_only = opts.emit & (EMIT_OBJ | EMIT_LINK) == EMIT_OBJ;
    // the object: OUT, or OUT.o when a link was asked for too, else in
    // scratch
    let keep = opts.emit & EMIT_OBJ != 0;
    let scratch = if obj_only { String::new() } else { scratch_dir(sys, out) };
    let obj_path = if obj_only {
        String::from(out)
    } else if keep {
        let mut p = String::from(out);
        p.push_str(".o");
        p
    } else {
        let base = match out.rfind('/') {
            Some(i) => &out[i + 1..],
            None => out,
        };
        let mut n = String::from(".rsc-");
        n.push_str(base);
        n.push_str(".o");
        join(&scratch, &n)
    };
    let mut len = 0;
    let w = sys.write_file_with(&obj_path, &mut |o: &mut dyn FnMut(&[u8])| {
        obj.write(&mut |b: &[u8]| {
            len += b.len();
            o(b)
        })
    });
    drop(obj); // release the object's memory before the spawn
    if opts.time_passes {
        let mut t = Out::new();
        t.s("time: codegen ").u(cg_us / 1000).s(" ms; ").u(stats.functions as u64).s(" functions");
        if opts.regalloc {
            t.s(" (").u(stats.lir_functions as u64).s(" through the LIR)");
        }
        t.s(", ");
        t.s("text ").u(stats.text as u64).s(" bytes, object ").u(len as u64).s(" bytes; peak memory ");
        t.u(sys.peak_kib() as u64).s(" KiB");
        if let Some((_, hp)) = sys.heap_stats() {
            t.s(" (heap peak ").u(hp as u64 / 1024).s(" KiB)");
        }
        t.s("\n");
        sys.stderr(t.as_str());
    }
    if let Err(e) = w {
        let mut o = Out::new();
        o.s("cannot write ").s(&obj_path).s(": ").s(errno_text(e));
        err(sys, o.as_str());
        return EXIT_ERROR;
    }
    if obj_only {
        return EXIT_OK;
    }
    let big = len > LINK_SCRATCH_OVER;
    let st = link(sys, opts, &obj_path, out, if big { Some(&scratch) } else { None }, (!keep).then_some(obj_path.as_str()));
    if !keep {
        let _ = sys.remove_file(&obj_path);
    }
    if opts.time_passes {
        let mut t = Out::new();
        t.s("time: link ").u((sys.now_us() - t1) / 1000).s(" ms\n");
        sys.stderr(t.as_str());
    }
    st
}

/// std.rmeta, open: a read that fails (the file changed or went away
/// mid-compile) is a truncated .rmeta.
struct StdFile(alloc::boxed::Box<dyn crate::sys::FileAt>);

impl crate::meta::Pread for StdFile {
    fn len(&mut self) -> crate::meta::R<u64> {
        Ok(self.0.len())
    }
    fn pread(&mut self, off: u64, buf: &mut [u8]) -> crate::meta::R<()> {
        self.0.read_at(off, buf).map_err(|_| crate::meta::Error::Truncated)
    }
}

/// std from RUNTIME/std.rmeta (docs/rsc-m5-rmeta.md section 2): this rsc
/// build's, or an error naming the file (no fallback to the embedded std:
/// that is `-Z std=source`).
fn open_std(sys: &mut dyn Sys) -> Option<crate::meta::StdLib> {
    let p = join(&runtime_dir(sys), "std.rmeta");
    // read at offsets where the system can (only what is decoded is in
    // memory, and only while it is), else whole
    let r = match sys.open_at(&p) {
        Ok(f) => crate::meta::StdLib::open_reader(alloc::boxed::Box::new(StdFile(f))).map_err(|e| e.msg()),
        Err(crate::sys::ENOSYS) => match sys.read_file(&p) {
            Ok(b) => crate::meta::StdLib::open(b).map_err(|e| e.msg()),
            Err(e) => Err(errno_text(e)),
        },
        Err(e) => Err(errno_text(e)),
    };
    match r {
        Ok(l) => Some(l),
        Err(m) => {
            let mut o = Out::new();
            o.s(&p).s(": ").s(m);
            err(sys, o.as_str());
            None
        }
    }
}

/// `-Z build-std -o DIR`: std-lite as a library (docs/rsc-m5-rmeta.md
/// section 6): an empty root crate and every std fn checked; DIR/libstd.a,
/// std.o with each fn a global, and DIR/std.rmeta, the tables and the
/// generic bodies. Where `runtime_dir` looks: next to librsrt.a.
fn build_std(sys: &mut dyn Sys, opts: &Options) -> i32 {
    let Some(dir) = opts.output else {
        err(sys, "-Z build-std needs -o DIR");
        return EXIT_USAGE;
    };
    let Some(fe) = front_end(sys, opts, "std.rs", Vec::new(), true) else {
        return EXIT_ERROR;
    };
    let (mut tcx, rmeta) = (fe.tcx, fe.rmeta.unwrap_or_default());
    let r = match (fe.cg_err, fe.session) {
        (Some(e), _) => Err(e),
        (None, Some(s)) => s.finish(&mut tcx),
        (None, None) => Err(String::from("no code generation")),
    };
    let obj = match r {
        Ok((o, _)) => o,
        Err(e) => {
            err(sys, &e);
            return EXIT_ERROR;
        }
    };
    // (a library's object is the archive: Session::finish)
    let st = write_out(sys, &join(dir, "libstd.a"), &obj);
    if st != EXIT_OK {
        return st;
    }
    write_out(sys, &join(dir, "std.rmeta"), &rmeta)
}

fn write_out(sys: &mut dyn Sys, path: &str, data: &[u8]) -> i32 {
    match sys.write_file(path, data) {
        Ok(()) => EXIT_OK,
        Err(e) => {
            let mut o = Out::new();
            o.s("cannot write ").s(path).s(": ").s(errno_text(e));
            err(sys, o.as_str());
            EXIT_ERROR
        }
    }
}

/// The link as rsc's last act (where the system can exec): `$@` is cc's
/// argv, `$0` the scratch object to remove (or empty: `rm -f ""` does
/// nothing), and the failure
/// message is the spawned link's.
const LINK_SH: &str = "\"$@\";s=$?;rm -f \"$0\";[ $s = 0 ]||echo \"rsc: error: linking with $1 failed (status $s)\">&2;exit $s";

/// `cc -o OUT OBJ [FILE.c|FILE.o..] RUNTIME/libstd.a RUNTIME/librsrt.a [-g]` (RSC_CC: another cc), with
/// TCC_LINK_SCRATCH for a big object. Without -Z time-passes, rsc execs
/// `/bin/sh -c LINK_SH` to run it (removing `rm`, the scratch object, after),
/// so that none of rsc (its text, stack and heap) is resident while cc
/// runs; where exec fails, it spawns cc and waits.
fn link(sys: &mut dyn Sys, opts: &Options, obj: &str, out: &str, scratch: Option<&str>, rm: Option<&str>) -> i32 {
    let cc = sys.getenv("RSC_CC").filter(|c| !c.is_empty()).unwrap_or_else(|| String::from("/usr/bin/cc"));
    let dir = runtime_dir(sys);
    let (std, lib) = (join(&dir, "libstd.a"), join(&dir, "librsrt.a"));
    // sh's argv, then cc's (argv[4..])
    let mut argv: Vec<&str> = alloc::vec!["/bin/sh", "-c", LINK_SH, rm.unwrap_or(""), &cc, "-o", out, obj];
    argv.extend_from_slice(&opts.link_inputs);
    // std's code before the runtime it calls (a one-pass archive search)
    if !opts.std_source {
        argv.push(&std);
    }
    argv.push(&lib);
    if opts.debug {
        argv.push("-g");
    }
    let env: Vec<(&str, &str)> = match scratch {
        Some(d) => alloc::vec![("TCC_LINK_SCRATCH", d)],
        None => Vec::new(),
    };
    if !opts.time_passes {
        // only returns on failure: spawn instead
        sys.exec(&argv, &env);
    }
    match sys.spawn_wait(&argv[4..], &env) {
        Ok(0) => EXIT_OK,
        Ok(st) => {
            let mut o = Out::new();
            o.s("linking with ").s(&cc).s(" failed (status ").i(st as i64).s(")");
            err(sys, o.as_str());
            EXIT_ERROR
        }
        Err(e) => {
            let mut o = Out::new();
            o.s("cannot run ").s(&cc).s(": ").s(errno_text(e));
            err(sys, o.as_str());
            EXIT_ERROR
        }
    }
}

/// 1-based line and column (in bytes) of byte offset `at`.
fn line_col(src: &[u8], at: u32) -> (u64, u64) {
    let at = (at as usize).min(src.len());
    let line = 1 + src[..at].iter().filter(|&&b| b == b'\n').count();
    let start = src[..at].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    (line as u64, (at - start + 1) as u64)
}

/// `--parse-only`: parse the whole file (headers and every body) and
/// report the diagnostics, rustc-style.
fn parse_only(sys: &mut dyn Sys, input: &str, src: Vec<u8>, ed: Edition, time: bool) -> i32 {
    use crate::diag::{FileId, Level};
    use crate::syntax::{self, ast::Ast, intern::Interner};
    let t0 = sys.now_us();
    let mut ast = Ast::new();
    let mut sy = Interner::new();
    let mut diags = Vec::new();
    let (pf, src) = syntax::parse_file(src, FileId(0), ed, &mut ast, &mut sy, &mut diags);
    let t1 = sys.now_us();
    syntax::sort_diags(&mut diags);
    let mut errors = 0u64;
    for d in &diags {
        let (l, c) = line_col(&src, d.span.lo);
        let mut o = Out::new();
        o.s(input).s(":").u(l).s(":").u(c).s(": ");
        o.s(match d.level {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Note => "note",
        });
        o.s(": ").s(&d.msg).s("\n");
        sys.stderr(o.as_str());
        errors += (d.level == Level::Error) as u64;
    }
    let mut o = Out::new();
    o.s("parsed: ").u(ast.list(pf.items).len() as u64).s(" items, ").u(errors).s(" errors\n");
    sys.stdout(&o.0);
    if time {
        let mut t = Out::new();
        t.s("time: parse ").u((t1 - t0) / 1000).s(" ms; peak memory ").u(sys.peak_kib() as u64).s(" KiB\n");
        sys.stderr(t.as_str());
    }
    if errors > 0 { EXIT_ERROR } else { EXIT_OK }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::{Errno, ENOENT};
    use alloc::string::String;
    use alloc::vec::Vec;

    #[derive(Default)]
    struct Fake {
        out: Vec<u8>,
        err: String,
        /// for the link tests: env, written files, the spawned argv and env
        env: Vec<(String, String)>,
        written: Vec<(String, usize)>,
        /// the written files' contents, in order
        data: Vec<Vec<u8>>,
        removed: Vec<String>,
        spawned: Vec<String>,
        spawn_env: Vec<String>,
        /// the argv of a (failed: the fake can't) exec
        execd: Vec<String>,
        mounts: Option<&'static str>,
        mkdirs: Vec<String>,
        /// no RUNTIME/std.rmeta
        no_std: bool,
    }

    /// This build's std.rmeta (`-Z build-std`), made once.
    fn std_rmeta() -> Vec<u8> {
        static STD: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        STD.get_or_init(|| {
            let mut f = Fake::default();
            assert_eq!(run(&mut f, &["-Z", "build-std", "-o", "out"]), EXIT_OK, "{}", f.err);
            f.data.pop().unwrap()
        })
        .clone()
    }

    impl Sys for Fake {
        fn read_file(&mut self, path: &str) -> Result<Vec<u8>, Errno> {
            match path {
                "a.rs" => Ok(b"fn main() {}\nfn f() {}".to_vec()),
                "s.rs" => Ok(b"fn main() {\n    let mut s = String::new();\n    s.push('a');\n    let v: Vec<u8> = Vec::new();\n    println!(\"{} {}\", s.len(), v.len());\n}\n".to_vec()),
                "fp.rs" => Ok(b"fn id(x: &i32) -> &i32 { x }\nfn main() {\n    let f: fn(&i32) -> &i32 = id;\n    let v = 3;\n    let _r = f(&v);\n}\n".to_vec()),
                "/proc/mounts" if self.mounts.is_some() => Ok(self.mounts.unwrap().as_bytes().to_vec()),
                _ if path.ends_with("/std.rmeta") && !self.no_std => Ok(std_rmeta()),
                _ => Err(ENOENT),
            }
        }
        fn write_file(&mut self, p: &str, d: &[u8]) -> Result<(), Errno> {
            self.written.push((String::from(p), d.len()));
            self.data.push(d.to_vec());
            Ok(())
        }
        fn remove_file(&mut self, p: &str) -> Result<(), Errno> {
            self.removed.push(String::from(p));
            Ok(())
        }
        fn stdout(&mut self, s: &[u8]) {
            self.out.extend_from_slice(s);
        }
        fn stderr(&mut self, s: &str) {
            self.err.push_str(s);
        }
        fn getenv(&mut self, n: &str) -> Option<String> {
            self.env.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone())
        }
        fn spawn_wait(&mut self, argv: &[&str], env: &[(&str, &str)]) -> Result<i32, Errno> {
            if argv[0] != "x" {
                self.spawned = argv.iter().map(|a| String::from(*a)).collect();
                self.spawn_env = env.iter().map(|(k, v)| alloc::format!("{}={}", k, v)).collect();
                return Ok(0);
            }
            Ok(7)
        }
        fn exec(&mut self, argv: &[&str], _env: &[(&str, &str)]) -> Errno {
            self.execd = argv.iter().map(|a| String::from(*a)).collect();
            crate::sys::ENOSYS
        }
        fn exe_path(&mut self) -> Option<String> {
            Some(String::from("/mnt/sd/extras/rsc/rsc"))
        }
        fn mkdir(&mut self, p: &str) -> Result<(), Errno> {
            self.mkdirs.push(String::from(p));
            Ok(())
        }
        fn peak_kib(&mut self) -> u32 {
            0
        }
        fn now_us(&mut self) -> u64 {
            0
        }
        fn heap_stats(&mut self) -> Option<(usize, usize)> {
            None
        }
    }

    fn run_args(args: &[&str]) -> (i32, String, String) {
        let mut f = Fake::default();
        let st = run(&mut f, args);
        (st, String::from_utf8(f.out).unwrap(), f.err)
    }

    #[test]
    fn options() {
        let mut f = Fake::default();
        let args = ["-o", "x", "--edition=2024", "-C", "overflow-checks=off", "-O", "-Zt", "a.rs"];
        assert!(parse(&mut f, &args[..6]).is_ok());
        let o = parse(&mut f, &["-ox", "--edition", "2024", "-Coverflow-checks=off", "--emit=obj,ir", "a.rs"]).unwrap();
        assert_eq!((o.output, o.edition, o.overflow_checks, o.emit), (Some("x"), Edition::E2024, false, EMIT_OBJ | EMIT_IR));
        assert_eq!(o.input, Some("a.rs"));
        assert_eq!(parse(&mut f, &args[6..]).err(), Some(EXIT_USAGE));
        assert_eq!(parse(&mut f, &["a.rs", "b.rs"]).err(), Some(EXIT_USAGE));
        let o = parse(&mut f, &["h.c", "a.rs", "x.o", "-o", "p"]).unwrap();
        assert_eq!((o.input, &o.link_inputs[..]), (Some("a.rs"), &["h.c", "x.o"][..]));
        assert_eq!(parse(&mut f, &["--emit=exe", "a.rs"]).err(), Some(EXIT_USAGE));
        assert!(parse(&mut f, &["a.rs"]).unwrap().regalloc);
        assert!(!parse(&mut f, &["-Zregalloc=off", "a.rs"]).unwrap().regalloc);
        assert!(parse(&mut f, &["-Zregalloc=lir", "a.rs"]).unwrap().regalloc);
        let o = parse(&mut f, &["-Z", "spawn", "--", "/bin/true", "-x"]).unwrap();
        assert_eq!(o.spawn, Some(&["/bin/true", "-x"][..]));
    }

    #[test]
    fn report() {
        let (st, out, _) = run_args(&["a.rs"]);
        assert_eq!(st, EXIT_OK);
        assert_eq!(out, "a.rs: 22 bytes, 2 lines; edition 2021, overflow checks on\n");
        let (st, out, err) = run_args(&["-c", "dir/a.rs"]);
        assert_eq!(st, EXIT_ERROR);
        assert!(out.is_empty() && err.contains("cannot read dir/a.rs: no such file"));
        let (st, out, _) = run_args(&["-c", "a.rs"]);
        assert_eq!(st, EXIT_OK);
        assert!(out.ends_with("; output a.o\n"));
        // --emit=ir: the IR alone on stdout
        let (st, out, _) = run_args(&["--emit=ir", "a.rs"]);
        assert_eq!(st, EXIT_OK);
        assert!(out.starts_with("fn rs.main() -> () {\n") && out.contains("fn rs_user_main() -> i32 {"), "{}", out);
        assert_eq!(run_args(&[]).0, EXIT_USAGE);
        // -W unchecked: borrowck's skipped spots as warnings; quiet without it
        let (st, _, err) = run_args(&["-W", "unchecked", "--emit=ir", "fp.rs"]);
        assert_eq!(st, EXIT_OK);
        assert!(err.contains("fp.rs:2:11: warning: unchecked: a call through a fn pointer"), "{}", err);
        let (st, _, err) = run_args(&["--emit=ir", "fp.rs"]);
        assert!(st == EXIT_OK && !err.contains("unchecked"), "{}", err);
        assert_eq!(run_args(&["-Z", "spawn", "x"]).1, "spawn: x: status 7\n");
    }

    fn opts(emit: u8, debug: bool) -> Options<'static> {
        let mut f = Fake::default();
        let mut o = parse(&mut f, &[]).unwrap();
        o.emit = emit;
        o.debug = debug;
        o
    }

    /// The object of the hello program.
    fn hello() -> Result<(crate::codegen::elf::Obj, crate::codegen::lower::Stats), String> {
        let mut p = crate::codegen::test_programs().into_iter().find(|p| p.name == "hello").unwrap();
        let mut s = crate::codegen::lower::Session::new(&Default::default());
        for b in &p.c.bodies {
            s.add_body(&mut p.c.tcx, b, &[&p.c.src])?;
        }
        s.finish_obj(&mut p.c.tcx)
    }

    #[test]
    fn link_paths() {
        assert_eq!(runtime_dir_for("/usr/bin/rsc"), "/usr/lib/rsc");
        assert_eq!(runtime_dir_for("/mnt/sd/extras/rsc/rsc"), "/mnt/sd/extras/rsc/lib");
        assert_eq!(runtime_dir_for("/bin/rsc"), "/lib/rsc");
        assert_eq!(dir_of("hello"), ".");
        let mut f = Fake::default();
        assert_eq!(scratch_dir(&mut f, "out/hello"), "out");
        f.mounts = Some("/dev/mmcblk0p1 /mnt/sd vfat rw 0 0\n");
        assert_eq!(scratch_dir(&mut f, "hello"), "/mnt/sd/.rsc-tmp");
        f.env.push((String::from("RSC_TMP"), String::from("/x/tmp")));
        assert_eq!(scratch_dir(&mut f, "hello"), "/x/tmp");
    }

    #[test]
    fn build_and_link() {
        // -c: the object only
        let mut f = Fake::default();
        assert_eq!(build(&mut f, &opts(EMIT_OBJ, false), hello(), 0, "hello.o"), EXIT_OK);
        assert_eq!(f.written.len(), 1);
        assert_eq!(f.written[0].0, "hello.o");
        assert!(f.spawned.is_empty());
        // -o: object in scratch, cc, object removed
        let mut f = Fake::default();
        f.mounts = Some("/dev/mmcblk0p1 /mnt/sd vfat rw 0 0\n");
        assert_eq!(build(&mut f, &opts(0, true), hello(), 0, "bin/hello"), EXIT_OK);
        assert_eq!(f.written[0].0, "/mnt/sd/.rsc-tmp/.rsc-hello.o");
        assert_eq!(
            f.spawned,
            ["/usr/bin/cc", "-o", "bin/hello", "/mnt/sd/.rsc-tmp/.rsc-hello.o", "/mnt/sd/extras/rsc/lib/libstd.a", "/mnt/sd/extras/rsc/lib/librsrt.a", "-g"]
        );
        assert!(f.spawn_env.is_empty());
        assert_eq!(f.removed, ["/mnt/sd/.rsc-tmp/.rsc-hello.o"]);
        // first the exec of sh, which runs cc and removes the object (the
        // fake's fails, so the spawn above ran)
        assert_eq!(f.execd[..4], ["/bin/sh", "-c", LINK_SH, "/mnt/sd/.rsc-tmp/.rsc-hello.o"]);
        assert_eq!(f.execd[4..], f.spawned[..]);
        // --emit=obj,link keeps OUT.o; RSC_CC, RSC_LIB
        let mut f = Fake::default();
        f.env.push((String::from("RSC_CC"), String::from("/opt/tcc")));
        f.env.push((String::from("RSC_LIB"), String::from("/l")));
        assert_eq!(build(&mut f, &opts(EMIT_OBJ | EMIT_LINK, false), hello(), 0, "hello"), EXIT_OK);
        assert_eq!(f.spawned, ["/opt/tcc", "-o", "hello", "hello.o", "/l/libstd.a", "/l/librsrt.a"]);
        assert!(f.removed.is_empty());
        assert_eq!(f.execd[3], "", "OUT.o kept: nothing to remove");
        // -Z time-passes times the link: spawned, no exec
        let mut f = Fake::default();
        let mut o = opts(0, false);
        o.time_passes = true;
        assert_eq!(build(&mut f, &o, hello(), 0, "hello"), EXIT_OK);
        assert!(f.execd.is_empty() && !f.spawned.is_empty());
        // extra .c and .o inputs: to cc after the object, before std
        let mut f = Fake::default();
        f.env.push((String::from("RSC_LIB"), String::from("/l")));
        let mut o = opts(EMIT_OBJ | EMIT_LINK, false);
        o.link_inputs = alloc::vec!["helper.c", "x.o"];
        assert_eq!(build(&mut f, &o, hello(), 0, "hello"), EXIT_OK);
        assert_eq!(f.spawned, ["/usr/bin/cc", "-o", "hello", "hello.o", "helper.c", "x.o", "/l/libstd.a", "/l/librsrt.a"]);
        // a failed link
        let mut f = Fake::default();
        f.env.push((String::from("RSC_CC"), String::from("x")));
        assert_eq!(build(&mut f, &opts(0, false), hello(), 0, "hello"), EXIT_ERROR);
        assert!(f.err.contains("linking with x failed (status 7)"));
    }

    #[test]
    fn small_things() {
        assert_eq!(default_output("src/hello.rs"), "hello");
        assert_eq!(default_output("x"), "x");
        let mut o = Out::new();
        o.u(0).s(" ").u(u64::MAX).s(" ").i(i64::MIN).s(" ").i(-5);
        assert_eq!(o.as_str(), "0 18446744073709551615 -9223372036854775808 -5");
    }

    /// `-Z build-std -o DIR`: DIR/libstd.a, whose std.o defines the build
    /// id symbol (in the archive's index), and DIR/std.rmeta, std's, of
    /// this build, with the generic fns' bodies; without -o, a usage error.
    #[test]
    fn libstd_members_resolve() {
        use crate::codegen::elf::syms_of;
        let mut f = Fake::default();
        assert_eq!(run(&mut f, &["-Z", "build-std", "-o", "out"]), EXIT_OK, "{}", f.err);
        let a = &f.data[0];
        // the members after the index, by offset
        let mut members: Vec<(usize, &[u8])> = Vec::new();
        let mut at = 8;
        let mut index: &[u8] = &[];
        while at + 60 <= a.len() {
            let size: usize = core::str::from_utf8(&a[at + 48..at + 58]).unwrap().trim().parse().unwrap();
            let body = &a[at + 60..at + 60 + size];
            if &a[at..at + 2] == b"/ " {
                index = body;
            } else {
                members.push((at, body));
            }
            at += 60 + size + size % 2;
        }
        assert!(members.len() > 20, "one member per function: {}", members.len());
        let id = crate::meta::STD_ID_SYMBOL.as_bytes();
        let ours = |n: &[u8]| n.starts_with(b"rs.") || n.starts_with(id);
        // who defines what: each global once
        let mut def: Vec<(Vec<u8>, usize)> = Vec::new();
        for (k, (_, m)) in members.iter().enumerate() {
            for (n, global, defined) in syms_of(m) {
                if global && defined {
                    assert!(!def.iter().any(|d| d.0 == n), "{} defined twice", String::from_utf8_lossy(&n));
                    def.push((n, k));
                }
            }
        }
        // every reference to std (or a shared object) is defined by a member
        for (_, m) in &members {
            for (n, _, defined) in syms_of(m) {
                if !defined && ours(&n) {
                    assert!(def.iter().any(|d| d.0 == n), "{} undefined", String::from_utf8_lossy(&n));
                }
            }
        }
        // the build id's symbol is alone in its member
        let k = def.iter().find(|d| d.0 == id).expect("the build id's symbol").1;
        assert_eq!(def.iter().filter(|d| d.1 == k).count(), 1, "the build id's member defines more");
        // the index: each name at its member's offset
        let n = u32::from_be_bytes([index[0], index[1], index[2], index[3]]) as usize;
        assert_eq!(n, def.len());
        let mut names = index[4 + 4 * n..].split(|&b| b == 0);
        for i in 0..n {
            let off = u32::from_be_bytes([index[4 + 4 * i], index[5 + 4 * i], index[6 + 4 * i], index[7 + 4 * i]]) as usize;
            let name = names.next().unwrap();
            let k = def.iter().find(|d| d.0 == name).unwrap().1;
            assert_eq!(off, members[k].0, "{}", String::from_utf8_lossy(name));
        }
        // a program calling String::push links a few members, not all:
        // load what defines an undefined name until none does (tcc's way)
        let mut need: Vec<Vec<u8>> = alloc::vec![b"rs.std.string.String.push".to_vec(), id.to_vec()];
        let mut loaded = alloc::vec![false; members.len()];
        while let Some(x) = need.pop() {
            let Some(&(_, k)) = def.iter().find(|d| d.0 == x) else { continue };
            if !loaded[k] {
                loaded[k] = true;
                need.extend(syms_of(members[k].1).into_iter().filter(|s| !s.2 && ours(&s.0)).map(|s| s.0));
            }
        }
        let n = loaded.iter().filter(|&&l| l).count();
        assert!(n >= 2 && n < members.len() / 2, "String::push pulls {n} of {} members", members.len());
    }

    #[test]
    fn build_std_writes_the_library() {
        use crate::meta::{rmeta, Bytes, Rmeta};
        let mut f = Fake::default();
        assert_eq!(run(&mut f, &["-Z", "build-std", "-o", "out"]), EXIT_OK, "{}", f.err);
        let names: Vec<&str> = f.written.iter().map(|w| w.0.as_str()).collect();
        assert_eq!(names, ["out/libstd.a", "out/std.rmeta"]);
        // the index (the archive's first member) names the id and String::push
        let a = &f.data[0];
        assert!(a.starts_with(b"!<arch>\n/ "), "not an archive with an index");
        let n = u32::from_be_bytes([a[68], a[69], a[70], a[71]]) as usize;
        let names = &a[72 + 4 * n..];
        for want in [crate::meta::STD_ID_SYMBOL, "rs.std.string.String.push"] {
            let w = want.as_bytes();
            assert!(names.windows(w.len() + 1).any(|x| &x[..w.len()] == w && x[w.len()] == 0), "{want} not in the index");
        }
        let mut r = Rmeta::open(Bytes(&f.data[1])).unwrap();
        assert_eq!((r.flags(), r.build()), (rmeta::STD, crate::meta::BUILD_ID));
        let (mut tcx, mut sy) = (crate::ty::Tcx::new(), crate::syntax::intern::Interner::new());
        r.import(&mut tcx, &mut sy).unwrap();
        let at = |s: &str| tcx.fns.iter().position(|g| g.symbol == s).unwrap_or_else(|| panic!("no {s}"));
        let push = at("rs.std.vec.Vec.push");
        assert!(tcx.fns[push].generics > 0 && r.body_blob(push as u32).unwrap().is_some(), "Vec::push: generic, with a body");
        let spush = at("rs.std.string.String.push");
        assert_eq!(tcx.fns[spush].kind, crate::ty::FnKind::Foreign);
        assert!(r.body_blob(spush as u32).unwrap().is_none());
        assert!(tcx.fns.iter().all(|g| g.symbol != "rs_user_main"));
        // meta::StdLib into an empty crate (as sema imports std): the fns
        // decoded on demand, the same as all at once
        let mut lazy = crate::meta::StdLib::open(f.data[1].clone()).unwrap();
        let (mut t2, mut s2) = (crate::ty::Tcx::new(), crate::syntax::intern::Interner::new());
        lazy.import(&mut t2, &mut s2).unwrap();
        assert_eq!(t2.fns.lib_find("rs.std.vec.Vec.push"), Some(crate::ty::FnId(push as u32)));
        assert_eq!(t2.fns.lib_find("rs.std.no.such"), None);
        assert!(t2.fns.generic(push) && !t2.fns.generic(spush));
        assert_eq!(t2.fns.len(), tcx.fns.len());
        for i in 0..tcx.fns.len() {
            assert_eq!(alloc::format!("{:?}", t2.fns[i]), alloc::format!("{:?}", tcx.fns[i]));
        }
        assert!(!t2.fns.load_failed());
        // and the data items when used (F0b), the same in any order
        assert!(t2.data.len() == tcx.data.len() && t2.data.len() > 2 * crate::meta::rmeta::DATA_GROUP);
        for i in (0..tcx.data.len()).rev() {
            assert_eq!(alloc::format!("{:?}", t2.data[i]), alloc::format!("{:?}", tcx.data[i]));
        }
        assert!(!t2.data.load_failed());
        // and the files' line tables read when asked, the same as all at once
        assert_eq!(t2.files.len(), tcx.files.len());
        for (a, b) in tcx.files.iter().zip(&t2.files) {
            assert!(b.line_starts.is_empty() && b.lib.is_some() && a.lib.is_none());
            let end = a.line_starts.last().copied().unwrap_or(0) + 3;
            for at in (0..end).step_by(97).chain(a.line_starts.iter().flat_map(|&s| [s, s.saturating_sub(1)])) {
                assert_eq!(b.line_of(at), a.line_of(at), "{} at {at}", a.name);
            }
        }
        // and the strings read when used (item 8), into an interner with
        // the crate's symbols first (some of them std's too): the same
        // symbols as all at once
        let (mut t3, mut s3) = (crate::ty::Tcx::new(), crate::syntax::intern::Interner::new());
        let (mut t4, mut s4) = (crate::ty::Tcx::new(), crate::syntax::intern::Interner::new());
        for s in [&mut s3, &mut s4] {
            for w in ["main", "zz_user", "push", "String", "x"] {
                s.intern(w.as_bytes());
            }
        }
        let mut lz = crate::meta::StdLib::open(f.data[1].clone()).unwrap();
        lz.import(&mut t3, &mut s3).unwrap();
        let eager = Rmeta::open(Bytes(&f.data[1])).unwrap().import(&mut t4, &mut s4).unwrap();
        let (lo, n, dups) = lz.remap.lazy_syms.clone().expect("a lazy import");
        assert!(lz.remap.syms.is_empty() && n as usize == eager.syms.len() && dups.len() >= crate::syntax::intern::PREDEFINED.len() + 2);
        assert_eq!((s3.len(), lo as usize), (s4.len(), crate::syntax::intern::PREDEFINED.len() + 5));
        for i in 0..n {
            let (a, b) = (lz.remap.sym(i).unwrap(), eager.sym(i).unwrap());
            assert_eq!((a, s3.get(a)), (b, s4.get(b)));
            assert_eq!(s3.lookup(s4.get(b)), Some(b));
        }
        assert!(lz.remap.sym(n).is_err());
        // meta::StdLib over it, into a crate that has a fn already (ids move)
        let mut lib = crate::meta::StdLib::open(f.data[1].clone()).unwrap();
        let (mut tcx, mut sy) = (crate::ty::Tcx::new(), crate::syntax::intern::Interner::new());
        let unit = tcx.intern(crate::ty::TyKind::Tuple(Vec::new()));
        tcx.fns.push(crate::ty::FnDef { name: sy.intern(b"x"), symbol: String::from("x"), kind: crate::ty::FnKind::Extern, params: Vec::new(), ret: unit, diverges: false, regions: None, span: Default::default(), file: crate::diag::FileId(0), generics: 0, copy_params: 0, instance_of: None });
        lib.import(&mut tcx, &mut sy).unwrap();
        let at = |s: &str| crate::ty::FnId(tcx.fns.iter().position(|g| g.symbol == s).unwrap() as u32);
        let (push, spush) = (at("rs.std.vec.Vec.push"), at("rs.std.string.String.push"));
        assert_eq!(lib.std_fn(push), Some(push.0 - 1));
        assert_eq!(lib.std_fn(crate::ty::FnId(0)), None);
        let b = lib.body(push).unwrap().expect("Vec::push's body");
        assert_eq!(b.func, push);
        assert!(lib.body(spush).unwrap().is_none() && lib.body(crate::ty::FnId(0)).unwrap().is_none());
        // a std of another build, or not std, is stale
        let mut other = f.data[1].clone();
        other[16] ^= 1;
        assert_eq!(crate::meta::StdLib::open(other).err(), Some(crate::meta::Error::Stale));
        let mut not_std = f.data[1].clone();
        not_std[12] = 0;
        assert_eq!(crate::meta::StdLib::open(not_std).err(), Some(crate::meta::Error::Stale));
        let mut f = Fake::default();
        assert_eq!(run(&mut f, &["-Z", "build-std"]), EXIT_USAGE);
    }

    /// std from RUNTIME/std.rmeta: a program using String and Vec compiles
    /// against it and calls String::push in libstd.a (a Foreign fn, so the
    /// object refers to the build id symbol); a missing or stale std.rmeta
    /// is an error naming it; -Z std=source needs none.
    #[test]
    fn std_from_rmeta() {
        let obj = |f: &Fake| f.data.last().unwrap().clone();
        let has = |o: &[u8], s: &str| o.windows(s.len()).any(|w| w == s.as_bytes());
        let mut f = Fake::default();
        assert_eq!(run(&mut f, &["-c", "-o", "s.o", "s.rs"]), EXIT_OK, "{}", f.err);
        let o = obj(&f);
        assert!(has(&o, "rs.std.string.String.push") && has(&o, crate::meta::STD_ID_SYMBOL), "no call into libstd.a");
        let mut f = Fake { no_std: true, ..Fake::default() };
        assert_eq!(run(&mut f, &["-c", "-o", "s.o", "s.rs"]), EXIT_ERROR);
        assert!(f.err.contains("/mnt/sd/extras/rsc/lib/std.rmeta: "), "{}", f.err);
        let mut f = Fake { no_std: true, ..Fake::default() };
        assert_eq!(run(&mut f, &["-c", "-Z", "std=source", "-o", "s.o", "s.rs"]), EXIT_OK, "{}", f.err);
        assert!(!has(&obj(&f), crate::meta::STD_ID_SYMBOL), "embedded std calls into libstd.a");
    }
}