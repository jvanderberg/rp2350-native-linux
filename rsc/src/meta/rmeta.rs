//! The `.rmeta` file: a library crate's tables and IR blobs (plan 4.2).
//!
//! ```text
//! "RSCMETA1"  format u32  flags u32  build u64       (the header, 24 bytes)
//! body blobs, appended as the bodies come             (meta::body)
//! sections: strings files tys adts adt_regions fns closures data lang sema
//!     str_index
//! trailer (u32 little-endian, fixed width, for pread):
//!     NSEC  nfns  nadts  nbodies
//!     (off, len) of each section
//!     fn record offsets   [nfns + 1]   (record i is [off[i], off[i+1]))
//!     adt record offsets  [nadts + 1]
//!     body offsets        [nfns + 1]   (fn i's blob is [off[i], off[i+1]),
//!                                       empty for none: the blobs are in fn order)
//! footer: trailer offset u32, trailer length u32, "RSCM"
//! ```
//!
//! Inside the sections everything is LEB128, ids are the writer's (a
//! [`Remap`] turns them into the reader's), and symbols are indexes into
//! the strings section, which is the writer's whole interner in order (so
//! a body blob's names need no translation). A reader can `pread` the
//! footer and trailer, then one fn record or one body blob on demand
//! ([`Rmeta::fn_record`], [`Rmeta::body_blob`]); [`Rmeta::import`] reads
//! the tables into a crate's `Tcx` and interner.
//!
//! Types are a graph: each entry names its components by earlier entries'
//! ids, and the reader interns them in order. An entry that refers to one
//! of semantic analysis's inference variables (bit 31), or to an entry
//! after it, is dead: written as such, and an error if a blob uses it.
//!
//! The header (docs/rsc-m5-rmeta.md section 3): [`FORMAT`], bumped with
//! any change to how a section, record or blob is encoded; flags
//! ([`STD`]); and the [`BUILD_ID`](super::BUILD_ID) of the rsc that wrote
//! it. [`Rmeta::open`] rejects another format; the build id is the
//! caller's to compare ([`Rmeta::build`]).
//!
//! The sema section is opaque here: sema's trait and impl tables, written
//! and read by sema ([`RmetaWriter::finish`] takes it, [`Rmeta::sema`]
//! gives it back).
//!
//! The str_index section (G262) lets a reader leave the strings section in
//! the file ([`Rmeta::str_index`]): u32 little-endian, the strings' and
//! the fn symbol prefixes' counts, the offset in the strings section of
//! every [`STR_GROUP`]th string then their end, the same of the prefixes
//! (front-coded within a group of [`STR_GROUP`]), then the strings by
//! [`hash`](crate::syntax::intern::hash): where each of 256 buckets (the
//! hash's top byte) starts, then the end, and per string, bucket by
//! bucket, the hash's low 16 bits above its index.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::leb::{self, bad, Rd};
use super::{encode_body, Error, Remap, R};
use crate::diag::FileId;
use crate::ir::Body;
use crate::syntax::ast::Sp;
use crate::syntax::intern::{Interner, Sym};

/// The lazy strings' index: the offset of one string (and one fn symbol
/// prefix) in this many.
pub const STR_GROUP: usize = 16;

/// The str_index section's tables (but the strings by hash, read when
/// used: from `by_hash` on).
pub struct StrIndex {
    pub n: u32,
    /// the strings section's offset of every `STR_GROUP`th string, then
    /// their end
    pub strs: Vec<u32>,
    /// the same of the fn symbol prefixes
    pub prefixes: Vec<u32>,
    /// where each bucket's (hash, index) words start, then the end
    pub buckets: Vec<u32>,
    pub by_hash: u32,
}

/// Prefix `k` of a group's bytes (front-coded from its first).
pub fn group_prefix(b: &[u8], k: usize) -> R<String> {
    let mut r = Rd::new(b);
    let mut p: Vec<u8> = Vec::new();
    for _ in 0..=k {
        let n = r.u32()? as usize;
        if n > p.len() {
            return Err(bad(Error::Corrupt));
        }
        p.truncate(n);
        p.extend_from_slice(r.bytes()?);
    }
    String::from_utf8(p).map_err(|_| bad(Error::Corrupt))
}
use crate::ty::*;

const MAGIC: &[u8; 8] = b"RSCMETA1";
const FOOT: &[u8; 4] = b"RSCM";
/// The encoding's version: bump it with any change to what the writer
/// puts in a section, a record or a blob (`meta::body` included), and
/// update `meta::tests::format_pinned`.
pub const FORMAT: u32 = 20;
/// Header flag: this is std.
pub const STD: u32 = 1;
const HDR: usize = 24;

/// The sections, in file order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sec {
    Strings,
    Files,
    Tys,
    Adts,
    AdtRegions,
    Fns,
    /// The closure table (M6): each closure's parent and body fns, kind
    /// and upvars, so that a library's generic fn containing a closure
    /// can be instantiated by its readers.
    Closures,
    Data,
    Lang,
    Sema,
    StrIndex,
}
const NSEC: usize = 11;

/// A type entry that can't be read (it refers to an inference variable).
pub const DEAD_TY: TyId = TyId(u32::MAX);

const INTS: [IntTy; 10] =
    [IntTy::I8, IntTy::I16, IntTy::I32, IntTy::I64, IntTy::Isize, IntTy::U8, IntTy::U16, IntTy::U32, IntTy::U64, IntTy::Usize];

// ----------------------------------------------------------------------
// writing

/// Writes one `.rmeta`: bodies as they come, then the tables.
pub struct RmetaWriter {
    out: Vec<u8>,
    /// (writer's fn id, offset, length)
    bodies: Vec<(u32, u32, u32)>,
}

impl RmetaWriter {
    /// A writer of a file with `flags` ([`STD`]), stamped with this rsc's
    /// build id.
    pub fn new(flags: u32) -> RmetaWriter {
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&super::BUILD_ID.to_le_bytes());
        RmetaWriter { out, bodies: Vec::new() }
    }

    /// Append a body's blob (the IR of a generic or `#[inline]` fn).
    pub fn body(&mut self, b: &Body) {
        let off = self.out.len();
        encode_body(b, &mut self.out);
        self.bodies.push((b.func.0, off as u32, (self.out.len() - off) as u32));
    }

    /// The tables, the trailer and the footer: the whole file. `sema`:
    /// the opaque sema section. `keep`: the types some reader of the file
    /// asks for (by a first file's import, `Sema::std_tys_used`); the
    /// others, but those keep's need, are written dead. None: all.
    pub fn finish(&self, tcx: &Tcx, sy: &Interner, sema: &[u8], keep: Option<&[bool]>) -> Vec<u8> {
        // the blobs in fn order (a body for a fn twice: the first), so
        // that one offset per fn bounds each fn's blob
        let mut bodies = self.bodies.clone();
        bodies.sort_by_key(|b| b.0);
        bodies.dedup_by_key(|b| b.0);
        let mut blobs = self.out[..HDR].to_vec();
        let mut body_ix = Vec::with_capacity(tcx.fns.len() + 1);
        let mut next = bodies.iter().peekable();
        for i in 0..tcx.fns.len() as u32 {
            body_ix.push(blobs.len() as u32);
            if let Some(&&(_, a, l)) = next.peek().filter(|b| b.0 == i) {
                blobs.extend_from_slice(&self.out[a as usize..(a + l) as usize]);
                next.next();
            }
        }
        body_ix.push(blobs.len() as u32);
        let mut out = blobs;
        let o = &mut out;
        let mut secs = [(0u32, 0u32); NSEC];
        let mut fn_ix = Vec::with_capacity(tcx.fns.len() + 1);
        // each fn's symbol as prefix + the rest (its name and a tail): the
        // distinct prefixes once, after the strings (`rs.std.vec.Vec.`; std
        // has a couple of hundred), and per fn the prefix's number and the
        // rest, so that one fn decodes without the interner
        let mut prefixes: Vec<&[u8]> = Vec::new();
        let split: Vec<(u32, &[u8])> = tcx
            .fns
            .iter()
            .map(|f| {
                let (s, name) = (f.symbol.as_bytes(), sy.get(f.name));
                match (0..=s.len().saturating_sub(name.len())).rev().find(|&i| !name.is_empty() && s[i..].starts_with(name)) {
                    Some(i) => {
                        let p = &s[..i];
                        let k = prefixes.iter().position(|x| *x == p).unwrap_or_else(|| {
                            prefixes.push(p);
                            prefixes.len() - 1
                        });
                        (k as u32 + 1, &s[i..])
                    }
                    None => (0, s),
                }
            })
            .collect();
        let mut adt_ix = Vec::with_capacity(tcx.adts.len() + 1);
        let (mut str_ix, mut pfx_ix) = (Vec::new(), Vec::new());
        for (k, sec) in secs.iter_mut().enumerate() {
            let start = o.len();
            match k {
                0 => {
                    leb::u(o, sy.len() as u64);
                    for i in 0..sy.len() {
                        if i % STR_GROUP == 0 {
                            str_ix.push((o.len() - start) as u32);
                        }
                        leb::bytes(o, sy.get(Sym::from_index(i as u32)));
                    }
                    str_ix.push((o.len() - start) as u32);
                    // front-coded: the bytes shared with the one before
                    // (in its group: one decodes alone)
                    leb::u(o, prefixes.len() as u64);
                    let mut prev: &[u8] = &[];
                    for (i, p) in prefixes.iter().enumerate() {
                        if i % STR_GROUP == 0 {
                            pfx_ix.push((o.len() - start) as u32);
                            prev = &[];
                        }
                        let k = p.iter().zip(prev).take_while(|(a, b)| a == b).count();
                        leb::u(o, k as u64);
                        leb::bytes(o, &p[k..]);
                        prev = p;
                    }
                    pfx_ix.push((o.len() - start) as u32);
                }
                1 => {
                    leb::u(o, tcx.files.len() as u64);
                    for f in &tcx.files {
                        leb::bytes(o, f.name.as_bytes());
                        leb::u(o, f.line_starts.len() as u64);
                        let mut prev = 0;
                        for &s in &f.line_starts {
                            leb::u(o, (s - prev) as u64);
                            prev = s;
                        }
                    }
                }
                2 => put_tys(o, tcx, keep),
                3 => {
                    for a in &tcx.adts {
                        adt_ix.push(o.len() as u32);
                        put_adt(o, a);
                    }
                    adt_ix.push(o.len() as u32);
                }
                4 => {
                    leb::u(o, tcx.adt_regions.len() as u64);
                    for r in &tcx.adt_regions {
                        leb::u(o, r.adt.0 as u64);
                        leb::u(o, r.count as u64);
                        leb::u(o, r.fields.len() as u64);
                        for v in &r.fields {
                            leb::u(o, v.len() as u64);
                            for f in v {
                                u32s(o, f);
                            }
                        }
                        pairs(o, &r.bounds);
                    }
                }
                5 => {
                    for f in tcx.fns.iter() {
                        fn_ix.push(o.len() as u32);
                        put_fn(o, f, split[fn_ix.len() - 1]);
                    }
                    fn_ix.push(o.len() as u32);
                }
                6 => {
                    leb::u(o, tcx.closures.len() as u64);
                    for c in &tcx.closures {
                        debug_assert!(!c.pending, "a closure before its capture analysis in .rmeta");
                        leb::u(o, c.parent.0 as u64);
                        leb::u(o, c.body.0 as u64);
                        o.push(c.kind as u8);
                        leb::u(o, c.upvars.len() as u64);
                        for u in &c.upvars {
                            leb::u(o, u.ty.0 as u64);
                            o.push(u.kind as u8);
                            span(o, u.span);
                        }
                    }
                }
                7 => {
                    leb::u(o, tcx.data.len() as u64);
                    for d in tcx.data.iter() {
                        put_data(o, d);
                    }
                }
                8 => {
                    let l = &tcx.lang;
                    for x in [l.option.map(|a| a.0), l.result.map(|a| a.0), l.main.map(|f| f.0), l.entry.map(|f| f.0), l.boxed.map(|a| a.0), l.vec.map(|a| a.0), l.rc.map(|a| a.0)] {
                        opt(o, x);
                    }
                    leb::u(o, tcx.drop_glue.len() as u64);
                    for &(t, f) in &tcx.drop_glue {
                        leb::u(o, t.0 as u64);
                        leb::u(o, f.0 as u64);
                    }
                    // the fn summary, for a reader that decodes fns on
                    // demand: which are generic, and (symbol hash, fn) by hash
                    let g: Vec<u8> = tcx.fns.iter().map(|f| (f.generics > 0) as u8).collect();
                    leb::bytes(o, &g);
                    let mut h: Vec<(u32, u32)> = tcx.fns.iter().enumerate().map(|(i, f)| (crate::ty::sym_hash(f.symbol.as_bytes()), i as u32)).collect();
                    h.sort_unstable();
                    // fixed width (8 B, little-endian), read from the file
                    // by hash bucket (`FnSum::buckets`), not kept (C5)
                    leb::u(o, h.len() as u64);
                    for (a, b) in h {
                        o.extend_from_slice(&a.to_le_bytes());
                        o.extend_from_slice(&b.to_le_bytes());
                    }
                }
                9 => o.extend_from_slice(sema),
                _ => {
                    let w = |o: &mut Vec<u8>, x: u32| o.extend_from_slice(&x.to_le_bytes());
                    w(o, sy.len() as u32);
                    w(o, prefixes.len() as u32);
                    for &x in str_ix.iter().chain(&pfx_ix) {
                        w(o, x);
                    }
                    let mut h: Vec<(u32, u32)> = (0..sy.len() as u32).map(|i| (crate::syntax::intern::hash(sy.get(Sym::from_index(i))), i)).collect();
                    h.sort_unstable_by_key(|x| x.0 >> 24);
                    let mut b = 0;
                    for top in 0..=256u32 {
                        w(o, b as u32);
                        while b < h.len() && h[b].0 >> 24 == top {
                            b += 1;
                        }
                    }
                    for (x, i) in h {
                        w(o, (x & 0xffff) << 16 | i);
                    }
                }
            }
            *sec = (start as u32, (o.len() - start) as u32);
        }
        // the trailer
        let t = o.len();
        let w = |o: &mut Vec<u8>, x: u32| o.extend_from_slice(&x.to_le_bytes());
        for x in [NSEC as u32, tcx.fns.len() as u32, tcx.adts.len() as u32, bodies.len() as u32] {
            w(o, x);
        }
        for (a, b) in secs {
            w(o, a);
            w(o, b);
        }
        for &x in fn_ix.iter().chain(&adt_ix).chain(&body_ix) {
            w(o, x);
        }
        let tl = o.len() - t;
        w(o, t as u32);
        w(o, tl as u32);
        o.extend_from_slice(FOOT);
        out
    }
}

fn opt(o: &mut Vec<u8>, x: Option<u32>) {
    leb::u(o, x.map_or(0, |x| x as u64 + 1));
}
fn u32s(o: &mut Vec<u8>, xs: &[u32]) {
    leb::u(o, xs.len() as u64);
    for &x in xs {
        leb::u(o, x as u64);
    }
}
fn pairs(o: &mut Vec<u8>, xs: &[(u32, u32)]) {
    leb::u(o, xs.len() as u64);
    for &(a, b) in xs {
        leb::u(o, a as u64);
        leb::u(o, b as u64);
    }
}
fn tys(o: &mut Vec<u8>, ts: &[TyId]) {
    leb::u(o, ts.len() as u64);
    for t in ts {
        leb::u(o, t.0 as u64);
    }
}
fn span(o: &mut Vec<u8>, s: Sp) {
    leb::u(o, s.lo as u64);
    leb::i(o, s.hi as i64 - s.lo as i64);
}

/// The type graph: each entry's tag and components; dead entries (an
/// inference variable, or a component that isn't an earlier live entry)
/// as tag 255.
/// The type entries, in id order; tag 255 for one the reader can't have:
/// a typeck variable in it, or (`keep`) no reader asks for it or for a type
/// it is part of (T1: std's FnDef types, most FnPtrs, ...; −64 KB of each
/// compile's import). Leaves (no components, no heap) are always written.
fn put_tys(o: &mut Vec<u8>, tcx: &Tcx, keep: Option<&[bool]>) {
    let n = tcx.tys.len();
    leb::u(o, n as u64);
    // keep, closed over the components (lower ids: intern pushes a kind
    // after its parts)
    let want: Option<Vec<bool>> = keep.map(|k| {
        let mut w: Vec<bool> = (0..n).map(|i| k.get(i).copied().unwrap_or(true)).collect();
        for i in (0..n).rev() {
            if !w[i] {
                continue;
            }
            let mut mark = |t: &TyId| {
                if let Some(x) = w.get_mut(t.0 as usize) {
                    *x = true;
                }
            };
            match &tcx.tys[i] {
                TyKind::Tuple(ts) | TyKind::Adt(_, ts) | TyKind::FnDef(_, ts) | TyKind::Closure(_, ts) | TyKind::Dyn(_, ts) => ts.iter().for_each(&mut mark),
                TyKind::Ref(_, t) | TyKind::RawPtr(_, t) | TyKind::Array(t, _) | TyKind::Slice(t) => mark(t),
                TyKind::FnPtr(ps, r) => {
                    ps.iter().for_each(&mut mark);
                    mark(r);
                }
                _ => {}
            }
        }
        w
    });
    let mut live = vec![false; n];
    for (i, k) in tcx.tys.iter().enumerate() {
        let leaf = matches!(k, TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Float(_) | TyKind::Str | TyKind::Never | TyKind::Param(_));
        if !leaf && want.as_ref().is_some_and(|w| !w[i]) {
            o.push(255);
            continue;
        }
        let ok = |t: &TyId| (t.0 as usize) < i && live[t.0 as usize];
        let good = match k {
            TyKind::Tuple(ts) => ts.iter().all(ok),
            TyKind::Ref(_, t) | TyKind::RawPtr(_, t) | TyKind::Array(t, _) | TyKind::Slice(t) => ok(t),
            TyKind::Adt(a, ts) => (a.0 as usize) < tcx.adts.len() && ts.iter().all(ok),
            TyKind::FnDef(f, ts) => (f.0 as usize) < tcx.fns.len() && ts.iter().all(ok),
            TyKind::FnPtr(ps, r) => ps.iter().all(ok) && ok(r),
            TyKind::Closure(c, ts) => (c.0 as usize) < tcx.closures.len() && ts.iter().all(ok),
            _ => true,
        };
        live[i] = good;
        if !good {
            o.push(255);
            continue;
        }
        match k {
            TyKind::Bool => o.push(0),
            TyKind::Char => o.push(1),
            TyKind::Int(t) => {
                o.push(2);
                o.push(INTS.iter().position(|x| x == t).unwrap_or(0) as u8);
            }
            TyKind::Float(f) => {
                o.push(3);
                o.push(*f as u8);
            }
            TyKind::Str => o.push(4),
            TyKind::Never => o.push(5),
            TyKind::Tuple(ts) => {
                o.push(6);
                tys(o, ts);
            }
            TyKind::Ref(m, t) | TyKind::RawPtr(m, t) => {
                o.push(if matches!(k, TyKind::Ref(..)) { 7 } else { 8 });
                o.push(*m as u8);
                leb::u(o, t.0 as u64);
            }
            TyKind::Array(t, n) => {
                o.push(9);
                leb::u(o, t.0 as u64);
                leb::u(o, *n as u64);
            }
            TyKind::Slice(t) => {
                o.push(10);
                leb::u(o, t.0 as u64);
            }
            TyKind::Adt(a, ts) => {
                o.push(11);
                leb::u(o, a.0 as u64);
                tys(o, ts);
            }
            TyKind::FnDef(f, ts) => {
                o.push(12);
                leb::u(o, f.0 as u64);
                tys(o, ts);
            }
            TyKind::FnPtr(ps, r) => {
                o.push(13);
                tys(o, ps);
                leb::u(o, r.0 as u64);
            }
            TyKind::Closure(c, ts) => {
                o.push(15);
                leb::u(o, c.0 as u64);
                tys(o, ts);
            }
            TyKind::Param(n) => {
                o.push(14);
                leb::u(o, *n as u64);
            }
            // the trait's id as is: std's traits are imported first (3.4.10)
            TyKind::Dyn(tr, ts) => {
                o.push(16);
                leb::u(o, *tr as u64);
                tys(o, ts);
            }
        }
    }
}

fn put_adt(o: &mut Vec<u8>, a: &AdtDef) {
    leb::u(o, a.name.index() as u64);
    o.push(matches!(a.kind, AdtKind::Enum) as u8 | (a.is_copy as u8) << 1 | (a.has_drop as u8) << 2 | a.repr << 3);
    opt(o, a.drop_fn.map(|f| f.0));
    span(o, a.span);
    leb::u(o, a.file.0 as u64);
    leb::u(o, a.generics as u64);
    leb::u(o, a.variants.len() as u64);
    for v in &a.variants {
        leb::u(o, v.name.index() as u64);
        leb::i(o, v.discr);
        leb::u(o, v.fields.len() as u64);
        for f in &v.fields {
            opt(o, f.name.map(|s| s.index() as u32));
            leb::u(o, f.ty.0 as u64);
        }
    }
}

/// `sym`: the symbol as (prefix number + 1, tail) around the fn's name,
/// or (0, the whole symbol)
fn put_fn(o: &mut Vec<u8>, f: &FnDef, sym: (u32, &[u8])) {
    leb::u(o, f.name.index() as u64);
    leb::u(o, sym.0 as u64);
    leb::bytes(o, sym.1);
    // (a Foreign fn, re-exported, is written as the Local it is to its
    // own library's readers)
    o.push(matches!(f.kind, FnKind::Extern) as u8 | (f.diverges as u8) << 1 | (f.regions.is_some() as u8) << 2 | (f.instance_of.is_some() as u8) << 3);
    tys(o, &f.params);
    leb::u(o, f.ret.0 as u64);
    if let Some(r) = &f.regions {
        leb::u(o, r.count as u64);
        u32s(o, &r.refs);
        pairs(o, &r.bounds);
        u32s(o, &r.elided);
        pairs(o, &r.param_bounds);
        match &r.self_ty {
            None => o.push(0),
            Some((t, slots)) => {
                o.push(1);
                leb::u(o, t.0 as u64);
                u32s(o, slots);
            }
        }
    }
    span(o, f.span);
    leb::u(o, f.file.0 as u64);
    leb::u(o, f.generics as u64);
    leb::u(o, f.copy_params);
    if let Some((g, ts)) = &f.instance_of {
        leb::u(o, g.0 as u64);
        tys(o, ts);
    }
}

fn put_data(o: &mut Vec<u8>, d: &DataDef) {
    match d {
        DataDef::Bytes(b) => {
            o.push(0);
            leb::bytes(o, b);
        }
        DataDef::Loc { file, line, col } => {
            o.push(1);
            for x in [file.0, *line, *col] {
                leb::u(o, x as u64);
            }
        }
        DataDef::Spec { fill, width, precision, flags, align, ty } => {
            o.push(2);
            for x in [*fill, *width, *precision] {
                leb::u(o, x as u64);
            }
            o.extend_from_slice(&[*flags, *align, *ty]);
        }
        DataDef::Extern(s) => {
            o.push(3);
            leb::bytes(o, s.as_bytes());
        }
        DataDef::Static { ty, val } => {
            o.push(4);
            leb::u(o, ty.0 as u64);
            put_data_val(o, val);
        }
        DataDef::Vtable { ty, methods } => {
            o.push(5);
            leb::u(o, ty.0 as u64);
            leb::u(o, methods.len() as u64);
            for m in methods {
                opt(o, m.map(|f| f.0));
            }
        }
    }
}

fn put_data_val(o: &mut Vec<u8>, v: &crate::ty::DataVal) {
    use crate::ty::DataVal;
    match v {
        DataVal::Int(x) => {
            o.push(0);
            leb::u(o, *x);
        }
        DataVal::Float(x) => {
            o.push(1);
            leb::u(o, *x);
        }
        DataVal::Zst => o.push(2),
        DataVal::Str(d) => {
            o.push(3);
            leb::u(o, d.0 as u64);
        }
        DataVal::Ref(d) => {
            o.push(4);
            leb::u(o, d.0 as u64);
        }
        DataVal::Agg(xs) => {
            o.push(5);
            leb::u(o, xs.len() as u64);
            xs.iter().for_each(|x| put_data_val(o, x));
        }
        DataVal::Variant(n, xs) => {
            o.push(6);
            leb::u(o, *n as u64);
            leb::u(o, xs.len() as u64);
            xs.iter().for_each(|x| put_data_val(o, x));
        }
    }
}

// ----------------------------------------------------------------------
// reading

/// Where a reader gets the file's bytes: `pread` from a file on the
/// board, a slice on the host.
pub trait Pread {
    fn len(&mut self) -> R<u64>;
    /// Fill `buf` from offset `off`; a short read is an error.
    fn pread(&mut self, off: u64, buf: &mut [u8]) -> R<()>;
}

/// A reader behind a pointer (std.rmeta's: the file, or its bytes).
impl<P: Pread + ?Sized> Pread for alloc::boxed::Box<P> {
    fn len(&mut self) -> R<u64> {
        (**self).len()
    }
    fn pread(&mut self, off: u64, buf: &mut [u8]) -> R<()> {
        (**self).pread(off, buf)
    }
}

/// A whole file in memory, owned.
pub struct Owned(pub Vec<u8>);

impl Pread for Owned {
    fn len(&mut self) -> R<u64> {
        Ok(self.0.len() as u64)
    }
    fn pread(&mut self, off: u64, buf: &mut [u8]) -> R<()> {
        Bytes(&self.0).pread(off, buf)
    }
}

/// A whole file in memory.
pub struct Bytes<'a>(pub &'a [u8]);

impl Pread for Bytes<'_> {
    fn len(&mut self) -> R<u64> {
        Ok(self.0.len() as u64)
    }
    fn pread(&mut self, off: u64, buf: &mut [u8]) -> R<()> {
        let s = usize::try_from(off).ok().and_then(|o| self.0.get(o..o.checked_add(buf.len())?)).ok_or_else(|| bad(Error::Truncated))?;
        buf.copy_from_slice(s);
        Ok(())
    }
}

/// An open `.rmeta`: its trailer, and the file behind it.
pub struct Rmeta<P: Pread> {
    p: P,
    flags: u32,
    build: u64,
    secs: [(u32, u32); NSEC],
    nfns: u32,
    nadts: u32,
    /// file offsets of the trailer's arrays
    fn_ix: u64,
    adt_ix: u64,
    body_ix: u64,
    /// Host only: the import's Remap records the types read ([`Remap::touched`]).
    #[cfg(not(feature = "board"))]
    pub record: bool,
}

impl<P: Pread> Rmeta<P> {
    /// Read the footer and the trailer's fixed part.
    pub fn open(mut p: P) -> R<Rmeta<P>> {
        let len = p.len()?;
        if len < (HDR + 12) as u64 {
            return Err(bad(Error::NotRmeta));
        }
        let mut m = [0u8; HDR];
        p.pread(0, &mut m)?;
        let mut foot = [0u8; 12];
        p.pread(len - 12, &mut foot)?;
        if m[..8] != MAGIC[..] || &foot[8..] != FOOT {
            return Err(bad(Error::NotRmeta));
        }
        let w4 = |i: usize| u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]]);
        if w4(8) != FORMAT {
            return Err(bad(Error::Format));
        }
        let (flags, build) = (w4(12), w4(16) as u64 | (w4(20) as u64) << 32);
        let t = u32::from_le_bytes([foot[0], foot[1], foot[2], foot[3]]) as u64;
        let tl = u32::from_le_bytes([foot[4], foot[5], foot[6], foot[7]]) as u64;
        if t + tl != len - 12 || tl < 16 + 8 * NSEC as u64 {
            return Err(bad(Error::NotRmeta));
        }
        let mut h = [0u8; 16 + 8 * NSEC];
        p.pread(t, &mut h)?;
        let w = |i: usize| u32::from_le_bytes([h[4 * i], h[4 * i + 1], h[4 * i + 2], h[4 * i + 3]]);
        if w(0) != NSEC as u32 {
            return Err(bad(Error::NotRmeta));
        }
        let (nfns, nadts) = (w(1), w(2));
        let mut secs = [(0, 0); NSEC];
        for (k, s) in secs.iter_mut().enumerate() {
            *s = (w(4 + 2 * k), w(5 + 2 * k));
            if s.0 as u64 + s.1 as u64 > t {
                return Err(bad(Error::NotRmeta));
            }
        }
        let fn_ix = t + h.len() as u64;
        let adt_ix = fn_ix + 4 * (nfns as u64 + 1);
        let body_ix = adt_ix + 4 * (nadts as u64 + 1);
        if body_ix + 4 * (nfns as u64 + 1) != t + tl {
            return Err(bad(Error::NotRmeta));
        }
        Ok(Rmeta {
            p,
            flags,
            build,
            secs,
            nfns,
            nadts,
            fn_ix,
            adt_ix,
            body_ix,
            #[cfg(not(feature = "board"))]
            record: false,
        })
    }

    /// The header's flags ([`STD`]).
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// The build id of the rsc that wrote it.
    pub fn build(&self) -> u64 {
        self.build
    }

    pub fn nfns(&self) -> u32 {
        self.nfns
    }

    fn read(&mut self, off: u64, len: u32) -> R<Vec<u8>> {
        let mut v = vec![0u8; len as usize];
        self.p.pread(off, &mut v)?;
        Ok(v)
    }

    fn word(&mut self, off: u64) -> R<u32> {
        let mut b = [0u8; 4];
        self.p.pread(off, &mut b)?;
        Ok(u32::from_le_bytes(b))
    }

    /// One whole section.
    pub fn section(&mut self, k: Sec) -> R<Vec<u8>> {
        let (o, l) = self.secs[k as usize];
        self.read(o as u64, l)
    }

    /// Section `k`'s length.
    pub fn sec_len(&self, k: Sec) -> u32 {
        self.secs[k as usize].1
    }

    /// `len` bytes at `off` in section `k` (one record of it).
    pub fn read_in(&mut self, k: Sec, off: u32, len: u32) -> R<Vec<u8>> {
        let (o, l) = self.secs[k as usize];
        if off.checked_add(len).is_none_or(|e| e > l) {
            return Err(bad(Error::OutOfRange));
        }
        self.read(o as u64 + off as u64, len)
    }

    /// The str_index section's tables (G262).
    pub fn str_index(&mut self) -> R<StrIndex> {
        let words = |b: Vec<u8>| -> Vec<u32> { b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
        let h = words(self.read_in(Sec::StrIndex, 0, 8)?);
        let (n, g) = (h[0], STR_GROUP as u32);
        let (ns, np) = (n.div_ceil(g) as usize + 1, h[1].div_ceil(g) as usize + 1);
        // (the section's length bounds them all)
        let k = ns as u64 + np as u64 + 257;
        if self.sec_len(Sec::StrIndex) as u64 != 8 + 4 * (k + n as u64) {
            return Err(bad(Error::Corrupt));
        }
        let mut strs = words(self.read_in(Sec::StrIndex, 8, 4 * k as u32)?);
        let mut prefixes = strs.split_off(ns);
        let buckets = prefixes.split_off(np);
        if buckets[256] != n {
            return Err(bad(Error::Corrupt));
        }
        Ok(StrIndex { n, strs, prefixes, buckets, by_hash: 8 + 4 * k as u32 })
    }

    /// The opaque sema section.
    pub fn sema(&mut self) -> R<Vec<u8>> {
        self.section(Sec::Sema)
    }

    /// The record of the writer's fn `i` (decode with [`decode_fn`]).
    pub fn fn_record(&mut self, i: u32) -> R<Vec<u8>> {
        self.record(self.fn_ix, i, self.nfns, Sec::Fns)
    }

    /// The record of the writer's ADT `i` (decode with [`decode_adt`]).
    pub fn adt_record(&mut self, i: u32) -> R<Vec<u8>> {
        self.record(self.adt_ix, i, self.nadts, Sec::Adts)
    }

    fn record(&mut self, ix: u64, i: u32, n: u32, s: Sec) -> R<Vec<u8>> {
        if i >= n {
            return Err(bad(Error::OutOfRange));
        }
        let a = self.word(ix + 4 * i as u64)?;
        let b = self.word(ix + 4 * i as u64 + 4)?;
        let (so, sl) = self.secs[s as usize];
        if a > b || a < so || b > so + sl {
            return Err(bad(Error::NotRmeta));
        }
        self.read(a as u64, b - a)
    }

    /// The blob of the writer's fn `f`, if it has one (two words of the
    /// trailer's body offsets, then the blob).
    pub fn body_blob(&mut self, f: u32) -> R<Option<Vec<u8>>> {
        if f >= self.nfns {
            return Ok(None);
        }
        // both offsets in one read (one pread on the board)
        let mut w = [0u8; 8];
        self.p.pread(self.body_ix + 4 * f as u64, &mut w)?;
        let a = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
        let b = u32::from_le_bytes([w[4], w[5], w[6], w[7]]);
        if a == b {
            return Ok(None);
        }
        if a > b || b > self.secs[0].0 {
            return Err(bad(Error::NotRmeta));
        }
        self.read(a as u64, b - a).map(Some)
    }

    /// Read every table into `tcx` and `sy`: the strings interned, the
    /// files, ADTs, fns and data appended (the library's non-generic Rust
    /// fns as `Foreign`: their code is in its `.a`), the types re-interned, the drop
    /// glue merged and the library's lang ADTs (Option, Result) taken
    /// where `tcx` has none. The `Remap` from the writer's ids to these,
    /// for the blobs.
    pub fn import(&mut self, tcx: &mut Tcx, sy: &mut Interner) -> R<Remap> {
        self.import_with(tcx, sy, Remap::default(), None).map(|x| x.0)
    }

    /// [`import`](Rmeta::import), less the fns: their ids are `0..nfns`
    /// (`tcx` has none yet), to be decoded on demand (`Fns::set_lib`) with
    /// the summary this returns.
    /// The files' line tables stay in the file too, read through `lines`.
    /// So do the strings (item 8, G262: `syms`, the lazy block's symbols,
    /// as `Remap::lazy_syms`) and the fn symbol prefixes (`prefixes`).
    pub fn import_lazy(&mut self, tcx: &mut Tcx, sy: &mut Interner, lines: alloc::rc::Rc<dyn crate::ty::LazyLines>, syms: (u32, u32, Vec<(u32, Sym)>), prefixes: alloc::rc::Rc<dyn super::LazyPrefixes>) -> R<(Remap, FnSum)> {
        if !tcx.fns.is_empty() || !tcx.data.is_empty() {
            return Err(bad(Error::Corrupt));
        }
        let mut m = Remap { lazy_syms: Some(syms), ..Remap::default() };
        m.prefixes.lazy = Some(prefixes);
        self.import_with(tcx, sy, m, Some(lines))
    }

    /// `lazy`: the fns, the files' line tables and the strings are read on
    /// demand (`m` has the strings' and prefixes' sources).
    #[cfg_attr(feature = "board", allow(unused_variables, unused_mut))]
    fn import_with(&mut self, tcx: &mut Tcx, sy: &mut Interner, mut m: Remap, lazy: Option<alloc::rc::Rc<dyn crate::ty::LazyLines>>) -> R<(Remap, FnSum)> {
        // each section is dropped once decoded: the next is read only then
        #[cfg(not(feature = "board"))]
        if lazy.is_none() {
            let s = self.section(Sec::Strings)?;
            let mut r = Rd::new(&s);
            let n = r.count()?;
            m.syms.reserve_exact(n);
            sy.reserve(n, s.len());
            for _ in 0..n {
                m.syms.push(sy.intern(r.bytes()?));
            }
            let n = r.count()?;
            let (ps, pe) = &mut m.prefixes.all;
            pe.reserve_exact(n);
            for i in 0..n {
                // the last one's first `k` bytes (none at a group's
                // start), then the rest
                let k = r.u32()? as usize;
                let a = pe.len().checked_sub(2).map_or(0, |j| pe[j] as usize);
                if i % STR_GROUP == 0 && k != 0 || a + k > ps.len() || !ps.is_char_boundary(a + k) {
                    return Err(bad(Error::Corrupt));
                }
                // SAFETY: bytes `a..a + k` end on a char boundary and start
                // on one (a prefix's start), so they are UTF-8
                unsafe { ps.as_mut_vec() }.extend_from_within(a..a + k);
                ps.push_str(&utf8(r.bytes()?)?);
                pe.push(ps.len() as u32);
            }
            ps.shrink_to_fit();
        }
        // (the board imports std lazily only)
        #[cfg(feature = "board")]
        if lazy.is_none() {
            return Err(bad(Error::Corrupt));
        }
        let s = self.section(Sec::Files)?;
        let mut r = Rd::new(&s);
        let n = r.count()?;
        for _ in 0..n {
            let name = utf8(r.bytes()?)?;
            let off = r.pos as u32;
            let (line_starts, lib) = match &lazy {
                // (the board imports std lazily only)
                #[cfg(not(feature = "board"))]
                None => (line_starts(&mut r)?, None),
                #[cfg(feature = "board")]
                None => return Err(bad(Error::Corrupt)),
                Some(src) => {
                    for _ in 0..r.count()? {
                        r.u32()?;
                    }
                    (Vec::new(), Some(LibLines { src: src.clone(), off, len: r.pos as u32 - off }))
                }
            };
            m.files.push(FileId(tcx.files.len() as u32));
            tcx.files.push(SourceFile { name, line_starts, cont: Vec::new(), lib });
        }
        // ids first: the types name ADTs and fns, and they name types
        let (a0, f0, d0) = (tcx.adts.len() as u32, tcx.fns.len() as u32, tcx.data.len() as u32);
        m.adts = super::Ids { lo: a0, n: self.nadts };
        m.fns = super::Ids { lo: f0, n: self.nfns };
        let cs = self.section(Sec::Closures)?;
        let mut cr = Rd::new(&cs);
        let nc = cr.count()?;
        let c0 = tcx.closures.len() as u32;
        m.closures = super::Ids { lo: c0, n: nc as u32 };
        drop(s);
        let s = self.section(Sec::Tys)?;
        intern_tys(&s, tcx, &mut m)?;
        drop(s);
        // (std's ids are its live entries in order: a bit each, not 4 B)
        if let Some(r) = super::TyRank::of(&m.tys) {
            m.rank = Some(r);
            m.tys = Vec::new();
        }
        #[cfg(not(feature = "board"))]
        if self.record {
            let n = m.rank.as_ref().map_or(m.tys.len(), |r| r.len());
            m.touched = Some(core::cell::RefCell::new(alloc::vec![false; n]));
        }
        let s = self.section(Sec::Adts)?;
        let mut r = Rd::new(&s);
        for _ in 0..self.nadts {
            let a = get_adt(&mut r, &m)?;
            tcx.adts.push(a);
        }
        drop(s);
        let s = self.section(Sec::AdtRegions)?;
        let mut r = Rd::new(&s);
        let n = r.count()?;
        for _ in 0..n {
            let adt = m.adt(r.u32()?)?;
            let count = r.u32()?;
            let nv = r.count()?;
            let mut fields = Vec::with_capacity(nv);
            for _ in 0..nv {
                let nf = r.count()?;
                let mut v = Vec::with_capacity(nf);
                for _ in 0..nf {
                    v.push(get_u32s(&mut r)?);
                }
                fields.push(v);
            }
            let bounds = get_pairs(&mut r)?;
            tcx.adt_regions.push(AdtRegions { adt, count, fields, bounds });
        }
        drop(s);
        #[cfg(not(feature = "board"))]
        if lazy.is_none() {
            let s = self.section(Sec::Fns)?;
            let mut r = Rd::new(&s);
            for _ in 0..self.nfns {
                let f = get_fn(&mut r, &m)?;
                tcx.fns.push(f);
            }
        }
        for _ in 0..nc {
            let parent = m.func(cr.u32()?)?;
            let body = m.func(cr.u32()?)?;
            let kind = match cr.byte()? {
                0 => ClosureKind::Fn,
                1 => ClosureKind::FnMut,
                2 => ClosureKind::FnOnce,
                _ => return Err(bad(Error::Corrupt)),
            };
            let n = cr.count()?;
            let mut upvars = Vec::with_capacity(n);
            for _ in 0..n {
                let ty = m.ty(cr.u32()?)?;
                let kind = match cr.byte()? {
                    0 => CaptureKind::ByValue,
                    1 => CaptureKind::Shared,
                    2 => CaptureKind::Mut,
                    3 => CaptureKind::Unique,
                    _ => return Err(bad(Error::Corrupt)),
                };
                upvars.push(Upvar { ty, kind, span: get_span(&mut cr)? });
            }
            tcx.closures.push(ClosureDef { parent, body, kind, upvars, pending: false });
        }
        drop(cs);
        let s = self.section(Sec::Data)?;
        let mut r = Rd::new(&s);
        let n = r.count()?;
        // the whole table's ids first: a static's value may refer to a
        // later data item
        m.data = super::Ids { lo: d0, n: n as u32 };
        // lazy: each item is checked here, kept for `data_at` (an offset
        // per DATA_GROUP items, then the end)
        let mut data = Vec::new();
        for i in 0..n {
            if i % DATA_GROUP == 0 {
                data.push(r.pos as u32);
            }
            let _d = get_data(&mut r, &m)?;
            #[cfg(not(feature = "board"))]
            if lazy.is_none() {
                tcx.data.push(_d);
            }
        }
        data.push(r.pos as u32);
        drop(s);
        let s = self.section(Sec::Lang)?;
        let mut r = Rd::new(&s);
        let mut l = [None; 7];
        for x in &mut l {
            *x = get_opt(&mut r)?;
        }
        if tcx.lang.option.is_none() {
            tcx.lang.option = l[0].map(|a| m.adt(a)).transpose()?;
        }
        if tcx.lang.result.is_none() {
            tcx.lang.result = l[1].map(|a| m.adt(a)).transpose()?;
        }
        if tcx.lang.boxed.is_none() {
            tcx.lang.boxed = l[4].map(|a| m.adt(a)).transpose()?;
        }
        if tcx.lang.vec.is_none() {
            tcx.lang.vec = l[5].map(|a| m.adt(a)).transpose()?;
        }
        if tcx.lang.rc.is_none() {
            tcx.lang.rc = l[6].map(|a| m.adt(a)).transpose()?;
        }
        let n = r.count()?;
        for _ in 0..n {
            let t = m.ty(r.u32()?)?;
            let f = m.func(r.u32()?)?;
            // in order (a type with glue here already keeps it)
            if let Err(k) = tcx.drop_glue.binary_search_by_key(&t, |g| g.0) {
                tcx.drop_glue.insert(k, (t, f));
            }
        }
        let g = r.bytes()?;
        let n = r.u32()? as usize;
        let by_hash = r.pos as u32;
        let ps = s.get(r.pos..r.pos + n * 8).ok_or_else(|| bad(Error::Truncated))?;
        if g.len() != self.nfns as usize || n != g.len() {
            return Err(bad(Error::Corrupt));
        }
        // the pairs by their hash's top byte: bucket b is [buckets[b],
        // buckets[b + 1]); sorted, or the file is bad
        let mut buckets = alloc::vec![0u32; 257];
        let mut prev = 0u32;
        for p in ps.chunks_exact(8) {
            let h = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            if h < prev {
                return Err(bad(Error::Corrupt));
            }
            prev = h;
            buckets[(h >> 24) as usize + 1] += 1;
        }
        for b in 1..257 {
            buckets[b] += buckets[b - 1];
        }
        let mut generic = alloc::vec![0u32; g.len().div_ceil(32)];
        for (i, &x) in g.iter().enumerate() {
            generic[i / 32] |= ((x != 0) as u32) << (i % 32);
        }
        Ok((m, FnSum { generic, by_hash, buckets, data }))
    }
}

/// What a reader that decodes fns on demand needs of all of them.
#[derive(Debug, Default)]
pub struct FnSum {
    /// Per fn, a bit: generic
    pub generic: Vec<u32>,
    /// (symbol hash, fn), sorted
    /// Where the (symbol hash, fn) pairs start in the lang section: 8 B
    /// each, sorted (read on demand)
    pub by_hash: u32,
    /// The pairs by the hash's top byte: bucket b is pairs
    /// `buckets[b]..buckets[b + 1]`
    pub buckets: Vec<u32>,
    /// The data section's offset of every [`DATA_GROUP`]th item, then its
    /// end (read a group with [`data_at`])
    pub data: Vec<u32>,
}

/// Data items per offset in [`FnSum::data`].
pub const DATA_GROUP: usize = 16;

/// Item `k` of a data group's bytes.
pub fn data_at(b: &[u8], k: usize, m: &Remap) -> R<DataDef> {
    let mut r = Rd::new(b);
    for _ in 0..k {
        get_data(&mut r, m)?;
    }
    get_data(&mut r, m)
}

/// A file's line starts, from their count and deltas.
#[cfg(not(feature = "board"))]
fn line_starts(r: &mut Rd) -> R<Vec<u32>> {
    let k = r.count()?;
    let mut v = Vec::with_capacity(k);
    let mut at = 0u32;
    for _ in 0..k {
        at = at.checked_add(r.u32()?).ok_or_else(|| bad(Error::Corrupt))?;
        v.push(at);
    }
    Ok(v)
}

fn utf8(b: &[u8]) -> R<String> {
    core::str::from_utf8(b).map(String::from).map_err(|_| bad(Error::Corrupt))
}
fn get_opt(r: &mut Rd) -> R<Option<u32>> {
    let x = r.u32()?;
    Ok(x.checked_sub(1))
}
fn get_u32s(r: &mut Rd) -> R<Vec<u32>> {
    let n = r.count()?;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(r.u32()?);
    }
    Ok(v)
}
fn get_pairs(r: &mut Rd) -> R<Vec<(u32, u32)>> {
    let n = r.count()?;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let a = r.u32()?;
        v.push((a, r.u32()?));
    }
    Ok(v)
}
fn get_tys(r: &mut Rd, m: &Remap) -> R<Vec<TyId>> {
    let n = r.count()?;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(m.ty(r.u32()?)?);
    }
    Ok(v)
}
fn get_span(r: &mut Rd) -> R<Sp> {
    let lo = r.u32()?;
    let hi = lo as i64 + r.i()?;
    let hi = u32::try_from(hi).map_err(|_| bad(Error::Corrupt))?;
    Ok(Sp { lo, hi })
}

/// Re-intern the type graph into `tcx`, filling `m.tys`. ADT and fn ids
/// map through `m` already.
fn intern_tys(s: &[u8], tcx: &mut Tcx, m: &mut Remap) -> R<()> {
    let mut r = Rd::new(s);
    let n = r.count()?;
    m.tys.reserve_exact(n);
    for i in 0..n {
        let tag = r.byte()?;
        // a component: an earlier live entry
        let t = |r: &mut Rd, m: &Remap| -> R<Option<TyId>> {
            let x = r.u32()? as usize;
            Ok(if x < i { Some(m.tys[x]).filter(|&t| t != DEAD_TY) } else { None })
        };
        let ts = |r: &mut Rd, m: &Remap| -> R<Option<Vec<TyId>>> {
            let k = r.count()?;
            let mut v = Vec::with_capacity(k);
            let mut ok = true;
            for _ in 0..k {
                match t(r, m)? {
                    Some(x) => v.push(x),
                    None => ok = false,
                }
            }
            Ok(ok.then_some(v))
        };
        let k = match tag {
            0 => Some(TyKind::Bool),
            1 => Some(TyKind::Char),
            2 => Some(TyKind::Int(*INTS.get(r.byte()? as usize).ok_or_else(|| bad(Error::Corrupt))?)),
            3 => Some(TyKind::Float(if r.byte()? == 0 { FloatTy::F32 } else { FloatTy::F64 })),
            4 => Some(TyKind::Str),
            5 => Some(TyKind::Never),
            6 => ts(&mut r, m)?.map(TyKind::Tuple),
            7 | 8 => {
                let mu = if r.byte()? == 0 { Mutbl::Not } else { Mutbl::Mut };
                t(&mut r, m)?.map(|x| if tag == 7 { TyKind::Ref(mu, x) } else { TyKind::RawPtr(mu, x) })
            }
            9 => {
                let x = t(&mut r, m)?;
                let len = r.u32()?;
                x.map(|x| TyKind::Array(x, len))
            }
            10 => t(&mut r, m)?.map(TyKind::Slice),
            11 => {
                let a = m.adt(r.u32()?)?;
                ts(&mut r, m)?.map(|v| TyKind::Adt(a, v))
            }
            12 => {
                let f = m.func(r.u32()?)?;
                ts(&mut r, m)?.map(|v| TyKind::FnDef(f, v))
            }
            13 => {
                let ps = ts(&mut r, m)?;
                let ret = t(&mut r, m)?;
                ps.zip(ret).map(|(p, x)| TyKind::FnPtr(p, x))
            }
            14 => Some(TyKind::Param(r.u32()?)),
            15 => {
                let c = m.closure(r.u32()?)?;
                ts(&mut r, m)?.map(|v| TyKind::Closure(c, v))
            }
            16 => {
                let tr = r.u32()?;
                ts(&mut r, m)?.map(|v| TyKind::Dyn(tr, v))
            }
            255 => None,
            _ => return Err(bad(Error::Corrupt)),
        };
        m.tys.push(match k {
            Some(k) => tcx.intern(k),
            None => DEAD_TY,
        });
    }
    Ok(())
}

/// One ADT record, its ids through `m`.
pub fn decode_adt(rec: &[u8], m: &Remap) -> R<AdtDef> {
    get_adt(&mut Rd::new(rec), m)
}

fn get_adt(r: &mut Rd, m: &Remap) -> R<AdtDef> {
    let name = m.sym(r.u32()?)?;
    let fl = r.byte()?;
    let drop_fn = get_opt(r)?.map(|f| m.func(f)).transpose()?;
    let span = get_span(r)?;
    let file = m.file(r.u32()?)?;
    let generics = r.u32()?;
    let nv = r.count()?;
    let mut variants = Vec::with_capacity(nv);
    for _ in 0..nv {
        let vname = m.sym(r.u32()?)?;
        let discr = r.i()?;
        let nf = r.count()?;
        let mut fields = Vec::with_capacity(nf);
        for _ in 0..nf {
            let fname = get_opt(r)?.map(|s| m.sym(s)).transpose()?;
            fields.push(FieldDef { name: fname, ty: m.ty(r.u32()?)? });
        }
        variants.push(VariantDef { name: vname, fields, discr });
    }
    let kind = if fl & 1 != 0 { AdtKind::Enum } else { AdtKind::Struct };
    Ok(AdtDef { name, kind, variants, is_copy: fl & 2 != 0, has_drop: fl & 4 != 0, drop_fn, span, file, generics, repr: fl >> 3 })
}

/// One fn record, its ids through `m`, as [`Rmeta::import`] makes it.
/// `sy`: the interner [`Rmeta::import`] read the strings into.
pub fn decode_fn(rec: &[u8], m: &Remap) -> R<FnDef> {
    get_fn(&mut Rd::new(rec), m)
}

fn get_fn(r: &mut Rd, m: &Remap) -> R<FnDef> {
    let name = m.sym(r.u32()?)?;
    let k = r.u32()?;
    let mut symbol = String::new();
    if k > 0 {
        m.prefix_to(k, &mut symbol)?;
    }
    symbol.push_str(&utf8(r.bytes()?)?);
    let fl = r.byte()?;
    let params = get_tys(r, m)?;
    let ret = m.ty(r.u32()?)?;
    let regions = if fl & 4 != 0 {
        let count = r.u32()?;
        let refs = get_u32s(r)?;
        let bounds = get_pairs(r)?;
        let elided = get_u32s(r)?;
        let param_bounds = get_pairs(r)?;
        let self_ty = match r.byte()? {
            0 => None,
            1 => {
                let t = m.ty(r.u32()?)?;
                Some((t, get_u32s(r)?))
            }
            _ => return Err(bad(Error::Corrupt)),
        };
        Some(SigRegions { count, refs, bounds, elided, param_bounds, self_ty })
    } else {
        None
    };
    let span = get_span(r)?;
    let file = m.file(r.u32()?)?;
    let generics = r.u32()?;
    let copy_params = r.u()?;
    let instance_of = if fl & 8 != 0 {
        let g = m.func(r.u32()?)?;
        Some((g, get_tys(r, m)?))
    } else {
        None
    };
    // the library's own code is in its .a: a non-generic Rust fn there
    // is Foreign here; a generic one stays Local, instantiated from its blob
    let kind = if fl & 1 != 0 {
        FnKind::Extern
    } else if generics == 0 {
        FnKind::Foreign
    } else {
        FnKind::Local
    };
    Ok(FnDef { name, symbol, kind, params, ret, diverges: fl & 2 != 0, regions, span, file, generics, copy_params, instance_of })
}

fn get_data(r: &mut Rd, m: &Remap) -> R<DataDef> {
    Ok(match r.byte()? {
        0 => DataDef::Bytes(r.bytes()?.to_vec()),
        1 => {
            let file = m.file(r.u32()?)?;
            let line = r.u32()?;
            DataDef::Loc { file, line, col: r.u32()? }
        }
        2 => {
            let (fill, width, precision) = (r.u32()?, r.u32()?, r.u32()?);
            let (flags, align, ty) = (r.byte()?, r.byte()?, r.byte()?);
            DataDef::Spec { fill, width, precision, flags, align, ty }
        }
        3 => DataDef::Extern(utf8(r.bytes()?)?),
        4 => {
            let ty = m.ty(r.u32()?)?;
            DataDef::Static { ty, val: get_data_val(r, m)? }
        }
        5 => {
            let ty = m.ty(r.u32()?)?;
            let n = r.count()?;
            let mut methods = Vec::with_capacity(n);
            for _ in 0..n {
                methods.push(get_opt(r)?.map(|f| m.func(f)).transpose()?);
            }
            DataDef::Vtable { ty, methods }
        }
        _ => return Err(bad(Error::Corrupt)),
    })
}

fn get_data_val(r: &mut Rd, m: &Remap) -> R<crate::ty::DataVal> {
    use crate::ty::DataVal;
    let tag = r.byte()?;
    Ok(match tag {
        0 => DataVal::Int(r.u()?),
        1 => DataVal::Float(r.u()?),
        2 => DataVal::Zst,
        3 => DataVal::Str(m.data(r.u32()?)?),
        4 => DataVal::Ref(m.data(r.u32()?)?),
        5 | 6 => {
            let n = if tag == 6 { Some(r.u32()?) } else { None };
            let k = r.count()?;
            let mut xs = Vec::with_capacity(k);
            for _ in 0..k {
                xs.push(get_data_val(r, m)?);
            }
            match n {
                Some(n) => DataVal::Variant(n, xs),
                None => DataVal::Agg(xs),
            }
        }
        _ => return Err(bad(Error::Corrupt)),
    })
}
