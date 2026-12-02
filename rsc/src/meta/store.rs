//! The generic store: each generic fn's checked body, kept as a blob
//! (docs/rsc-m5-sema.md section 3). Bodies go in once, in the order sema
//! finishes them, and come out as an owned copy per instantiation; the
//! encoded form is about a seventeenth of the in-memory `Body`.
//!
//! The blobs are in memory. If a program's generic bodies ever outgrow
//! that, they can go to a file behind this same interface (it is
//! append-only, and a fetch is one read at a known offset).

use alloc::vec::Vec;

use super::{decode_body, encode_body, Error, Remap, R};
use crate::ir::Body;
use crate::ty::FnId;

const NONE: u32 = u32::MAX;

#[derive(Default)]
pub struct BodyStore {
    /// per FnId: the offset of its blob in `blobs`, or NONE
    at: Vec<u32>,
    blobs: Vec<u8>,
    n: usize,
}

impl BodyStore {
    pub fn new() -> BodyStore {
        BodyStore::default()
    }

    /// Store `f`'s body. Each fn goes in once (sema checks a fn once); a
    /// second insert is an error, and the store is unchanged.
    pub fn insert(&mut self, f: FnId, b: &Body) -> R<()> {
        let i = f.0 as usize;
        if self.at.len() <= i {
            self.at.resize(i + 1, NONE);
        }
        if self.at[i] != NONE || self.blobs.len() >= NONE as usize {
            return Err(Error::Corrupt);
        }
        self.at[i] = self.blobs.len() as u32;
        // the length first, so that a fetch reads exactly one blob
        let mut blob = Vec::new();
        encode_body(b, &mut blob);
        super::leb::bytes(&mut self.blobs, &blob);
        self.n += 1;
        Ok(())
    }

    pub fn contains(&self, f: FnId) -> bool {
        self.at.get(f.0 as usize).is_some_and(|&o| o != NONE)
    }

    /// An owned copy of `f`'s body (the identity remap: the ids are this
    /// crate's own).
    pub fn get(&self, f: FnId) -> R<Option<Body>> {
        let Some(&o) = self.at.get(f.0 as usize).filter(|&&o| o != NONE) else { return Ok(None) };
        let mut rd = super::leb::Rd::new(&self.blobs[o as usize..]);
        let blob = rd.bytes()?;
        decode_body(blob, &Remap::default()).map(Some)
    }

    /// The number of bodies.
    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The bytes the blobs take.
    pub fn bytes(&self) -> usize {
        self.blobs.len()
    }
}
