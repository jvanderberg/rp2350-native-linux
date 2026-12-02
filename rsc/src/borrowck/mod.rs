//! Move and borrow checking on the IR (docs/rust-compiler-plan.md 5).
//! Owner: workstream G.
//!
//! `check_body` runs, per body:
//! 1. renumbering: every reference in a local's type gets a region of its
//!    own; arguments and the return place get the signature's universal
//!    regions (`regions`);
//! 2. moves and initialization (5.1): E0381, E0382, E0384, E0507, E0508,
//!    plus the mutability errors E0594/E0596 and what drop elaboration
//!    needs (`moves`);
//! 3. liveness (5.2 item 3, `liveness`);
//! 4. NLL-lite (5.2): outlives constraints, region values as point sets,
//!    universal-region checks, loans in scope and access checks: E0499,
//!    E0502, E0503, E0505, E0506, E0597, E0515, E0716 and "lifetime may not
//!    live long enough" (`regions`, `loans`); for closures (M6,
//!    docs/rsc-m6-closures-borrowck.md 2 and 3), E0373, E0500, E0501 and
//!    E0524 from the capture loans, with a closure body's own universal
//!    relations accepted; for `dyn` (contract 3.4.8), one region slot,
//!    the object lifetime, which an unsizing's pointee outlives and an
//!    owned dyn's drop uses.
//!
//! Policy (plan 5): rejecting valid code is worse than missing an error.
//! Whatever isn't modelled is accepted: unknown types drop constraints,
//! unknown signatures tie nothing together, and a body too big for the
//! bitset budget is accepted with a warning. `Level::Note` diagnostics
//! whose message starts "unchecked:" are the `-W unchecked` notes; other
//! notes are secondary labels of the error just before them ("borrow
//! occurs here", "value moved here").

pub mod bitset;
pub mod dataflow;
pub mod elab;
pub mod liveness;
pub mod loans;
pub mod moves;
pub mod places;
pub mod regions;

#[cfg(test)]
mod testmir;
#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;

use crate::diag::{Diag, FileId, Level, Span};
use crate::ir::{Body, Place};
use crate::syntax::ast::Sp;
use crate::ty::{FnId, Tcx};
use dataflow::Cfg;
use places::{PlaceTy, Rty};

pub use moves::{DropElab, DropSite, DropStyle, MovePaths};

pub use crate::ty::SigRegions;

#[derive(Clone, Debug)]
pub struct Config {
    /// Past this many bytes of region values (regions × points), the body
    /// is accepted without loan checking, with a warning.
    pub max_region_bytes: usize,
    /// The same for one dataflow analysis's per-block sets.
    pub max_flow_bytes: usize,
    /// Use `FnDef::regions`; off, every signature is treated as unknown.
    pub use_sig_regions: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { max_region_bytes: 96 * 1024, max_flow_bytes: 96 * 1024, use_sig_regions: true }
    }
}

/// Sizes and memory of one body's check, for the budgets (plan 4.3).
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub blocks: u32,
    pub points: u32,
    pub locals: u32,
    pub move_paths: u32,
    pub loans: u32,
    pub regions: u32,
    pub universal: u32,
    pub constraints: u32,
    /// Bytes of the region value matrix.
    pub region_bytes: usize,
    /// The largest set of live borrowck tables at once (an estimate from
    /// the sizes of the big allocations, not an allocator count).
    pub peak_bytes: usize,
    cur_bytes: usize,
}

// Only the tests read the byte counts (the budgets in tests.rs): the board
// skips them.
impl Stats {
    pub fn note_bytes(&mut self, b: usize) {
        if cfg!(feature = "board") {
            return;
        }
        if self.cur_bytes + b > self.peak_bytes {
            self.peak_bytes = self.cur_bytes + b;
        }
    }
    pub fn hold(&mut self, b: usize) {
        if cfg!(feature = "board") {
            return;
        }
        self.cur_bytes += b;
        self.note_bytes(0);
    }
}

pub struct Outcome {
    pub diags: Vec<Diag>,
    pub drops: DropElab,
    pub stats: Stats,
}

/// Diagnostics and statistics, kept apart from `Cx` so checkers can report
/// while walking dataflow results that borrow `Cx`.
pub struct Report {
    file: FileId,
    pub diags: Vec<Diag>,
    pub stats: Stats,
    noted: u32,
}

/// Kinds of `-W unchecked` note, one each per body.
pub const UNCHECKED_SIG: u32 = 1;
pub const UNCHECKED_TYPE: u32 = 2;
pub const UNCHECKED_FNPTR: u32 = 4;

impl Report {
    fn new(file: FileId) -> Report {
        Report { file, diags: Vec::new(), stats: Stats::default(), noted: 0 }
    }
    /// An error with rustc's code, once per (code, span).
    pub fn err(&mut self, sp: Sp, code: &'static str, msg: &str) {
        self.push(Level::Error, Some(code), sp, msg);
    }
    /// An error with a secondary label ("borrow occurs here"), given as a
    /// note right after it; the label is dropped with a duplicate error.
    pub fn err_label(&mut self, sp: Sp, code: &'static str, msg: &str, at: Option<Sp>, label: &str) {
        self.err_labels(sp, code, msg, &[(at, label)]);
    }
    /// An error with several labels, each a note after it (in order).
    pub fn err_labels(&mut self, sp: Sp, code: &'static str, msg: &str, labels: &[(Option<Sp>, &str)]) {
        if self.push(Level::Error, Some(code), sp, msg) {
            for &(at, label) in labels {
                if let Some(at) = at {
                    let span = Span { file: self.file, lo: at.lo, hi: at.hi };
                    self.diags.push(Diag { level: Level::Note, code: None, msg: String::from(label), span });
                }
            }
        }
    }
    pub fn err_nocode(&mut self, sp: Sp, msg: &str) {
        self.push(Level::Error, None, sp, msg);
    }
    pub fn warn(&mut self, sp: Sp, msg: &str) {
        self.push(Level::Warning, None, sp, msg);
    }
    /// One short note per kind (the call sites say what each covers).
    pub fn unchecked(&mut self, kind: u32, sp: Sp) {
        if self.noted & kind == 0 {
            self.noted |= kind;
            let msg = match kind {
                UNCHECKED_SIG => "unchecked: signature lifetimes unknown",
                UNCHECKED_FNPTR => "unchecked: a call through a fn pointer",
                _ => "unchecked: a type borrowck can't follow",
            };
            self.push(Level::Note, None, sp, msg);
        }
    }
    fn push(&mut self, level: Level, code: Option<&'static str>, sp: Sp, msg: &str) -> bool {
        let span = Span { file: self.file, lo: sp.lo, hi: sp.hi };
        if self.diags.iter().any(|d| d.code == code && d.span == span && d.level == level) {
            return false;
        }
        self.diags.push(Diag { level, code, msg: String::from(msg), span });
        true
    }
    pub fn errors(&self) -> usize {
        self.diags.iter().filter(|d| d.level == Level::Error).count()
    }
}

/// What every pass reads: the body, its CFG, and the renumbered local types.
pub struct Cx<'a> {
    pub tcx: &'a Tcx,
    pub body: &'a Body,
    pub cfg: Cfg,
    /// Whether `FnDef::regions` is used (tests turn it off to check the
    /// fallback).
    pub use_sigs: bool,
    /// Each local's type and where its regions are.
    pub local_rty: Vec<Rty>,
    /// Region ids for `Src::Pool` slots.
    pub pool: Vec<u32>,
    /// Regions 0..univ are universal: 0 is 'static, then the signature's.
    pub univ: u32,
    /// Whether the body's own signature lifetimes are known (universal
    /// relations are checked only then).
    pub own_sig: bool,
    /// The universal regions of the return type.
    pub ret_univ: Vec<u32>,
    /// Regions numbered so far (locals, then loans and calls).
    pub nregions: u32,
    /// Locals whose whole value is moved by `Move` (not Copy types).
    pub local_moves: bitset::BitSet,
    /// The body's `FnDef::copy_params`: which `Param`s are Copy.
    pub copy_params: u64,
    /// The variances of the ADTs' lifetime parameters.
    pub adt_var: places::AdtVariance,
}

impl<'a> Cx<'a> {
    #[inline]
    pub fn place_ty(&self, p: &Place) -> Option<PlaceTy> {
        places::place_ty(self.tcx, self.local_rty[p.local.0 as usize], &p.proj)
    }
    #[inline]
    pub fn span(&self, bb: usize, idx: usize) -> Sp {
        let b = &self.body.blocks[bb];
        if idx < b.stmts.len() {
            b.stmts[idx].span
        } else {
            b.term.span
        }
    }
    pub fn sig(&self, f: FnId) -> Option<&'a SigRegions> {
        if !self.use_sigs {
            return None;
        }
        self.tcx.fns.get(f.0 as usize).and_then(|d| d.regions.as_ref())
    }
}

/// Check one body: its diagnostics. Functions whose `FnDef::regions` is
/// `None` are treated permissively (calls to them tie nothing together, and
/// a body without them has its universal relations unchecked).
/// Sort (u32, u32) pairs in order, through the shared u64 heapsort (one
/// sort instantiation in the board binary instead of a pdqsort per type).
pub fn sort_pairs(v: &mut Vec<(u32, u32)>) {
    let mut k: Vec<u64> = v.iter().map(|&(a, b)| (a as u64) << 32 | b as u64).collect();
    crate::util::sort_u64(&mut k);
    v.clear();
    v.extend(k.iter().map(|&x| ((x >> 32) as u32, x as u32)));
}

pub fn check_body(tcx: &Tcx, body: &Body) -> Vec<Diag> {
    check(tcx, body, &Config::default()).diags
}

/// Check `body` and, if it has no errors, elaborate its drops (plan 5.4)
/// from the same init analysis: afterwards each `Drop` finds its place
/// initialized. The driver's sink runs this on every body it checks.
pub fn check_and_elaborate(tcx: &mut Tcx, body: &mut Body) -> Vec<Diag> {
    let mut out = check(tcx, body, &Config::default());
    if !out.diags.iter().any(|d| d.level == Level::Error) {
        if let Some(sp) = elab::elaborate(tcx, body, &out.drops) {
            let mut rep = Report::new(body.file);
            rep.err_nocode(sp, "internal: no box_free for a moved-out Box");
            out.diags.append(&mut rep.diags);
        }
    }
    out.diags
}

/// Elaborate the drops of a body that isn't checked (the init analysis
/// alone).
pub fn elaborate(tcx: &mut Tcx, body: &mut Body) {
    let drops = {
        let mut rep = Report::new(body.file);
        let cx = regions::renumber(tcx, body, true, &mut rep);
        moves::check(&cx, &mut rep, &Config::default())
    };
    // (Unchecked: a missing box_free can't be reported here; sema
    // provides one for every Box it moves out of.)
    let _ = elab::elaborate(tcx, body, &drops);
}

/// Check one body.
pub fn check(tcx: &Tcx, body: &Body, cfg: &Config) -> Outcome {
    let mut rep = Report::new(body.file);
    let cx = regions::renumber(tcx, body, cfg.use_sig_regions, &mut rep);
    rep.stats.blocks = body.blocks.len() as u32;
    rep.stats.points = cx.cfg.points() as u32;
    rep.stats.locals = body.locals.len() as u32;
    rep.stats.hold(cx.cfg.bytes() + cx.local_rty.len() * core::mem::size_of::<Rty>() + cx.pool.len() * 4);
    let drops = moves::check(&cx, &mut rep, cfg);
    loans::check(cx, &mut rep, cfg, &drops.drops);
    Outcome { diags: rep.diags, drops, stats: rep.stats }
}
