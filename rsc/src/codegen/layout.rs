//! Type layout: size, alignment and field offsets of every `TyKind`
//! (plan 3.3 item 1). Owner: workstream F (IR to object).
//!
//! - Scalars have their natural size and alignment; `usize`/`isize`,
//!   references, raw pointers and fn pointers are 4 bytes. `i64`, `u64`
//!   and `f64` are 8-aligned, as AAPCS has them. `char` is 4 bytes, `bool`
//!   one byte holding 0 or 1.
//! - `&str`, `&[T]` (and the raw pointer forms) are `(ptr, len)`: 8 bytes,
//!   4-aligned, the pointer first.
//! - Structs and tuples keep declaration order, each field at the next
//!   multiple of its alignment; the size rounds up to the alignment.
//!   Rust doesn't specify layout and the tests don't print `size_of`, so
//!   no reordering yet.
//! - An enum with two or more variants is a tag plus a union of its
//!   variants' fields. The tag holds the variant's discriminant (its
//!   `VariantDef::discr` truncated to the tag) and is the smallest of
//!   u8/u16/u32 (or i8/i16/i32 when a discriminant is negative) that
//!   holds every discriminant, at offset 0; each variant lays out its
//!   fields after it. An enum with one variant is that variant's fields
//!   and no tag; one with none is zero-sized.
//! - Niches (G57, plan 3.10): a type's niche is one scalar's invalid
//!   values: 0 for a reference, fn pointer, the data word of a fat
//!   pointer and field 0 of std's Box, Vec and Rc (`ty::Lang`); 2..=255
//!   for bool; 0x110000.. for char; n.. for the tag of an enum whose
//!   discriminants are 0..n-1; what's left of the one an enum is laid out
//!   in. A struct, tuple, environment or non-empty array has its fields'
//!   largest. An enum with discriminants 0..n-1, one variant with
//!   non-zero-sized fields (the dataful one) and the others' indices
//!   `first..=last` fitting in that variant's niche is that variant's
//!   layout, no tag: variant v is `start + (v - first)` in the niche.
//! - Zero-sized types (`()`, unit structs, fn items, `!`, `[T; 0]`) have
//!   size 0 and alignment 1; frames give them no slot and copies of them
//!   emit nothing.

use alloc::vec::Vec;

use crate::ty::{AdtKind, FloatTy, IntTy, TyId, TyKind, Tcx};

/// How a value is moved through registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Nothing to move.
    Zst,
    /// An integer-like scalar of 1, 2, 4 or 8 bytes. `signed` picks the
    /// sign-extending loads and the signed compares; floats are `Int`s
    /// for moving (soft-float) and keep their kind in `Layout::float`.
    Int { size: u8, signed: bool },
    /// A fat pointer: (ptr, len).
    Pair,
    /// Anything else: kept in memory, copied as bytes.
    Mem,
    /// `str`, `[T]`: no value of its own (behind a pointer only).
    Unsized,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub size: u32,
    pub align: u32,
    pub class: Class,
    pub float: Option<FloatTy>,
    /// Struct and tuple field offsets; enum: offsets per variant.
    pub fields: Vec<u32>,
    pub variants: Vec<Vec<u32>>,
    /// The enum's tag (at offset 0): its size (1, 2, 4) and signedness;
    /// `None` without a tag.
    pub tag: Option<(u8, bool)>,
    /// Arrays and slices: the element type and size.
    pub elem: Option<(TyId, u32)>,
    /// The type's largest niche (for an enum around it).
    pub niche: Option<Niche>,
    /// An enum laid out in its dataful variant's niche (no tag).
    pub enc: Option<NicheEnc>,
}

/// A scalar's invalid values: `count` of them from `start`, unsigned, in
/// the `size` bytes at `off` (they never wrap past the size).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Niche {
    pub off: u32,
    pub size: u8,
    pub start: u32,
    pub count: u32,
}

/// An enum in a niche: variants `first..first + at.count` (but `dataful`)
/// are stored as `at.start + (v - first)`; any other value is `dataful`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NicheEnc {
    pub at: Niche,
    pub first: u32,
    pub dataful: u32,
}

impl NicheEnc {
    /// What variant `v` stores in the niche; None for the dataful one.
    pub fn val(&self, v: u32) -> Option<u32> {
        (v != self.dataful).then(|| self.at.start.wrapping_add(v.wrapping_sub(self.first)))
    }
}

const PTR_NICHE: Niche = Niche { off: 0, size: 4, start: 0, count: 1 };



impl Layout {
    fn scalar(size: u32, signed: bool) -> Layout {
        Layout {
            size,
            align: size,
            class: Class::Int { size: size as u8, signed },
            float: None,
            fields: Vec::new(),
            variants: Vec::new(),
            tag: None,
            elem: None,
            niche: None,
            enc: None,
        }
    }
    fn zst() -> Layout {
        Layout { size: 0, align: 1, class: Class::Zst, ..Layout::scalar(0, false) }
    }
    pub fn is_zst(&self) -> bool {
        self.size == 0 && self.class != Class::Unsized
    }
    /// Words this value takes in registers or on the stack.
    pub fn words(&self) -> u32 {
        (self.size + 3) / 4
    }
}

pub fn align_up(v: u32, a: u32) -> u32 {
    (v + a - 1) & !(a - 1)
}

/// The smallest tag for `discrs`: (size, signed).
pub fn tag_for(discrs: impl Iterator<Item = i64>) -> (u8, bool) {
    let (mut lo, mut hi) = (0i64, 0i64);
    for d in discrs {
        lo = lo.min(d);
        hi = hi.max(d);
    }
    if lo >= 0 {
        if hi <= 0xff {
            (1, false)
        } else if hi <= 0xffff {
            (2, false)
        } else {
            (4, false)
        }
    } else if lo >= -0x80 && hi <= 0x7f {
        (1, true)
    } else if lo >= -0x8000 && hi <= 0x7fff {
        (2, true)
    } else {
        (4, true)
    }
}

/// Layouts by type id, computed on first use: a compile lays out a few
/// hundred of the many types (std's included), so a map from the TyId to
/// the layout's index in `ls`, not a table spanning every TyId.
#[derive(Default)]
pub struct Layouts {
    ids: crate::util::IdMap,
    ls: Vec<Layout>,
}

impl Layouts {
    pub fn new() -> Layouts {
        Layouts::default()
    }

    pub fn of(&mut self, tcx: &mut Tcx, t: TyId) -> &Layout {
        let i = match self.ids.get(t.0) {
            Some(i) => i,
            None => {
                let l = self.compute(tcx, t);
                // (compute may have laid out t itself on the way: a cycle
                // through a pointer)
                if let Some(i) = self.ids.get(t.0) {
                    i
                } else {
                    self.ls.push(l);
                    self.ids.insert(t.0, self.ls.len() as u32 - 1);
                    self.ls.len() as u32 - 1
                }
            }
        };
        &self.ls[i as usize]
    }

    /// Size and alignment only (cheap to copy out).
    pub fn sa(&mut self, tcx: &mut Tcx, t: TyId) -> (u32, u32) {
        let l = self.of(tcx, t);
        (l.size, l.align)
    }

    fn compute(&mut self, tcx: &mut Tcx, t: TyId) -> Layout {
        match tcx.kind(t).clone() {
            TyKind::Bool => Layout { niche: Some(Niche { off: 0, size: 1, start: 2, count: 254 }), ..Layout::scalar(1, false) },
            TyKind::Char => Layout { niche: Some(Niche { off: 0, size: 4, start: 0x11_0000, count: 0xffef_0000 }), ..Layout::scalar(4, false) },
            TyKind::Int(it) => Layout::scalar(it.size(), it.signed()),
            TyKind::Float(f) => {
                let mut l = Layout::scalar(if f == FloatTy::F32 { 4 } else { 8 }, false);
                l.float = Some(f);
                l
            }
            TyKind::Str => {
                let u8t = tcx.intern(TyKind::Int(IntTy::U8));
                Layout { class: Class::Unsized, elem: Some((u8t, 1)), ..Layout::zst() }
            }
            TyKind::Slice(e) => {
                let (es, ea) = self.sa(tcx, e);
                Layout { align: ea, class: Class::Unsized, elem: Some((e, es)), ..Layout::zst() }
            }
            TyKind::Dyn(..) => Layout { class: Class::Unsized, ..Layout::zst() },
            // a Param never reaches a concrete body before M5
            TyKind::Never | TyKind::FnDef(..) | TyKind::Param(_) => Layout::zst(),
            TyKind::Ref(_, p) | TyKind::RawPtr(_, p) => {
                let mut l = if tcx.unsized_tail(p).is_some() {
                    Layout { size: 8, align: 4, class: Class::Pair, ..Layout::zst() }
                } else {
                    Layout::scalar(4, false)
                };
                if let TyKind::Ref(..) = tcx.kind(t) {
                    l.niche = Some(PTR_NICHE);
                }
                l
            }
            TyKind::FnPtr(..) => Layout { niche: Some(PTR_NICHE), ..Layout::scalar(4, false) },
            TyKind::Array(e, n) => {
                let el = self.of(tcx, e);
                let (es, ea, en) = (el.size, el.align, el.niche);
                let size = es * n;
                let class = if size == 0 { Class::Zst } else { Class::Mem };
                Layout { size, align: ea, class, elem: Some((e, es)), niche: en.filter(|_| n > 0), ..Layout::zst() }
            }
            TyKind::Tuple(fs) => self.record(tcx, &fs),
            // The environment: a tuple of the upvars (a capture-free
            // closure is a ZST).
            TyKind::Closure(c, args) => {
                let fs = tcx.upvar_tys(c, &args);
                self.record(tcx, &fs)
            }
            TyKind::Adt(a, args) => {
                let def = tcx.adt(a);
                let (kind, nv) = (def.kind, def.variants.len());
                let vfields: Vec<Vec<TyId>> = (0..nv as u32)
                    .map(|v| {
                        let nf = tcx.adt(a).variants[v as usize].fields.len() as u32;
                        (0..nf).map(|f| tcx.field_ty(a, &args, v, f)).collect()
                    })
                    .collect();
                // G176: a union's fields all at 0, its size the largest
                if kind == AdtKind::Union {
                    let mut l = self.record(tcx, &vfields[0]);
                    let mut size = 0;
                    for (k, &f) in vfields[0].iter().enumerate() {
                        size = size.max(self.of(tcx, f).size);
                        l.fields[k] = 0;
                    }
                    l.size = align_up(size, l.align);
                    l.niche = None;
                    return l;
                }
                // (G235: a repr'd enum always has its tag)
                let repr = tcx.adt(a).repr;
                if kind == AdtKind::Struct || nv == 1 && repr == 0 {
                    let fs = vfields.into_iter().next().unwrap_or_default();
                    let mut l = self.record(tcx, &fs);
                    if kind == AdtKind::Enum {
                        l.variants.push(l.fields.clone());
                    }
                    // std's Box, Vec and Rc: field 0 is never null
                    let lang = &tcx.lang;
                    if [lang.boxed, lang.vec, lang.rc].contains(&Some(a)) {
                        l.niche = Some(Niche { off: l.fields[0], ..PTR_NICHE });
                    }
                    return l;
                }
                if nv == 0 {
                    return Layout::zst();
                }
                // implicit discriminants (0..nv) and one variant with data
                let implicit = tcx.adt(a).variants.iter().enumerate().all(|(i, v)| v.discr == i as i64);
                if implicit && nv <= 256 && repr == 0 {
                    let mut recs = Vec::with_capacity(nv);
                    for fs in &vfields {
                        recs.push(self.record(tcx, fs));
                    }
                    let (mut d, mut k) = (0, 0);
                    for (v, r) in recs.iter().enumerate() {
                        if r.size != 0 {
                            (d, k) = (v, k + 1);
                        }
                    }
                    if k == 1 {
                        let first = (d == 0) as u32;
                        let last = nv as u32 - 1 - (d == nv - 1) as u32;
                        let n = last - first + 1;
                        let (size, align) = (recs[d].size, recs[d].align);
                        if let Some(at) = recs[d].niche.filter(|x| x.count >= n) {
                            let rest = (at.count > n).then_some(Niche { start: at.start + n, count: at.count - n, ..at });
                            let enc = NicheEnc { at: Niche { count: n, ..at }, first, dataful: d as u32 };
                            let mut variants = Vec::with_capacity(nv);
                            for l in recs {
                                variants.push(l.fields);
                            }
                            return Layout { size, align, class: Class::Mem, variants, niche: rest, enc: Some(enc), ..Layout::zst() };
                        }
                    }
                }
                let (mut ts, tsigned) = tag_for(tcx.adt(a).variants.iter().map(|v| v.discr));
                if repr != 0 {
                    ts = repr;
                }
                let mut align = ts as u32;
                let mut size = ts as u32;
                let mut variants = Vec::new();
                for fs in vfields {
                    let mut off = ts as u32;
                    let mut offs = Vec::new();
                    for f in fs {
                        let (fsz, fa) = self.sa(tcx, f);
                        off = align_up(off, fa);
                        offs.push(off);
                        off += fsz;
                        align = align.max(fa);
                    }
                    size = size.max(off);
                    variants.push(offs);
                }
                let size = align_up(size, align);
                // the tag's unused values: those past the highest
                // discriminant (as tag bits), not wrapping past the top
                let top = (u32::MAX >> (32 - 8 * ts as u32)) as u64 + 1;
                let (lo, hi) = tcx.adt(a).variants.iter().fold((i64::MAX, i64::MIN), |(l, h), v| (l.min(v.discr), h.max(v.discr)));
                let start = (hi + 1) as u64 & (top - 1);
                let count = (top - (hi - lo + 1) as u64).min(top - start);
                let niche = (count > 0).then_some(Niche { off: 0, size: ts, start: start as u32, count: count as u32 });
                Layout { size, align, class: Class::Mem, tag: Some((ts, tsigned)), variants, niche, ..Layout::zst() }
            }
        }
    }

    fn record(&mut self, tcx: &mut Tcx, fs: &[TyId]) -> Layout {
        let mut off = 0;
        let mut align = 1;
        let mut fields = Vec::new();
        let mut niche: Option<Niche> = None;
        let mut tail = None;
        for &f in fs {
            let l = self.of(tcx, f);
            let (fsz, fa, fnc) = (l.size, l.align, l.niche);
            // G234: a struct ending in an unsized field is unsized itself
            if l.class == Class::Unsized {
                tail = Some(l.elem);
            }
            off = align_up(off, fa);
            fields.push(off);
            // the largest (the first on a tie)
            if let Some(x) = fnc.filter(|x| niche.is_none_or(|n| x.count > n.count)) {
                niche = Some(Niche { off: x.off + off, ..x });
            }
            off += fsz;
            align = align.max(fa);
        }
        if let Some(elem) = tail {
            // (size: the sized prefix, the tail's offset)
            return Layout { size: off, align, class: Class::Unsized, fields, elem, ..Layout::zst() };
        }
        let size = align_up(off, align);
        let class = if size == 0 { Class::Zst } else { Class::Mem };
        Layout { size, align, class, fields, niche, ..Layout::zst() }
    }
}

/// The int type of a scalar type, if it is one (bool, char and pointers
/// count as unsigned).
pub fn int_of(tcx: &Tcx, t: TyId) -> Option<IntTy> {
    match tcx.kind(t) {
        TyKind::Int(i) => Some(*i),
        TyKind::Bool => Some(IntTy::U8),
        TyKind::Char => Some(IntTy::U32),
        TyKind::Ref(..) | TyKind::RawPtr(..) | TyKind::FnPtr(..) => Some(IntTy::Usize),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag::FileId;
    use crate::syntax::ast::Sp;
    use crate::ty::{AdtDef, AdtId, FieldDef, Mutbl, VariantDef};

    fn adt(tcx: &mut Tcx, kind: AdtKind, vs: Vec<(i64, Vec<TyId>)>) -> TyId {
        let name = crate::syntax::intern::Interner::new().intern(b"T");
        let variants = vs
            .into_iter()
            .map(|(d, fs)| VariantDef {
                name,
                fields: fs.into_iter().map(|ty| FieldDef { name: None, ty }).collect(),
                discr: d,
            })
            .collect();
        tcx.adts.push(AdtDef { name, kind, variants, is_copy: true, has_drop: false, drop_fn: None, span: Sp::default(), file: FileId(0), generics: 0, repr: 0 });
        tcx.intern(TyKind::Adt(AdtId(tcx.adts.len() as u32 - 1), Vec::new()))
    }

    #[test]
    fn layouts() {
        let mut tcx = Tcx::new();
        let u8t = tcx.intern(TyKind::Int(IntTy::U8));
        let i32t = tcx.intern(TyKind::Int(IntTy::I32));
        let u64t = tcx.intern(TyKind::Int(IntTy::U64));
        let s = tcx.intern(TyKind::Str);
        let rs = tcx.intern(TyKind::Ref(Mutbl::Not, s));
        let unit = tcx.unit();
        let tup = tcx.intern(TyKind::Tuple(alloc::vec![u8t, i32t, u8t]));
        let arr = tcx.intern(TyKind::Array(i32t, 3));
        let st = adt(&mut tcx, AdtKind::Struct, alloc::vec![(0, alloc::vec![u8t, u64t])]);
        let opt = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![]), (1, alloc::vec![i32t])]);
        let neg = adt(&mut tcx, AdtKind::Enum, alloc::vec![(-1, alloc::vec![]), (300, alloc::vec![])]);
        let one = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![u8t])]);
        let mut l = Layouts::new();
        let tcx = &mut tcx;
        assert_eq!(l.sa(tcx, u8t), (1, 1));
        assert_eq!(l.sa(tcx, u64t), (8, 8));
        assert_eq!(l.of(tcx, rs).class, Class::Pair);
        assert_eq!(l.sa(tcx, rs), (8, 4));
        assert!(l.of(tcx, unit).is_zst());
        assert_eq!(l.of(tcx, tup).fields, [0, 4, 8]);
        assert_eq!(l.sa(tcx, tup), (12, 4));
        assert_eq!(l.sa(tcx, arr), (12, 4));
        assert_eq!(l.of(tcx, st).fields, [0, 8]);
        assert_eq!(l.sa(tcx, st), (16, 8));
        let o = l.of(tcx, opt);
        assert_eq!((o.size, o.align, o.tag), (8, 4, Some((1, false))));
        assert_eq!(o.variants, [alloc::vec![], alloc::vec![4]]);
        assert_eq!(l.of(tcx, neg).tag, Some((2, true)));
        assert_eq!(l.of(tcx, one).tag, None);
        assert_eq!(l.sa(tcx, one), (1, 1));
        assert_eq!(tag_for([0, 256].into_iter()), (2, false));
        assert_eq!(tag_for([-129, 0].into_iter()), (2, true));
    }

    /// G57: an enum whose one dataful variant has a niche is that
    /// variant's layout, the others stored in the niche.
    #[test]
    fn niche_layouts() {
        let mut tcx = Tcx::new();
        let u32t = tcx.intern(TyKind::Int(IntTy::U32));
        let bt = tcx.intern(TyKind::Bool);
        let r = tcx.intern(TyKind::Ref(Mutbl::Not, u32t));
        let raw = tcx.intern(TyKind::RawPtr(Mutbl::Not, u32t));
        let pair = tcx.intern(TyKind::Tuple(alloc::vec![u32t, r]));
        let opt_r = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![]), (1, alloc::vec![pair])]);
        let opt_raw = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![]), (1, alloc::vec![raw])]);
        let three = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![bt]), (1, alloc::vec![]), (2, alloc::vec![])]);
        let opt3 = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![]), (1, alloc::vec![three])]);
        let expl = adt(&mut tcx, AdtKind::Enum, alloc::vec![(0, alloc::vec![]), (5, alloc::vec![r])]);
        let ord = adt(&mut tcx, AdtKind::Enum, alloc::vec![(-1, alloc::vec![]), (0, alloc::vec![]), (1, alloc::vec![])]);
        let mut l = Layouts::new();
        let tcx = &mut tcx;
        let o = l.of(tcx, opt_r).clone();
        assert_eq!((o.size, o.tag, o.niche), (8, None, None));
        assert_eq!(o.enc, Some(NicheEnc { at: Niche { off: 4, size: 4, start: 0, count: 1 }, first: 0, dataful: 1 }));
        assert_eq!(o.variants, [alloc::vec![], alloc::vec![0]]);
        assert_eq!(o.enc.unwrap().val(0), Some(0));
        assert_eq!(o.enc.unwrap().val(1), None);
        // a raw pointer has no niche
        assert_eq!((l.sa(tcx, opt_raw), l.of(tcx, opt_raw).tag), ((8, 4), Some((1, false))));
        // two unit variants in bool's niche (2, 3), then the rest of it
        let t = l.of(tcx, three).clone();
        assert_eq!((t.size, t.enc.map(|e| (e.at.start, e.at.count, e.first, e.dataful))), (1, Some((2, 2, 1, 0))));
        assert_eq!(t.niche, Some(Niche { off: 0, size: 1, start: 4, count: 252 }));
        assert_eq!(l.of(tcx, opt3).enc.map(|e| (e.at.start, e.val(0))), Some((4, Some(4))));
        // explicit discriminants: a tag
        assert_eq!(l.of(tcx, expl).tag, Some((1, false)));
        // Ordering's tag (-1..=1): 2..=254 are spare
        assert_eq!(l.of(tcx, ord).niche, Some(Niche { off: 0, size: 1, start: 2, count: 253 }));
    }

    /// A closure is laid out as the tuple of its upvars, substituted
    /// through its parent's arguments; without captures it is a ZST.
    #[test]
    fn closure_layouts() {
        use crate::ty::{CaptureKind, ClosureDef, ClosureId, ClosureKind, FnId, Upvar};
        let mut tcx = Tcx::new();
        let u8t = tcx.intern(TyKind::Int(IntTy::U8));
        let u64t = tcx.intern(TyKind::Int(IntTy::U64));
        let i32t = tcx.intern(TyKind::Int(IntTy::I32));
        let p0 = tcx.intern(TyKind::Param(0));
        let rp0 = tcx.intern(TyKind::Ref(Mutbl::Not, p0));
        let up = |ty| Upvar { ty, kind: CaptureKind::ByValue, span: Sp::default() };
        let def = |tcx: &mut Tcx, ups: Vec<Upvar>| {
            tcx.closures.push(ClosureDef { parent: FnId(0), body: FnId(0), kind: ClosureKind::Fn, upvars: ups, pending: false });
            ClosureId(tcx.closures.len() as u32 - 1)
        };
        let k0 = def(&mut tcx, alloc::vec![]);
        let k1 = def(&mut tcx, alloc::vec![up(u8t), up(u64t), up(u8t)]);
        let k2 = def(&mut tcx, alloc::vec![up(p0), up(rp0)]);
        let c0 = tcx.intern(TyKind::Closure(k0, alloc::vec![]));
        let c1 = tcx.intern(TyKind::Closure(k1, alloc::vec![]));
        let c2i = tcx.intern(TyKind::Closure(k2, alloc::vec![i32t]));
        let c2u = tcx.intern(TyKind::Closure(k2, alloc::vec![u64t]));
        let tup = tcx.intern(TyKind::Tuple(alloc::vec![u8t, u64t, u8t]));
        let mut l = Layouts::new();
        let tcx = &mut tcx;
        assert!(l.of(tcx, c0).is_zst());
        assert_eq!(l.of(tcx, c0).class, Class::Zst);
        let (a, b) = (l.of(tcx, c1).clone(), l.of(tcx, tup).clone());
        assert_eq!((a.size, a.align, a.class, a.fields), (b.size, b.align, b.class, b.fields));
        assert_eq!(l.of(tcx, c2i).fields, [0, 4]);
        assert_eq!(l.sa(tcx, c2i), (8, 4));
        assert_eq!(l.of(tcx, c2u).fields, [0, 8]);
        assert_eq!(l.sa(tcx, c2u), (16, 8));
    }
}
