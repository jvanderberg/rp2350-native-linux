//! Crate metadata and the IR store's blobs (docs/rust-compiler-plan.md
//! 4.1, 4.2; docs/rsc-m5-sema.md section 3). Owner: workstream F.
//!
//! - [`body`]: one IR [`Body`](crate::ir::Body) as a compact blob
//!   ([`encode_body`], [`decode_body`]): LEB128 varints, locals and blocks
//!   as indexes, spans as deltas from the one before. Types, functions,
//!   ADTs, data, files and names are indexes into the writing crate's
//!   tables, which a [`Remap`] turns into the reading crate's.
//!
//! - [`rmeta`]: the `.rmeta` file, a library's tables (strings, files,
//!   the type graph, ADTs, fns, closures, data, lang items, drop glue, sema's own
//!   section) and its blobs, with a trailer index so that one fn record
//!   or one body can be read with `pread` alone ([`Rmeta`]), and
//!   [`Rmeta::import`] into a crate's `Tcx` and interner.
//!
//! - [`store`]: the generic store, sema's checked generic bodies as
//!   blobs ([`BodyStore`]), each fetched as an owned copy.
//!
//! Every reader checks lengths and ranges: a corrupt or truncated blob is
//! an [`Error`], never a panic or a large allocation.

use crate::diag::FileId;
use crate::syntax::intern::Sym;
use crate::ty::{AdtId, ClosureId, DataId, FnId, TyId};

pub mod body;
pub mod leb;
pub mod rmeta;
pub mod stdlib;
pub mod store;

#[cfg(test)]
mod tests;

pub use body::{decode_body, encode_body};
pub use rmeta::{Bytes, Pread, Rmeta, RmetaWriter, Sec};
pub use stdlib::StdLib;
pub use store::BodyStore;

include!(concat!(env!("OUT_DIR"), "/build_id.rs"));

/// A malformed blob or file: what kind of wrong (one byte, so that each
/// of the readers' many `?` stays cheap in the board's text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// shorter than what it says it holds
    Truncated,
    /// a value or id past what it can be (a type the writer couldn't write)
    OutOfRange,
    /// a tag, flag or structure that can't be
    Corrupt,
    /// not an .rmeta file, or its trailer doesn't add up
    NotRmeta,
    /// an .rmeta of another format version ([`rmeta::FORMAT`])
    Format,
    /// not std, or a std from another rsc build ([`BUILD_ID`])
    Stale,
}

impl Error {
    pub fn msg(self) -> &'static str {
        match self {
            Error::Truncated => "meta: truncated",
            Error::OutOfRange => "meta: a value or id out of range",
            Error::Corrupt => "meta: corrupt",
            Error::NotRmeta => "meta: not an rmeta file",
            Error::Format => "meta: another format version: rebuild it",
            Error::Stale => "meta: not this rsc's std: rebuild std",
        }
    }
}

pub type R<T> = Result<T, Error>;

/// The writing crate's ids to the reading crate's, applied as a blob is
/// decoded. An empty table is the identity (a blob read back by the crate
/// that wrote it, as the IR store's are).
#[derive(Clone, Debug, Default)]
pub struct Remap {
    /// the writer's type entries to the reader's types (empty with `rank`)
    pub tys: alloc::vec::Vec<TyId>,
    /// in place of `tys`, when the import's ids are its live entries in
    /// order (`intern_tys` checks it): T1 cut 2, a bit per entry
    pub rank: Option<TyRank>,
    /// an import's fns, ADTs, data and closures: the reader's ids from
    /// `lo` on, in order (F3c: no table)
    pub fns: Ids,
    pub adts: Ids,
    pub data: Ids,
    pub files: alloc::vec::Vec<FileId>,
    pub closures: Ids,
    /// the fn symbols' prefixes (`.rmeta`'s, after its strings): a
    /// symbol is prefix + the fn's name + its record's tail
    pub prefixes: Prefixes,
    /// symbol index (the writer's interner, or the `.rmeta` string table)
    /// to the reader's symbol
    pub syms: alloc::vec::Vec<Sym>,
    /// in place of `syms`, a lazy import's (item 8): its `n` strings are
    /// symbols from `lo` on, in order, but for the ones that were symbols
    /// already (`dups`, by index)
    pub lazy_syms: Option<(u32, u32, alloc::vec::Vec<(u32, Sym)>)>,
    /// Host only (`-Z build-std`'s second pass, `Sema::std_tys_used`): the
    /// writer's type entries some reader asked for ([`ty`](Remap::ty)).
    #[cfg(not(feature = "board"))]
    pub touched: Option<core::cell::RefCell<alloc::vec::Vec<bool>>>,
}

/// An import's type ids as a rank: entry `x`'s is `x` minus the dead
/// entries before it ([`rmeta::DEAD_TY`] for a dead one), from a dead
/// bit per entry and the dead count before each word.
#[derive(Clone, Debug, Default)]
pub struct TyRank {
    dead: alloc::vec::Vec<u32>,
    before: alloc::vec::Vec<u32>,
    n: u32,
}

impl TyRank {
    /// `tys` as a rank, if it is one.
    pub fn of(tys: &[TyId]) -> Option<TyRank> {
        let mut r = TyRank { dead: alloc::vec![0; tys.len().div_ceil(32)], before: alloc::vec::Vec::with_capacity(tys.len().div_ceil(32)), n: tys.len() as u32 };
        let mut d = 0u32;
        for (x, &t) in tys.iter().enumerate() {
            if x % 32 == 0 {
                r.before.push(d);
            }
            if t == rmeta::DEAD_TY {
                r.dead[x / 32] |= 1 << (x % 32);
                d += 1;
            } else if t.0 != x as u32 - d {
                return None;
            }
        }
        Some(r)
    }
    pub fn len(&self) -> usize {
        self.n as usize
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    fn get(&self, i: u32) -> R<TyId> {
        if i >= self.n {
            return Err(leb::bad(Error::OutOfRange));
        }
        let (w, b) = (self.dead[i as usize / 32], i % 32);
        if w >> b & 1 != 0 {
            return Ok(rmeta::DEAD_TY);
        }
        Ok(TyId(i - self.before[i as usize / 32] - (w & ((1 << b) - 1)).count_ones()))
    }
}

/// Ids `lo..lo + n`; the default is every id itself.
#[derive(Clone, Copy, Debug)]
pub struct Ids {
    pub lo: u32,
    pub n: u32,
}

impl Default for Ids {
    fn default() -> Ids {
        Ids { lo: 0, n: u32::MAX }
    }
}

impl Ids {
    /// An import's: there is a table (not the identity).
    pub fn imported(self) -> bool {
        self.n != u32::MAX
    }
    #[inline(never)]
    fn get(self, i: u32) -> R<u32> {
        if i < self.n {
            return Ok(self.lo + i);
        }
        Err(leb::bad(Error::OutOfRange))
    }
}

/// `t[i]`, or `i` itself when `t` is empty.
fn map<T: Copy>(t: &[T], i: u32, id: fn(u32) -> T) -> R<T> {
    if t.is_empty() {
        return Ok(id(i));
    }
    t.get(i as usize).copied().ok_or_else(|| leb::bad(Error::OutOfRange))
}

/// A library's fn symbol prefixes read when used (std's, G262).
pub trait LazyPrefixes {
    /// Prefix `k` (from 1); None: out of range, or a read error.
    fn prefix(&self, k: u32) -> Option<alloc::string::String>;
}

/// The fn symbol prefixes: all of them (F3c: in one string, each one's
/// end), or, in their place, `lazy`.
#[derive(Clone, Default)]
pub struct Prefixes {
    pub all: (alloc::string::String, alloc::vec::Vec<u32>),
    pub lazy: Option<alloc::rc::Rc<dyn LazyPrefixes>>,
}

impl core::fmt::Debug for Prefixes {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("Prefixes").field(&self.all).field(&self.lazy.is_some()).finish()
    }
}

impl Remap {
    /// Fn symbol prefix `k` (from 1), onto `out`.
    pub fn prefix_to(&self, k: u32, out: &mut alloc::string::String) -> R<()> {
        if let Some(z) = &self.prefixes.lazy {
            out.push_str(&z.prefix(k).ok_or_else(|| leb::bad(Error::Corrupt))?);
            return Ok(());
        }
        let (s, e) = &self.prefixes.all;
        let i = k as usize;
        let b = *e.get(i.wrapping_sub(1)).ok_or_else(|| leb::bad(Error::Corrupt))?;
        let a = if i < 2 { 0 } else { e[i - 2] };
        out.push_str(s.get(a as usize..b as usize).ok_or_else(|| leb::bad(Error::Corrupt))?);
        Ok(())
    }
    /// A type; one the writer couldn't write ([`rmeta::DEAD_TY`]) is an error.
    #[inline(never)]
    pub fn ty(&self, i: u32) -> R<TyId> {
        #[cfg(not(feature = "board"))]
        if let Some(u) = &self.touched {
            if let Some(x) = u.borrow_mut().get_mut(i as usize) {
                *x = true;
            }
        }
        let t = match &self.rank {
            Some(r) => r.get(i)?,
            None => map(&self.tys, i, TyId)?,
        };
        if t == rmeta::DEAD_TY {
            return Err(leb::bad(Error::OutOfRange));
        }
        Ok(t)
    }
    #[inline(never)]
    pub fn func(&self, i: u32) -> R<FnId> {
        self.fns.get(i).map(FnId)
    }
    #[inline(never)]
    pub fn adt(&self, i: u32) -> R<AdtId> {
        self.adts.get(i).map(AdtId)
    }
    #[inline(never)]
    pub fn data(&self, i: u32) -> R<DataId> {
        self.data.get(i).map(DataId)
    }
    #[inline(never)]
    pub fn file(&self, i: u32) -> R<FileId> {
        map(&self.files, i, FileId)
    }
    #[inline(never)]
    pub fn closure(&self, i: u32) -> R<ClosureId> {
        self.closures.get(i).map(ClosureId)
    }
    #[inline(never)]
    pub fn sym(&self, i: u32) -> R<Sym> {
        let Some((lo, n, dups)) = &self.lazy_syms else { return map(&self.syms, i, Sym::from_index) };
        if i >= *n {
            return Err(leb::bad(Error::OutOfRange));
        }
        Ok(match dups.binary_search_by_key(&i, |d| d.0) {
            Ok(k) => dups[k].1,
            Err(k) => Sym::from_index(lo + i - k as u32),
        })
    }
}
