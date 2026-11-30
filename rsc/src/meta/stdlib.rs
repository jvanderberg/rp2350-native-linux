//! std as a library (docs/rsc-m5-rmeta.md): `std.rmeta`, read through a
//! [`Pread`] (the open file on the board: only the trailer, the sections
//! while they are imported, and each body blob when mono needs it are in
//! memory), its tables imported into the user crate's `Tcx` and
//! interner, and its generic bodies fetched by the reader's fn ids.
//! Workstream F; sema's side (the sema section, `Sema::import_std`) is H's.
//!
//! The import appends std's files, ADTs and data after what the crate has
//! (so each is a contiguous range: `Remap::fns[i] == fns[0] + i`), and
//! re-interns its types (not contiguous: through `Remap::ty`). Symbols are
//! interned. std's fns are ids `0..nfns`, each decoded from its record on
//! first use (`ty::Fns`, through [`StdFns`]): a compile uses a few dozen of
//! std's hundreds. Non-generic Rust fns come in as `Foreign` (their code is
//! in libstd.a), generic ones as `Local` (instantiated from their blobs),
//! the runtime's as the `Extern`s std declared, under their own symbols.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use super::rmeta::{data_at, decode_fn, FnSum, Owned, Pread, Rmeta, DATA_GROUP, STD};
use super::{decode_body, Error, Remap, R};
use crate::ir::Body;
use crate::syntax::intern::Interner;
use crate::ty::{DataDef, FnDef, FnId, FnKind, Tcx, TyId};

type Reader = Rc<RefCell<Rmeta<Box<dyn Pread>>>>;

pub struct StdLib {
    rm: Reader,
    /// std's ids (the writer's) to the crate's, once imported
    pub remap: Rc<Remap>,
}

/// Reads bytes of std.rmeta's sema section by offset.
#[derive(Clone)]
pub struct SemaRecords(Reader);

impl SemaRecords {
    pub fn read(&self, off: u32, len: u32) -> R<Vec<u8>> {
        self.0.borrow_mut().read_in(super::Sec::Sema, off, len)
    }
    /// The section's length.
    pub fn len(&self) -> u32 {
        self.0.borrow_mut().sec_len(super::Sec::Sema)
    }
}

impl super::leb::Fill for SemaRecords {
    fn fill(&self, off: u32, len: u32) -> R<Vec<u8>> {
        self.read(off, len)
    }
}

/// std's files' line tables, read one at a time when a location is asked.
struct StdLines(Reader);

impl crate::ty::LazyLines for StdLines {
    fn line_of(&self, off: u32, len: u32, at: u32) -> (u32, u32) {
        let b = self.0.borrow_mut().read_in(super::Sec::Files, off, len).unwrap_or_default();
        let mut r = super::leb::Rd::new(&b);
        let (mut line, mut start) = (0, 0u32);
        for i in 0..r.count().unwrap_or(0) as u32 {
            let s = start.wrapping_add(r.u32().unwrap_or(0));
            if s > at {
                break;
            }
            (line, start) = (i, s);
        }
        (line, start)
    }
}

/// std's strings for the interner (item 8): the group of
/// [`STR_GROUP`](super::rmeta::STR_GROUP) holding one read when it is
/// used, and kept until another is. `.1`: the offset in the strings
/// section of every group's first, then the end.
struct StdStrs(Reader, Vec<u32>, RefCell<(usize, Vec<u8>)>);

impl crate::syntax::intern::LazyStrs for StdStrs {
    fn read(&self, k: u32) -> Vec<u8> {
        let n = super::rmeta::STR_GROUP as u32;
        let g = (k / n) as usize + 1;
        let mut c = self.2.borrow_mut();
        if c.0 != g {
            let (a, b) = (self.1.get(g - 1).copied().unwrap_or(0), self.1.get(g).copied().unwrap_or(0));
            *c = (g, self.0.borrow_mut().read_in(super::Sec::Strings, a, b.saturating_sub(a)).unwrap_or_default());
        }
        let mut r = super::leb::Rd::new(&c.1);
        for _ in 0..k % n {
            let _ = r.bytes();
        }
        r.bytes().map(<[u8]>::to_vec).unwrap_or_default()
    }
}

/// std's data for `ty::Datas`: an item's group read and decoded up to it.
struct StdData {
    rm: Reader,
    m: Rc<Remap>,
    /// `FnSum::data`
    at: Vec<u32>,
    failed: Cell<bool>,
}

impl crate::ty::LazyData for StdData {
    fn load(&self, i: u32) -> DataDef {
        let (g, k) = (i as usize / DATA_GROUP, i as usize % DATA_GROUP);
        let (a, b) = (self.at[g], self.at[g + 1]);
        let r = self.rm.borrow_mut().read_in(super::Sec::Data, a, b - a);
        r.and_then(|b| data_at(&b, k, &self.m)).unwrap_or_else(|_| {
            // reported by the driver (`Datas::load_failed`)
            self.failed.set(true);
            DataDef::Bytes(Vec::new())
        })
    }
    fn failed(&self) -> bool {
        self.failed.get()
    }
}

/// std's fns for `ty::Fns`: one record read and decoded per fn used.
pub struct StdFns {
    rm: Reader,
    m: Rc<Remap>,
    sum: FnSum,
    failed: Cell<bool>,
}

impl crate::ty::LazyFns for StdFns {
    fn load(&self, i: u32) -> FnDef {
        let r = self.rm.borrow_mut().fn_record(i);
        match r.and_then(|rec| decode_fn(&rec, &self.m)) {
            Ok(f) => f,
            Err(_) => {
                // reported by the driver (`Fns::load_failed`)
                self.failed.set(true);
                let (name, file) = (crate::syntax::intern::Sym::from_index(0), crate::diag::FileId(0));
                FnDef { name, symbol: Default::default(), kind: FnKind::Foreign, params: Vec::new(), ret: TyId(0), diverges: false, regions: None, span: Default::default(), file, generics: 0, copy_params: 0, instance_of: None }
            }
        }
    }
    fn failed(&self) -> bool {
        self.failed.get()
    }
    fn by_hash(&self, h: u32) -> Vec<u32> {
        let k = (h >> 24) as usize;
        let (a, b) = (self.sum.buckets[k], self.sum.buckets[k + 1]);
        let r = self.rm.borrow_mut().read_in(super::Sec::Lang, self.sum.by_hash + a * 8, (b - a) * 8);
        let w = |p: &[u8], i: usize| u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
        r.unwrap_or_default().chunks_exact(8).filter(|p| w(p, 0) == h).map(|p| w(p, 4)).collect()
    }
    fn generic(&self, i: u32) -> bool {
        self.sum.generic[i as usize / 32] >> (i % 32) & 1 != 0
    }
}

impl StdLib {
    /// Open `std.rmeta`'s bytes: an `.rmeta` of this format
    /// ([`Error::Format`]), marked std and written by this rsc build
    /// ([`Error::Stale`]).
    pub fn open(bytes: Vec<u8>) -> R<StdLib> {
        StdLib::open_reader(Box::new(Owned(bytes)))
    }

    /// Open `std.rmeta` through a reader (the file itself), as [`open`](StdLib::open).
    pub fn open_reader(p: Box<dyn Pread>) -> R<StdLib> {
        let rm = Rmeta::open(p)?;
        if rm.flags() & STD == 0 || rm.build() != super::BUILD_ID {
            return Err(Error::Stale);
        }
        Ok(StdLib { rm: Rc::new(RefCell::new(rm)), remap: Rc::default() })
    }

    /// Host only: the import records the types read (`Remap::touched`).
    #[cfg(not(feature = "board"))]
    pub fn record(&mut self) {
        self.rm.borrow_mut().record = true;
    }

    /// Import std's tables into `tcx` and `sy` (once, before the crate's
    /// own items).
    /// std's fns are decoded on demand when they are the first (as sema
    /// imports std); after fns the crate has already, all at once (host
    /// only: tests; on the board, an error).
    pub fn import(&mut self, tcx: &mut Tcx, sy: &mut Interner) -> R<()> {
        #[cfg(not(feature = "board"))]
        if !tcx.fns.is_empty() {
            self.remap = Rc::new(self.rm.borrow_mut().import(tcx, sy)?);
            return Ok(());
        }
        let s = self.rm.borrow_mut().section(super::Sec::Strings)?;
        let rm = self.rm.clone();
        let strs = super::rmeta::lazy_strings(s, sy, |ix| Rc::new(StdStrs(rm, ix, RefCell::default())))?;
        let (m, mut sum) = self.rm.borrow_mut().import_lazy(tcx, sy, Rc::new(StdLines(self.rm.clone())), strs)?;
        self.remap = Rc::new(m);
        let at = core::mem::take(&mut sum.data);
        tcx.data.set_lib(self.remap.data.n, Rc::new(StdData { rm: self.rm.clone(), m: self.remap.clone(), at, failed: Cell::new(false) }));
        let n = self.remap.fns.n;
        tcx.fns.set_lib(n, Rc::new(StdFns { rm: self.rm.clone(), m: self.remap.clone(), sum, failed: Cell::new(false) }));
        Ok(())
    }

    /// The sema section's records, read one at a time (sema's FnInfos,
    /// decoded on demand).
    pub fn sema_records(&self) -> SemaRecords {
        SemaRecords(self.rm.clone())
    }

    /// The sema section's bytes (H's encoding).
    pub fn sema(&mut self) -> R<Vec<u8>> {
        self.rm.borrow_mut().sema()
    }

    /// The crate's fn `f`, if it is one of std's: its id in std.
    pub fn std_fn(&self, f: FnId) -> Option<u32> {
        let r = self.remap.fns;
        let i = f.0.checked_sub(r.lo)?;
        (r.imported() && i < r.n).then_some(i)
    }

    /// The body of std's generic fn `f` (the crate's id), its ids the
    /// crate's: the IR borrowck left (drops elaborated), as the generic
    /// store would hold it. None: not std's, or std has no body for it.
    pub fn body(&mut self, f: FnId) -> R<Option<Body>> {
        let Some(i) = self.std_fn(f) else { return Ok(None) };
        let b = self.rm.borrow_mut().body_blob(i)?;
        match b {
            Some(b) => decode_body(&b, &self.remap).map(Some),
            None => Ok(None),
        }
    }
}
