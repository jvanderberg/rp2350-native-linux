//! Blob round trips over the corpus: every body sema builds for each
//! run-pass and borrowck program encodes and decodes to the same body
//! (its `Debug` form, spans and names included, and its `--emit=ir`
//! text), and the sizes against memory.

extern crate std;

use std::format;
use std::string::String;
use std::vec::Vec;

use super::leb::{self, Rd};
use super::*;
use crate::ir::print::print_body;
use crate::ir::Body;
use crate::sema::{analyze, Collect, Options};
use crate::syntax::Edition;

type Entry = (String, Option<crate::sema::Crate>, Vec<Body>);

/// Each corpus program's bodies, with its tables when analysis succeeds:
/// analysed once per test binary and shared by every test here (it
/// analyses all of run-pass and borrowck, the slowest part of cargo test).
fn corpus() -> std::sync::MutexGuard<'static, Shared> {
    static CORPUS: std::sync::OnceLock<std::sync::Mutex<Shared>> = std::sync::OnceLock::new();
    CORPUS.get_or_init(|| std::sync::Mutex::new(Shared(build_corpus()))).lock().unwrap_or_else(|e| e.into_inner())
}

/// The corpus behind the lock. A `Crate` holds `Rc`s, so it isn't `Send`;
/// every use is through the guard, and the tests take only borrows and
/// clones of bodies (which hold no `Rc`) out of it.
struct Shared(Vec<Entry>);
// SAFETY: see above: the entries are only touched with the mutex held.
unsafe impl Send for Shared {}
impl core::ops::Deref for Shared {
    type Target = [Entry];
    fn deref(&self) -> &[Entry] {
        &self.0
    }
}

fn build_corpus() -> Vec<Entry> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut out = Vec::new();
    for dir in ["run-pass", "borrowck"] {
        let mut names: Vec<_> = std::fs::read_dir(root.join(dir)).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort();
        for p in names {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            let src = std::fs::read(&p).unwrap();
            let mut diags = Vec::new();
            let mut sink = Collect::default();
            let opts = Options { edition: Edition::E2021, overflow_checks: true, probe: None, all_std: false, lib: false };
            let name = format!("{}/{}", dir, p.file_name().unwrap().to_str().unwrap());
            let c = analyze(&name, src, opts, &mut diags, &mut sink);
            out.push((name, c, sink.0));
        }
    }
    out
}

/// The heap bytes of a body, roughly: what its vectors hold.
fn mem(b: &Body) -> usize {
    use core::mem::size_of;
    use crate::ir::*;
    let place = |p: &Place| p.proj.capacity() * size_of::<Proj>();
    let op = |o: &Operand| match o {
        Operand::Copy(p) | Operand::Move(p) => place(p),
        Operand::Const(_) => 0,
    };
    let mut n = size_of::<Body>() + b.locals.capacity() * size_of::<LocalDecl>() + b.blocks.capacity() * size_of::<Block>();
    for bl in &b.blocks {
        n += bl.stmts.capacity() * size_of::<Stmt>();
        for s in &bl.stmts {
            if let StmtKind::Assign(p, rv) = &s.kind {
                n += place(p);
                n += match rv {
                    Rvalue::Use(o) | Rvalue::UnOp(_, o) | Rvalue::Repeat(o, _) | Rvalue::Cast(_, o, _) => op(o),
                    Rvalue::Ref(_, q) | Rvalue::Discriminant(q) | Rvalue::Len(q) => place(q),
                    Rvalue::BinOp(_, x, y) | Rvalue::CheckedBinOp(_, x, y) => op(x) + op(y),
                    Rvalue::Aggregate(_, os) => os.capacity() * size_of::<Operand>() + os.iter().map(op).sum::<usize>(),
                    Rvalue::Subslice(_, q, x, y) => place(q) + op(x) + op(y),
                    Rvalue::NullaryOp(..) => 0,
                };
            }
        }
        if let TermKind::Call { args, dest, .. } = &bl.term.kind {
            n += args.capacity() * size_of::<Operand>() + args.iter().map(op).sum::<usize>() + place(dest);
        }
    }
    n
}

#[test]
fn false_edge_round_trip() {
    // No source makes a FalseEdge yet (match lowering will): one put in.
    let g = corpus();
    let (_, _, bs) = g.iter().find(|(_, _, bs)| bs.iter().any(|b| b.blocks.len() > 2)).expect("a body");
    let mut b = bs.iter().find(|b| b.blocks.len() > 2).unwrap().clone();
    b.blocks[0].term.kind = crate::ir::TermKind::FalseEdge { real: crate::ir::Bb(2), imaginary: crate::ir::Bb(1) };
    let mut buf = Vec::new();
    encode_body(&b, &mut buf);
    let d = decode_body(&buf, &Remap::default()).expect("decodes");
    assert_eq!(format!("{b:?}"), format!("{d:?}"));
}

/// Item 8, G262: an interner with a lazy block numbers and finds every
/// string as one that interned them all, reads none of them to begin it
/// (its index finds them), and keeps each it was asked for or read.
#[test]
fn lazy_strings_match_eager() {
    use crate::syntax::intern::{Interner, LazyStrs, Sym};
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::rc::Rc;
    struct Src(Vec<Vec<u8>>, HashMap<Vec<u8>, u32>, Rc<Cell<u32>>);
    impl LazyStrs for Src {
        fn read(&self, k: u32) -> Vec<u8> {
            self.2.set(self.2.get() + 1);
            self.0[k as usize].clone()
        }
        fn find(&self, s: &[u8], h: u32) -> Option<u32> {
            assert_eq!(h, crate::syntax::intern::hash(s));
            self.1.get(s).copied()
        }
    }
    // a block with strings already interned before it (dups), one long one
    let mut strs: Vec<Vec<u8>> = (0..3000).map(|i| format!("s{i}").into_bytes()).collect();
    strs[7] = b"self".to_vec();
    strs[1500] = b"before".to_vec();
    strs[2999] = std::vec![b'x'; 5000];
    let index = strs.iter().enumerate().map(|(k, s)| (s.clone(), k as u32)).collect();
    let reads = Rc::new(Cell::new(0));
    let (mut a, mut b) = (Interner::new(), Interner::new());
    for it in [&mut a, &mut b] {
        it.intern(b"before");
    }
    let lo = b.len() as u32;
    let dups = b.begin_lazy(Rc::new(Src(strs.clone(), index, reads.clone())), strs.len()).unwrap();
    assert!(b.begin_lazy(Rc::new(Src(Vec::new(), HashMap::new(), reads.clone())), 0).is_none());
    assert_eq!(dups, [(7, a.intern(b"self")), (1500, a.intern(b"before"))]);
    // the block's symbols as `Remap::sym` numbers them
    let remap = crate::meta::Remap { lazy_syms: Some((lo, strs.len() as u32, dups)), ..Default::default() };
    for (k, s) in strs.iter().enumerate() {
        assert_eq!(a.intern(s), remap.sym(k as u32).unwrap());
    }
    assert_eq!((a.len(), reads.get()), (b.len(), 0));
    // after the block: new symbols (growing the table past it) and old
    // ones, some the block's (found by the index, read none)
    for i in 0..6000 {
        let s = format!("t{}", i % 4500);
        assert_eq!(a.intern(s.as_bytes()), b.intern(s.as_bytes()));
        if i % 600 == 0 {
            assert_eq!(a.intern(&strs[i / 3]), b.intern(&strs[i / 3]));
        }
    }
    assert_eq!((a.len(), reads.get()), (b.len(), 0));
    for s in strs.iter().step_by(97) {
        assert_eq!(a.lookup(s), b.lookup(s));
    }
    assert_eq!(reads.get(), 0);
    // each string read once, when first got
    let held: Vec<&[u8]> = (0..a.len() as u32).map(|i| b.get(Sym::from_index(i))).collect();
    let r1 = reads.get();
    assert!(r1 > 2000 && r1 < 3000, "{r1}");
    for (i, h) in held.iter().enumerate() {
        assert_eq!((*h, b.get(Sym::from_index(i as u32))), (a.get(Sym::from_index(i as u32)), *h));
    }
    assert_eq!(reads.get(), r1);
    assert_eq!(b.lookup(b"nope"), None);
}

#[test]
fn dyn_tags_round_trip() {
    // contract 3.4's IR (no source makes it yet): a virtual call and a
    // vtable constant in a body; a dyn type and a vtable in std.rmeta
    use crate::ir::{Const, ConstKind, Operand, Place, Rvalue, Stmt, StmtKind, TermKind};
    use crate::syntax::intern::Interner;
    use crate::ty::{DataDef, FnId, Tcx, TyId, TyKind};
    let g = corpus();
    let (_, _, bs) = g.iter().find(|(_, _, bs)| bs.iter().any(|b| b.blocks.len() > 1)).expect("a body");
    let mut b = bs.iter().find(|b| b.blocks.len() > 1).unwrap().clone();
    let l = Place::local(crate::ir::Local(0));
    let span = b.blocks[0].term.span;
    let vt = Operand::Const(Const { ty: TyId(1), kind: ConstKind::Vtable(TyId(2), TyId(3)) });
    b.blocks[0].stmts.push(Stmt { kind: StmtKind::Assign(l.clone(), Rvalue::Use(vt)), span });
    let args = vec![Operand::Copy(l.clone()), Operand::Move(l.clone())];
    b.blocks[0].term.kind = TermKind::Call { func: crate::ir::Callee::Virtual(3, FnId(0)), args, dest: l.clone(), target: Some(crate::ir::Bb(1)) };
    let mut buf = Vec::new();
    encode_body(&b, &mut buf);
    let d = decode_body(&buf, &Remap::default()).expect("decodes");
    assert_eq!(format!("{b:?}"), format!("{d:?}"));
    let mut tcx = Tcx::new();
    let sy = Interner::new();
    let u8_ = tcx.intern(TyKind::Int(crate::ty::IntTy::U8));
    let dy = tcx.intern(TyKind::Dyn(7, vec![u8_]));
    let r = tcx.intern(TyKind::Ref(crate::ty::Mutbl::Not, dy));
    // (no method: the file has no fns, so `FnId(0)` would be past its table)
    tcx.add_data(DataDef::Vtable { ty: u8_, methods: vec![None, None] });
    let file = RmetaWriter::new(0).finish(&tcx, &sy, b"", None);
    let (mut t2, mut sy2) = (Tcx::new(), Interner::new());
    let mut rd = Rmeta::open(Bytes(&file)).unwrap();
    let m = rd.import(&mut t2, &mut sy2).unwrap();
    let TyKind::Ref(_, d2) = t2.kind(m.ty(r.0).unwrap()).clone() else { panic!() };
    assert_eq!(t2.kind(d2), &TyKind::Dyn(7, vec![m.ty(u8_.0).unwrap()]));
    let DataDef::Vtable { ty, methods } = &t2.data[m.data(0).unwrap().0 as usize] else { panic!("{:?}", t2.data) };
    assert_eq!((*ty, methods.len(), methods[0]), (m.ty(u8_.0).unwrap(), 2, None));
}

#[test]
fn ascribe_call_round_trip() {
    // Sema doesn't emit AscribeCall yet: one put in, before a call, with
    // none, 'static, a signature lifetime and an empty type argument.
    use crate::ir::{Stmt, StmtKind, TermKind};
    let calls = |b: &Body| b.blocks.iter().position(|bl| matches!(bl.term.kind, TermKind::Call { .. }));
    let g = corpus();
    let (c, mut b) = g
        .iter()
        .filter_map(|(_, c, bs)| Some((c.as_ref()?, bs)))
        .find_map(|(c, bs)| bs.iter().find(|b| calls(b).is_some()).map(|b| (c, b.clone())))
        .expect("a body with a call");
    let bi = calls(&b).unwrap();
    let span = b.blocks[bi].term.span;
    let kind = StmtKind::AscribeCall { lts: vec![u32::MAX, 0, 1], targs: vec![vec![], vec![2, u32::MAX]] };
    b.blocks[bi].stmts.push(Stmt { kind: kind.clone(), span });
    assert_eq!(crate::ir::validate::validate(&c.tcx, &b), Ok(()));
    let p = print_body(&c.tcx, &c.sy, &b);
    assert!(p.contains("AscribeCall([_, '0, '1], [[], ['2, _]]);"), "{p}");
    let mut buf = Vec::new();
    encode_body(&b, &mut buf);
    let d = decode_body(&buf, &Remap::default()).expect("decodes");
    assert_eq!(format!("{b:?}"), format!("{d:?}"));
    for cut in [buf.len() - 1, buf.len() / 2] {
        assert!(decode_body(&buf[..cut], &Remap::default()).is_err(), "a {cut}-byte prefix decoded");
    }
    // Two in one block, or one in a block not ending in a call: invalid.
    b.blocks[bi].stmts.push(Stmt { kind: kind.clone(), span });
    assert!(crate::ir::validate::validate(&c.tcx, &b).is_err());
    b.blocks[bi].stmts.pop();
    if let Some(bj) = b.blocks.iter().position(|bl| !matches!(bl.term.kind, TermKind::Call { .. })) {
        b.blocks[bj].stmts.push(Stmt { kind, span });
        assert!(crate::ir::validate::validate(&c.tcx, &b).is_err());
    }
}

#[test]
fn closure_rvalues_round_trip() {
    // M6's rvalues (no source makes them yet): a unique borrow and a
    // closure aggregate, encoded and decoded.
    use crate::ir::{AggKind, BorrowKind, Operand, Place, Rvalue, Stmt, StmtKind};
    let g = corpus();
    let (_, _, bs) = g.iter().find(|(_, _, bs)| !bs.is_empty()).expect("a body");
    let mut b = bs[0].clone();
    let span = b.blocks[0].term.span;
    let l = Place::local(crate::ir::Local(0));
    let agg = Rvalue::Aggregate(AggKind::Closure(crate::ty::ClosureId(3), vec![crate::ty::TyId(1)]), vec![Operand::Copy(l.clone())]);
    for rv in [Rvalue::Ref(BorrowKind::Unique, l.clone()), agg] {
        b.blocks[0].stmts.push(Stmt { kind: StmtKind::Assign(l.clone(), rv), span });
    }
    let mut buf = Vec::new();
    encode_body(&b, &mut buf);
    let d = decode_body(&buf, &Remap::default()).expect("decodes");
    assert_eq!(format!("{b:?}"), format!("{d:?}"));
}

#[test]
fn ascribe_place_round_trip() {
    // Sema doesn't emit AscribePlace yet: one put in, of a projected place,
    // with 'static, a signature lifetime and none.
    use crate::ir::{Place, Proj, Stmt, StmtKind};
    let g = corpus();
    let (c, mut b) = g
        .iter()
        .filter_map(|(_, c, bs)| Some((c.as_ref()?, bs)))
        .find_map(|(c, bs)| bs.iter().find(|b| b.arg_count >= 1).map(|b| (c, b.clone())))
        .expect("a body with a local");
    let span = b.blocks[0].term.span;
    let p = Place { local: crate::ir::Local(1), proj: Vec::new() };
    b.blocks[0].stmts.insert(0, Stmt { kind: StmtKind::AscribePlace(p, vec![0, 1, u32::MAX]), span });
    assert_eq!(crate::ir::validate::validate(&c.tcx, &b), Ok(()));
    let pr = print_body(&c.tcx, &c.sy, &b);
    assert!(pr.contains("AscribePlace(_1, '0, '1, _);"), "{pr}");
    let mut buf = Vec::new();
    encode_body(&b, &mut buf);
    let d = decode_body(&buf, &Remap::default()).expect("decodes");
    assert_eq!(format!("{b:?}"), format!("{d:?}"));
    // A place that doesn't type: invalid.
    let bad = Place { local: crate::ir::Local(1), proj: vec![Proj::Field(99)] };
    b.blocks[0].stmts[0].kind = StmtKind::AscribePlace(bad, Vec::new());
    assert!(crate::ir::validate::validate(&c.tcx, &b).is_err());
}

#[test]
fn box_frees_round_trip() {
    // Sema doesn't fill box_frees yet: two entries put in, a concrete and
    // a generic callee of a one-parameter fn.
    use crate::ir::Callee;
    use crate::ty::FnId;
    let g = corpus();
    let (c, mut b) = g
        .iter()
        .filter_map(|(_, c, bs)| Some((c.as_ref()?, bs)))
        .find_map(|(c, bs)| bs.iter().find(|b| b.arg_count >= 1).map(|b| (c, b.clone())))
        .expect("a body with a local");
    let one = c.tcx.fns.iter().position(|f| f.params.len() == 1).map(|i| FnId(i as u32)).expect("a one-parameter fn");
    let (t0, t1) = (b.locals[0].ty, b.locals[1].ty);
    let t2 = if t1 == t0 { c.tcx.lookup(&crate::ty::TyKind::Bool).expect("bool") } else { t1 };
    b.box_frees = vec![(t0, Callee::Fn(one)), (t2, Callee::Generic(one, vec![t0]))];
    assert_eq!(crate::ir::validate::validate(&c.tcx, &b), Ok(()));
    let sym = c.tcx.func(one).symbol.clone();
    let pr = print_body(&c.tcx, &c.sy, &b);
    assert!(pr.contains(&format!("    box_free ")) && pr.contains(&format!(" = {sym};")), "{pr}");
    let mut buf = Vec::new();
    encode_body(&b, &mut buf);
    let d = decode_body(&buf, &Remap::default()).expect("decodes");
    assert_eq!(format!("{b:?}"), format!("{d:?}"));
    for cut in [buf.len() - 1, buf.len() - 2] {
        assert!(decode_body(&buf[..cut], &Remap::default()).is_err(), "a {cut}-byte prefix decoded");
    }
    // Two entries for one T, or a fn pointer: invalid.
    b.box_frees.push((t0, Callee::Fn(one)));
    assert!(crate::ir::validate::validate(&c.tcx, &b).is_err());
    b.box_frees.pop();
    b.box_frees.push((t0, Callee::Ptr(crate::ir::Operand::Copy(crate::ir::Place { local: crate::ir::Local(1), proj: Vec::new() }))));
    assert!(crate::ir::validate::validate(&c.tcx, &b).is_err());
}

#[test]
fn corpus_round_trip() {
    let (mut bodies, mut stmts, mut enc, mut inmem) = (0usize, 0usize, 0usize, 0usize);
    let mut buf = Vec::new();
    let id = Remap::default();
    let g = corpus();
    for (name, c, bs) in g.iter() {
        for b in bs {
            buf.clear();
            encode_body(b, &mut buf);
            let d = decode_body(&buf, &id).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(format!("{b:?}"), format!("{d:?}"), "{name}: the body differs after a round trip");
            if let Some(c) = &c {
                assert_eq!(print_body(&c.tcx, &c.sy, b), print_body(&c.tcx, &c.sy, &d), "{name}");
            }
            // every proper prefix is an error, not a panic
            for cut in [0, 1, buf.len() / 2, buf.len() - 1] {
                assert!(decode_body(&buf[..cut], &id).is_err(), "{name}: a {cut}-byte prefix decoded");
            }
            bodies += 1;
            stmts += b.blocks.iter().map(|bl| bl.stmts.len() + 1).sum::<usize>();
            enc += buf.len();
            inmem += mem(b);
        }
    }
    assert!(bodies > 1000, "{bodies} bodies");
    // the time to encode and decode them all, best of 5 (the same guard:
    // a second lock here would deadlock)
    let all: Vec<Body> = g.iter().flat_map(|(_, _, bs)| bs.iter().cloned()).collect();
    let (mut te, mut td) = (f64::MAX, f64::MAX);
    for _ in 0..5 {
        let t = std::time::Instant::now();
        let mut blobs: Vec<Vec<u8>> = Vec::with_capacity(all.len());
        for b in &all {
            let mut v = Vec::new();
            encode_body(b, &mut v);
            blobs.push(v);
        }
        te = te.min(t.elapsed().as_secs_f64());
        let t = std::time::Instant::now();
        for v in &blobs {
            core::hint::black_box(decode_body(v, &id).unwrap());
        }
        td = td.min(t.elapsed().as_secs_f64());
    }
    std::eprintln!("meta: encode {:.2} ms ({:.0} MB/s), decode {:.2} ms ({:.0} MB/s)", te * 1e3, enc as f64 / te / 1e6, td * 1e3, enc as f64 / td / 1e6);
    std::eprintln!(
        "meta: {bodies} bodies, {stmts} statements and terminators: {enc} bytes encoded ({:.1} per statement), {inmem} in memory ({:.1} per statement)",
        enc as f64 / stmts as f64,
        inmem as f64 / stmts as f64
    );
}

#[test]
fn remap_ids() {
    use crate::ty::TyId;
    let g = corpus();
    let (_, c, bs) = g.iter().find(|(n, ..)| n.ends_with("/hello.rs")).unwrap();
    let c = c.as_ref().unwrap();
    let b = &bs[0];
    let mut buf = Vec::new();
    encode_body(b, &mut buf);
    // every type id + 1000, every fn id + 7
    let m = Remap {
        tys: (0..c.tcx.tys.len() as u32).map(|i| TyId(i + 1000)).collect(),
        fns: super::Ids { lo: 7, n: c.tcx.fns.len() as u32 },
        ..Remap::default()
    };
    let d = decode_body(&buf, &m).unwrap();
    assert_eq!(d.func.0, b.func.0 + 7);
    for (x, y) in b.locals.iter().zip(&d.locals) {
        assert_eq!(y.ty.0, x.ty.0 + 1000);
    }
    // an id past the table is an error
    let short = Remap { tys: alloc::vec![TyId(0)], ..Remap::default() };
    assert!(decode_body(&buf, &short).is_err() || b.locals.iter().all(|l| l.ty.0 == 0));
}

#[test]
fn leb128() {
    let mut v = Vec::new();
    let xs = [0u64, 1, 127, 128, 300, u32::MAX as u64, u64::MAX];
    for &x in &xs {
        leb::u(&mut v, x);
    }
    let ys = [0i64, -1, 1, -64, 64, i64::MIN, i64::MAX];
    for &y in &ys {
        leb::i(&mut v, y);
    }
    let mut r = Rd::new(&v);
    for &x in &xs {
        assert_eq!(r.u().unwrap(), x);
    }
    for &y in &ys {
        assert_eq!(r.i().unwrap(), y);
    }
    assert!(r.at_end());
    // an 11-byte varint is an error
    let mut r = Rd::new(&[0xff; 11]);
    assert!(r.u().is_err());
    // u32's fast path and its loop: every width, the largest, and what
    // doesn't fit (a fifth byte over 0x0f, a sixth) or is cut short
    let mut v = Vec::new();
    let ws = [0u32, 0x7f, 0x80, 0x3fff, 0x4000, 0x1f_ffff, 0x20_0000, 0xfff_ffff, 0x1000_0000, u32::MAX];
    for &w in &ws {
        leb::u(&mut v, w as u64);
    }
    let mut r = Rd::new(&v);
    for &w in &ws {
        assert_eq!(r.u32().unwrap(), w);
    }
    assert!(r.at_end());
    let mut big = Vec::new();
    leb::u(&mut big, u32::MAX as u64 + 1);
    assert!(Rd::new(&big).u32().is_err());
    assert!(Rd::new(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x00]).u32().is_err());
    assert!(Rd::new(&[0x80, 0x80]).u32().is_err());
    assert!(Rd::new(&[]).u32().is_err());
}

/// SigRegions.self_ty (and param_bounds) survive the fn record: put on a
/// fn with regions (sema doesn't fill self_ty yet), written, imported.
#[test]
fn self_ty_round_trip() {
    use crate::syntax::intern::Interner;
    use crate::ty::Tcx;
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/borrowck/ok_field_repeated_lifetime.rs");
    let opts = Options { edition: Edition::E2021, overflow_checks: true, probe: None, all_std: false, lib: false };
    let mut c = analyze("x.rs", std::fs::read(p).unwrap(), opts, &mut Vec::new(), &mut Collect::default()).unwrap();
    let i = c.tcx.fns.iter().position(|f| f.regions.as_ref().is_some_and(|r| r.count >= 2)).expect("a fn of two lifetimes");
    let t = c.tcx.fns[i].params[0];
    {
        let r = c.tcx.fns[i].regions.as_mut().unwrap();
        r.self_ty = Some((t, vec![1, 0, 2]));
        r.param_bounds = vec![(0, 1)];
    }
    let mut j = c.tcx.fns.iter().position(|f| f.regions.is_some()).unwrap();
    if j == i {
        j = c.tcx.fns.iter().rposition(|f| f.regions.is_some()).unwrap();
    }
    let file = RmetaWriter::new(0).finish(&c.tcx, &c.sy, b"", None);
    let (mut tcx, mut sy) = (Tcx::new(), Interner::new());
    let mut r = Rmeta::open(Bytes(&file)).unwrap();
    let m = r.import(&mut tcx, &mut sy).unwrap();
    for k in [i, j] {
        let f = rmeta::decode_fn(&r.fn_record(k as u32).unwrap(), &m).unwrap();
        let want = c.tcx.fns[k].regions.clone().map(|mut x| {
            x.self_ty = x.self_ty.map(|(t, s)| (m.ty(t.0).unwrap(), s));
            x
        });
        assert_eq!(f.regions, want, "fn {k}");
    }
}

/// Each corpus crate as an `.rmeta` with all its bodies, imported into a
/// fresh Tcx and interner and into one holding another crate already
/// (every id shifted): each body, fetched through the index alone and
/// decoded through the import's Remap, prints the same `--emit=ir` text;
/// each fn record read by itself is the imported fn.
#[test]
fn rmeta_import() {
    use crate::syntax::intern::Interner;
    use crate::ty::Tcx;
    let all = corpus();
    let (mut files, mut tables, mut blobs, mut crates, mut glue) = (0usize, 0usize, 0usize, 0usize, 0usize);
    // the crate already there for the second import (analyzed afresh
    // each time: the interner doesn't clone)
    let base = || {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/run-pass/hello.rs");
        let opts = Options { edition: Edition::E2021, overflow_checks: true, probe: None, all_std: false, lib: false };
        analyze("hello.rs", std::fs::read(p).unwrap(), opts, &mut Vec::new(), &mut Collect::default()).unwrap()
    };
    for (name, c, bs) in all.iter() {
        let Some(c) = c else { continue };
        let mut w = RmetaWriter::new(0);
        for b in bs {
            w.body(b);
        }
        let blob_bytes: usize = bs.iter().map(|b| {
            let mut v = Vec::new();
            encode_body(b, &mut v);
            v.len()
        }).sum();
        let file = w.finish(&c.tcx, &c.sy, b"sema!", None);
        files += file.len();
        blobs += blob_bytes;
        tables += file.len() - blob_bytes;
        crates += 1;
        for into_base in [false, true] {
            let (mut tcx, mut sy) = if into_base {
                let mut b = base();
                // two stds (both crates analyzed with embedded std): only the
                // imported crate's bodies are printed, so its Box is lang's
                b.tcx.lang.boxed = None;
                (b.tcx, b.sy)
            } else {
                (Tcx::new(), Interner::new())
            };
            let f0 = tcx.fns.len() as u32;
            let mut r = Rmeta::open(Bytes(&file)).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let m = r.import(&mut tcx, &mut sy).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(r.sema().unwrap(), b"sema!");
            assert_eq!(tcx.fns.len() as u32, f0 + c.tcx.fns.len() as u32);
            for b in bs {
                let blob = r.body_blob(b.func.0).unwrap().unwrap_or_else(|| panic!("{name}: no blob for fn {}", b.func.0));
                let d = decode_body(&blob, &m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                assert_eq!(d.func.0, f0 + b.func.0);
                assert_eq!(print_body(&c.tcx, &c.sy, b), print_body(&tcx, &sy, &d), "{name} (into a crate: {into_base})");
            }
            for i in 0..c.tcx.fns.len() as u32 {
                let f = rmeta::decode_fn(&r.fn_record(i).unwrap(), &m).unwrap();
                let g = &tcx.fns[(f0 + i) as usize];
                assert_eq!((&f.symbol, f.params.clone(), f.ret, f.kind), (&g.symbol, g.params.clone(), g.ret, g.kind), "{name}");
                // the writer's Local fns: Foreign here unless generic
                let w = &c.tcx.fns[i as usize];
                assert_eq!(g.symbol, w.symbol, "{name}: a symbol rebuilt differently");
                let want = match (w.kind, w.generics) {
                    (crate::ty::FnKind::Extern, _) => crate::ty::FnKind::Extern,
                    (_, 0) => crate::ty::FnKind::Foreign,
                    _ => crate::ty::FnKind::Local,
                };
                assert_eq!(g.kind, want, "{name}: {}", g.symbol);
            }
            assert_eq!(r.body_blob(u32::MAX).unwrap(), None);
            // the drop glue, and the generic ADTs' drop fns, come across
            for &(t, g) in &c.tcx.drop_glue {
                assert_eq!(tcx.drop_glue_of(m.ty(t.0).unwrap()), Some(m.func(g.0).unwrap()), "{name}");
                glue += 1;
            }
            for (i, a) in c.tcx.adts.iter().enumerate() {
                let b = &tcx.adts[m.adt(i as u32).unwrap().0 as usize];
                assert_eq!(b.drop_fn, a.drop_fn.map(|f| m.func(f.0).unwrap()), "{name}");
            }
        }
        // a cut file doesn't open
        assert!(Rmeta::open(Bytes(&file[..file.len() - 1])).is_err());
    }
    assert!(crates > 300, "{crates} crates");
    assert!(glue > 0, "no drop glue in the corpus");
    std::eprintln!("meta: {crates} .rmeta files, {files} bytes: tables {tables}, blobs {blobs}");
}

/// The time to open and import each corpus crate's `.rmeta` (tables only:
/// no blob decoded) into a fresh Tcx, on the host; the largest alone.
#[test]
fn rmeta_load_time() {
    use crate::syntax::intern::Interner;
    use crate::ty::Tcx;
    // tables only: the import reads nothing else
    let g = corpus();
    let files: Vec<Vec<u8>> = g.iter().filter_map(|(_, c, _)| c.as_ref().map(|c| RmetaWriter::new(0).finish(&c.tcx, &c.sy, &[], None))).collect();
    let load = |f: &[u8]| {
        let (mut tcx, mut sy) = (Tcx::new(), Interner::new());
        let mut r = Rmeta::open(Bytes(f)).unwrap();
        core::hint::black_box(r.import(&mut tcx, &mut sy).unwrap());
    };
    let best = |f: &dyn Fn()| {
        (0..5)
            .map(|_| {
                let t = std::time::Instant::now();
                f();
                t.elapsed().as_secs_f64()
            })
            .fold(f64::MAX, f64::min)
    };
    let tables: usize = files.iter().map(|f| f.len()).sum();
    let all = best(&|| files.iter().for_each(|f| load(f)));
    let big = files.iter().max_by_key(|f| f.len()).unwrap();
    let one = best(&|| load(big));
    std::eprintln!(
        "meta: import the tables of {} crates, {} bytes: {:.2} ms; the largest, {} bytes: {:.3} ms",
        files.len(),
        tables,
        all * 1e3,
        big.len(),
        one * 1e3
    );
}

/// The generic store gives back each body as it went in, by fn, in any
/// order; a fn goes in once.
#[test]
fn body_store() {
    let g = corpus();
    let all: Vec<Body> = g.iter().flat_map(|(_, _, bs)| bs.iter().cloned()).collect();
    let mut st = super::BodyStore::new();
    let n = all.len() as u32;
    // fn ids out of order, with gaps
    let id = |i: u32| FnId((i * 7919) % (3 * n));
    let mut inmem = 0;
    for (i, b) in all.iter().enumerate() {
        st.insert(id(i as u32), b).unwrap();
        inmem += mem(b);
    }
    assert_eq!(st.len(), all.len());
    assert!(st.insert(id(3), &all[0]).is_err(), "a second body for one fn");
    assert_eq!(st.len(), all.len());
    for (i, b) in all.iter().enumerate().rev() {
        assert!(st.contains(id(i as u32)));
        let d = st.get(id(i as u32)).unwrap().unwrap();
        assert_eq!(format!("{b:?}"), format!("{d:?}"));
    }
    let missing = (0..3 * n).map(FnId).find(|&f| !st.contains(f)).unwrap();
    assert!(st.get(missing).unwrap().is_none());
    assert!(st.get(FnId(10 * n)).unwrap().is_none());
    std::eprintln!("body store: {} bodies, {} B of blobs, {} B in memory", st.len(), st.bytes(), inmem);
}

/// DataDef::Static round-trips through `.rmeta`, including a value that
/// refers to a later data item (the import's data ids are all known first).
#[test]
fn rmeta_static_data() {
    use crate::syntax::intern::Interner;
    use crate::ty::{DataDef, DataId, DataVal, Tcx, TyKind};
    let mut tcx = Tcx::new();
    let sy = Interner::new();
    let u32_ = tcx.intern(TyKind::Int(crate::ty::IntTy::U32));
    let r = tcx.intern(TyKind::Ref(crate::ty::Mutbl::Not, u32_));
    let tup = tcx.intern(TyKind::Tuple(alloc::vec![r, u32_]));
    // data 0 refers to data 2, declared after it
    let a = tcx.add_data(DataDef::Static { ty: tup, val: DataVal::Agg(alloc::vec![DataVal::Ref(DataId(2)), DataVal::Variant(1, alloc::vec![DataVal::Int(7), DataVal::Zst])]) });
    let s = tcx.add_data(DataDef::Bytes(b"hi".to_vec()));
    let b = tcx.add_data(DataDef::Static { ty: u32_, val: DataVal::Int(5) });
    let _ = (a, s, b);
    let file = RmetaWriter::new(0).finish(&tcx, &sy, b"", None);
    let (mut t2, mut sy2) = (Tcx::new(), Interner::new());
    // something already there, so ids move
    t2.add_data(DataDef::Bytes(b"x".to_vec()));
    let mut rd = Rmeta::open(Bytes(&file)).unwrap();
    let m = rd.import(&mut t2, &mut sy2).unwrap();
    let d0 = m.data(0).unwrap();
    let DataDef::Static { ty, val } = &t2.data[d0.0 as usize] else { panic!("{:?}", t2.data[d0.0 as usize]) };
    assert_eq!(*ty, m.ty(tup.0).unwrap());
    assert_eq!(*val, DataVal::Agg(alloc::vec![DataVal::Ref(m.data(2).unwrap()), DataVal::Variant(1, alloc::vec![DataVal::Int(7), DataVal::Zst])]));
    assert!(matches!(t2.data[m.data(2).unwrap().0 as usize], DataDef::Static { val: DataVal::Int(5), .. }));
}

/// The encoding is pinned to rmeta::FORMAT: the lowering tests' hand-built
/// crates (no sema, no std: they change only with codegen's irb), each
/// written with all its bodies, hash to DIGEST with the header's build id
/// zeroed. An encoding change that fails this bumps FORMAT and updates
/// DIGEST; a change to irb's programs updates DIGEST alone.
#[test]
fn format_pinned() {
    const DIGEST: u64 = 0x2abf_21ec_0136_495e;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut n = 0;
    for p in crate::codegen::test_programs() {
        let mut w = RmetaWriter::new(rmeta::STD);
        for b in &p.c.bodies {
            w.body(b);
        }
        let mut file = w.finish(&p.c.tcx, p.c.sy(), b"sema", None);
        file[16..24].fill(0);
        for x in file {
            h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
        }
        n += 1;
    }
    assert!(n > 10);
    assert_eq!((rmeta::FORMAT, h), (20, DIGEST), "the .rmeta encoding changed: bump FORMAT (and DIGEST)");
}

/// The closure table (M6, contract 3.1.8): codegen's closures program
/// written and imported into a crate that has closures of its own. Each
/// closure's parent, body, kind and upvars come across with their ids
/// remapped, closure types re-intern as `Closure` of the remapped id, and
/// a body's `AggKind::Closure` decodes to it.
#[test]
fn rmeta_closures() {
    use crate::ir::{AggKind, Rvalue, StmtKind};
    use crate::syntax::intern::Interner;
    use crate::ty::{ClosureDef, ClosureId, ClosureKind, FnId, Tcx, TyKind};
    let p = crate::codegen::test_programs().into_iter().find(|p| p.name == "closures").unwrap();
    let (wt, bodies) = (&p.c.tcx, &p.c.bodies);
    assert!(wt.closures.len() >= 5);
    let mut w = RmetaWriter::new(0);
    for b in bodies {
        w.body(b);
    }
    let file = w.finish(wt, p.c.sy(), b"", None);
    let (mut tcx, mut sy) = (Tcx::new(), Interner::new());
    let unit = tcx.unit();
    tcx.closures.push(ClosureDef { parent: FnId(0), body: FnId(0), kind: ClosureKind::Fn, upvars: Vec::new(), pending: false });
    let mut r = Rmeta::open(Bytes(&file)).unwrap();
    let m = r.import(&mut tcx, &mut sy).unwrap();
    assert_eq!(tcx.closures.len(), 1 + wt.closures.len());
    for (i, a) in wt.closures.iter().enumerate() {
        let k = m.closure(i as u32).unwrap();
        assert_eq!(k, ClosureId(1 + i as u32));
        let b = &tcx.closures[k.0 as usize];
        assert_eq!((b.parent, b.body, b.kind, b.pending), (m.func(a.parent.0).unwrap(), m.func(a.body.0).unwrap(), a.kind, false));
        assert_eq!(b.upvars.len(), a.upvars.len());
        for (x, y) in a.upvars.iter().zip(&b.upvars) {
            assert_eq!((m.ty(x.ty.0).unwrap(), x.kind, x.span), (y.ty, y.kind, y.span));
        }
    }
    // the closure types: live, each the remapped closure's
    let mut n = 0;
    for (i, k) in wt.tys.iter().enumerate() {
        if let TyKind::Closure(c, ts) = k {
            let ts: Vec<_> = ts.iter().map(|t| m.ty(t.0).unwrap()).collect();
            assert_eq!(tcx.kind(m.ty(i as u32).unwrap()), &TyKind::Closure(m.closure(c.0).unwrap(), ts));
            n += 1;
        }
    }
    assert!(n >= 5, "{n} closure types");
    // main's aggregates
    let mut aggs = 0;
    for b in bodies {
        let d = decode_body(&r.body_blob(b.func.0).unwrap().unwrap(), &m).unwrap();
        for (x, y) in b.blocks.iter().zip(&d.blocks) {
            for (s, t) in x.stmts.iter().zip(&y.stmts) {
                if let (StmtKind::Assign(_, Rvalue::Aggregate(AggKind::Closure(c, _), _)), StmtKind::Assign(_, Rvalue::Aggregate(AggKind::Closure(e, _), _))) = (&s.kind, &t.kind) {
                    assert_eq!(*e, m.closure(c.0).unwrap());
                    aggs += 1;
                }
            }
        }
    }
    assert!(aggs >= 5, "{aggs} closure aggregates");
    assert_ne!(unit, crate::ty::TyId(u32::MAX));
}

/// The header: flags and build id read back; another format, or a cut
/// header, doesn't open.
#[test]
fn rmeta_header() {
    use crate::ty::Tcx;
    let sy = crate::syntax::intern::Interner::new();
    let file = RmetaWriter::new(rmeta::STD).finish(&Tcx::new(), &sy, b"", None);
    let r = Rmeta::open(Bytes(&file)).unwrap();
    assert_eq!((r.flags(), r.build()), (rmeta::STD, BUILD_ID));
    assert_eq!(&file[..8], b"RSCMETA1");
    let mut f2 = file.clone();
    f2[8] ^= 0x40;
    assert_eq!(Rmeta::open(Bytes(&f2)).err(), Some(Error::Format));
    let mut f3 = file.clone();
    f3[0] = b'X';
    assert_eq!(Rmeta::open(Bytes(&f3)).err(), Some(Error::NotRmeta));
    assert!(Rmeta::open(Bytes(&file[..20])).is_err());
}

/// Options::lib: an empty root and all of std, with no `fn main` asked
/// for and no entry point made (the `-Z build-std` crate).
#[test]
fn lib_crate_no_main() {
    let mut opts = Options::new(Edition::E2021);
    opts.all_std = true;
    opts.lib = true;
    let mut diags = Vec::new();
    let c = analyze("std.rs", Vec::new(), opts, &mut diags, &mut Collect::default());
    assert!(diags.iter().all(|d| d.level != crate::diag::Level::Error), "{diags:?}");
    let c = c.expect("the std crate");
    assert!(c.tcx.lang.main.is_none() && c.tcx.lang.entry.is_none());
    assert!(c.tcx.fns.iter().all(|f| f.symbol != "rs_user_main"));
    // without lib, the same crate wants a main
    let mut diags = Vec::new();
    let _ = analyze("std.rs", Vec::new(), Options::new(Edition::E2021), &mut diags, &mut Collect::default());
    assert!(diags.iter().any(|d| d.code == Some("E0601")), "{diags:?}");
}

/// Lang::boxed comes across (into a crate without one), its id remapped.
#[test]
fn rmeta_lang_boxed() {
    use crate::syntax::intern::Interner;
    use crate::ty::{AdtDef, AdtId, AdtKind, Tcx};
    let mut tcx = Tcx::new();
    let mut sy = Interner::new();
    let n = sy.intern(b"Box");
    let adt = AdtDef { name: n, kind: AdtKind::Struct, variants: Vec::new(), is_copy: false, has_drop: false, drop_fn: None, span: Default::default(), file: crate::diag::FileId(0), generics: 1, repr: 0 };
    tcx.adts.push(adt.clone());
    tcx.adts.push(adt);
    tcx.lang.boxed = Some(AdtId(1));
    let file = RmetaWriter::new(0).finish(&tcx, &sy, b"", None);
    let (mut t2, mut sy2) = (Tcx::new(), Interner::new());
    t2.adts.push(tcx.adts[0].clone());
    let m = Rmeta::open(Bytes(&file)).unwrap().import(&mut t2, &mut sy2).unwrap();
    assert_eq!(t2.lang.boxed, Some(m.adt(1).unwrap()));
    assert_eq!(t2.lang.boxed, Some(AdtId(2)));
}


/// Interner::reserve (for std.rmeta's strings): what it made room for is
/// interned without growing anything, and lookups still find each symbol.
#[test]
fn interner_reserve() {
    use crate::syntax::intern::Interner;
    for mut it in [Interner::new(), Interner::empty()] {
        let names: Vec<String> = (0..1500).map(|i| std::format!("std_name_{i}")).collect();
        let bytes: usize = names.iter().map(|n| n.len()).sum();
        it.reserve(names.len(), bytes);
        let room = it.heap_bytes();
        let syms: Vec<_> = names.iter().map(|n| it.intern(n.as_bytes())).collect();
        assert_eq!(it.heap_bytes(), room);
        for (n, s) in names.iter().zip(&syms) {
            assert_eq!(it.lookup(n.as_bytes()), Some(*s));
            assert_eq!(it.str(*s), n.as_str());
        }
    }
}
