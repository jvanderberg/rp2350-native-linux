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

/// Each corpus program's bodies, with its tables when analysis succeeds.
fn corpus() -> Vec<(String, Option<crate::sema::Crate>, Vec<Body>)> {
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
            let opts = Options { edition: Edition::E2021, overflow_checks: true, probe: None };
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
fn corpus_round_trip() {
    let (mut bodies, mut stmts, mut enc, mut inmem) = (0usize, 0usize, 0usize, 0usize);
    let mut buf = Vec::new();
    let id = Remap::default();
    for (name, c, bs) in corpus() {
        for b in &bs {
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
    // the time to encode and decode them all, best of 5
    let all: Vec<Body> = corpus().into_iter().flat_map(|(_, _, bs)| bs).collect();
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
    use crate::ty::{FnId, TyId};
    let (_, c, bs) = corpus().into_iter().find(|(n, ..)| n.ends_with("/hello.rs")).unwrap();
    let c = c.unwrap();
    let b = &bs[0];
    let mut buf = Vec::new();
    encode_body(b, &mut buf);
    // every type id + 1000, every fn id + 7
    let m = Remap {
        tys: (0..c.tcx.tys.len() as u32).map(|i| TyId(i + 1000)).collect(),
        fns: (0..c.tcx.fns.len() as u32).map(|i| FnId(i + 7)).collect(),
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
}
