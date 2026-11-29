//! Crate metadata and the IR store's blobs (docs/rust-compiler-plan.md
//! 4.1, 4.2; docs/rsc-m5-sema.md section 3). Owner: workstream F.
//!
//! - [`body`]: one IR [`Body`](crate::ir::Body) as a compact blob
//!   ([`encode_body`], [`decode_body`]): LEB128 varints, locals and blocks
//!   as indexes, spans as deltas from the one before. Types, functions,
//!   ADTs, data, files and names are indexes into the writing crate's
//!   tables, which a [`Remap`] turns into the reading crate's.
//!
//! Every reader checks lengths and ranges: a corrupt or truncated blob is
//! an [`Error`], never a panic or a large allocation.

use crate::diag::FileId;
use crate::syntax::intern::Sym;
use crate::ty::{AdtId, DataId, FnId, TyId};

pub mod body;
pub mod leb;

#[cfg(test)]
mod tests;

pub use body::{decode_body, encode_body};

/// A malformed blob: what was wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error(pub &'static str);

pub type R<T> = Result<T, Error>;

/// The writing crate's ids to the reading crate's, applied as a blob is
/// decoded. An empty table is the identity (a blob read back by the crate
/// that wrote it, as the IR store's are).
#[derive(Clone, Debug, Default)]
pub struct Remap {
    pub tys: alloc::vec::Vec<TyId>,
    pub fns: alloc::vec::Vec<FnId>,
    pub adts: alloc::vec::Vec<AdtId>,
    pub data: alloc::vec::Vec<DataId>,
    pub files: alloc::vec::Vec<FileId>,
    /// symbol index (the writer's interner, or the `.rmeta` string table)
    /// to the reader's symbol
    pub syms: alloc::vec::Vec<Sym>,
}

/// `t[i]`, or `i` itself when `t` is empty.
fn map<T: Copy>(t: &[T], i: u32, id: fn(u32) -> T) -> R<T> {
    if t.is_empty() {
        return Ok(id(i));
    }
    t.get(i as usize).copied().ok_or_else(|| leb::bad("meta: id out of range"))
}

impl Remap {
    pub fn ty(&self, i: u32) -> R<TyId> {
        map(&self.tys, i, TyId)
    }
    pub fn func(&self, i: u32) -> R<FnId> {
        map(&self.fns, i, FnId)
    }
    pub fn adt(&self, i: u32) -> R<AdtId> {
        map(&self.adts, i, AdtId)
    }
    pub fn data(&self, i: u32) -> R<DataId> {
        map(&self.data, i, DataId)
    }
    pub fn file(&self, i: u32) -> R<FileId> {
        map(&self.files, i, FileId)
    }
    pub fn sym(&self, i: u32) -> R<Sym> {
        map(&self.syms, i, Sym::from_index)
    }
}
