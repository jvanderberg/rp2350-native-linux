//! std as a library (docs/rsc-m5-rmeta.md): `std.rmeta`, read whole, its
//! tables imported into the user crate's `Tcx` and interner, and its
//! generic bodies fetched by the reader's fn ids as mono needs them.
//! Workstream F; sema's side (the sema section, `Sema::import_std`) is H's.
//!
//! The import appends std's files, ADTs, fns and data after what the crate
//! has (so each is a contiguous range: `Remap::fns[i] == fns[0] + i`), and
//! re-interns its types (not contiguous: through `Remap::ty`). Symbols are
//! interned. Non-generic Rust fns come in as `Foreign` (their code is in
//! libstd.a), generic ones as `Local` (instantiated from their blobs), the
//! runtime's as the `Extern`s std declared, under their own symbols.

use alloc::vec::Vec;

use super::rmeta::{Owned, Rmeta, STD};
use super::{decode_body, Error, Remap, R};
use crate::ir::Body;
use crate::syntax::intern::Interner;
use crate::ty::{FnId, Tcx};

pub struct StdLib {
    rm: Rmeta<Owned>,
    /// std's ids (the writer's) to the crate's, once imported
    pub remap: Remap,
}

impl StdLib {
    /// Open `std.rmeta`'s bytes: an `.rmeta` of this format
    /// ([`Error::Format`]), marked std and written by this rsc build
    /// ([`Error::Stale`]).
    pub fn open(bytes: Vec<u8>) -> R<StdLib> {
        let rm = Rmeta::open(Owned(bytes))?;
        if rm.flags() & STD == 0 || rm.build() != super::BUILD_ID {
            return Err(Error::Stale);
        }
        Ok(StdLib { rm, remap: Remap::default() })
    }

    /// Import std's tables into `tcx` and `sy` (once, before the crate's
    /// own items).
    pub fn import(&mut self, tcx: &mut Tcx, sy: &mut Interner) -> R<()> {
        self.remap = self.rm.import(tcx, sy)?;
        Ok(())
    }

    /// The sema section's bytes (H's encoding).
    pub fn sema(&mut self) -> R<Vec<u8>> {
        self.rm.sema()
    }

    /// The crate's fn `f`, if it is one of std's: its id in std.
    pub fn std_fn(&self, f: FnId) -> Option<u32> {
        let f0 = self.remap.fns.first()?.0;
        let i = f.0.checked_sub(f0)?;
        (i < self.remap.fns.len() as u32).then_some(i)
    }

    /// The body of std's generic fn `f` (the crate's id), its ids the
    /// crate's: the IR borrowck left (drops elaborated), as the generic
    /// store would hold it. None: not std's, or std has no body for it.
    pub fn body(&mut self, f: FnId) -> R<Option<Body>> {
        let Some(i) = self.std_fn(f) else { return Ok(None) };
        match self.rm.body_blob(i)? {
            Some(b) => decode_body(&b, &self.remap).map(Some),
            None => Ok(None),
        }
    }
}
