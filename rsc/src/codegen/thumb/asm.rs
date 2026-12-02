//! The per-function assembler buffer.
//!
//! Instructions of known size go straight into a byte buffer. Branches to
//! labels, `cbz`/`cbnz` and `tbb`/`tbh` tables are kept aside as items
//! whose size is decided by [`Asm::finish`]: every item starts at its
//! smallest size (a branch to the very next instruction takes no bytes at
//! all) and grows until all of them reach their targets. Sizes only grow,
//! so this terminates.
//!
//! References to symbols (calls, tail calls, `movw`/`movt` of an address)
//! are fixed-size instructions plus a [`Fixup`], which the object writer
//! turns into an ELF relocation.

use alloc::vec::Vec;

use super::enc::{self, Addr, Dp, Ext, Mem, Mull, Test};
use super::{Cond, Flags, Ins, Op2, Reg, ShiftKind};
use crate::codegen::{Rel, Sym};

/// A code position in one [`Asm`], bound once with [`Asm::bind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label(pub u32);

/// A relocation request at byte `off` of a function's code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fixup {
    pub off: u32,
    pub rel: Rel,
    pub sym: Sym,
}

/// A finished function: its bytes, relocation requests, and the ranges of
/// data (tbb/tbh tables) inside the code, which the object writer marks
/// with `$d`/`$t` mapping symbols.
#[derive(Clone, Debug, Default)]
pub struct Code {
    pub bytes: Vec<u8>,
    pub fixups: Vec<Fixup>,
    pub data: Vec<(u32, u32)>,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Bind,
    /// `b<cond> label`: 0 bytes (falls through), 2, 4, or 6
    /// (`b<!cond> +2; b.w label`, beyond the ±1 MiB of `b<cond>.w`).
    B { cond: Cond, target: u32 },
    /// `cb{n}z rn, label`: 0, 2, 4 (`cb{!n}z rn, +0; b.n label`) or 6
    /// (`cb{!n}z rn, +2; b.w label`). The long forms leave the flags
    /// alone, and reach backward targets too.
    Cbz { rn: Reg, nz: bool, target: u32 },
    /// `tbb`/`tbh [pc, rm]` + table + trampolines (`b.w`) for entries
    /// the table can't express (backward or too far).
    Table { rm: Reg, first: u32, n: u32, half: bool },
}

#[derive(Clone, Copy, Debug)]
struct Item {
    /// position in `buf` (the fixed bytes before it)
    at: u32,
    /// address in the final code, for the current sizes
    addr: u32,
    size: u32,
    kind: Kind,
}

const UNBOUND: u32 = u32::MAX;
const TRAMP: u32 = 1 << 31;

/// One function's code under construction. See the module docs of
/// [`crate::codegen`] for how the code generator drives it.
#[derive(Default)]
pub struct Asm {
    buf: Vec<u8>,
    items: Vec<Item>,
    /// label -> index of its Bind item
    labels: Vec<u32>,
    /// table entries: label | TRAMP
    ents: Vec<u32>,
    fixups: Vec<Fixup>,
    /// instructions left in the current IT block
    it_left: u8,
}

impl Asm {
    pub fn new() -> Asm {
        Asm::default()
    }

    /// Bytes of fixed-size code so far (excludes branch items).
    pub fn fixed_len(&self) -> u32 {
        self.buf.len() as u32
    }

    /// Is the next instruction inside an IT block?
    pub fn in_it(&self) -> bool {
        self.it_left > 0
    }

    /// Append an encoded instruction. Every emitting method ends here.
    pub fn ins(&mut self, i: Ins) {
        i.put(&mut self.buf);
        if self.it_left > 0 {
            self.it_left -= 1;
        }
    }

    fn opt(&mut self, i: Option<Ins>) -> bool {
        match i {
            Some(i) => {
                self.ins(i);
                true
            }
            None => false,
        }
    }

    // -- data processing. The `bool` methods return false, and emit
    // nothing, when the operands have no encoding; the code generator
    // checks immediates with enc::dp_imm_ok / test_imm_ok / off_ok first.

    pub fn dp(&mut self, op: Dp, f: Flags, rd: Reg, rn: Reg, b: Op2) -> bool {
        let i = enc::dp(op, f, self.in_it(), rd, rn, b);
        self.opt(i)
    }

    pub fn mov(&mut self, f: Flags, rd: Reg, b: Op2) -> bool {
        let i = enc::mov(f, self.in_it(), rd, b);
        self.opt(i)
    }

    pub fn mvn(&mut self, f: Flags, rd: Reg, b: Op2) -> bool {
        let i = enc::mvn(f, self.in_it(), rd, b);
        self.opt(i)
    }

    pub fn test(&mut self, op: Test, rn: Reg, b: Op2) -> bool {
        self.opt(enc::test(op, rn, b))
    }

    pub fn cmp(&mut self, rn: Reg, b: Op2) -> bool {
        self.test(Test::Cmp, rn, b)
    }

    pub fn shift(&mut self, k: ShiftKind, f: Flags, rd: Reg, rm: Reg, n: u8) -> bool {
        let i = enc::shift(k, f, self.in_it(), rd, rm, n);
        self.opt(i)
    }

    pub fn shift_reg(&mut self, k: ShiftKind, f: Flags, rd: Reg, rn: Reg, rm: Reg) {
        let i = enc::shift_reg(k, f, self.in_it(), rd, rn, rm);
        self.ins(i)
    }

    pub fn movw(&mut self, rd: Reg, v: u32) {
        self.ins(enc::movw(rd, v))
    }

    pub fn movt(&mut self, rd: Reg, v: u32) {
        self.ins(enc::movt(rd, v))
    }

    /// Load any 32-bit constant: one instruction when it is an 8-bit or
    /// modified immediate (or its complement) or fits `movw`, else
    /// `movw` + `movt`. `f` is `Keep` or `Any` (movw/movt can't set flags).
    pub fn mov32(&mut self, f: Flags, rd: Reg, v: u32) {
        debug_assert!(f != Flags::Set);
        if self.mov(f, rd, Op2::Imm(v)) {
            return;
        }
        self.movw(rd, v & 0xffff);
        self.movt(rd, v >> 16);
    }

    pub fn mul(&mut self, f: Flags, rd: Reg, rn: Reg, rm: Reg) -> bool {
        let i = enc::mul(f, self.in_it(), rd, rn, rm);
        self.opt(i)
    }

    pub fn mla(&mut self, rd: Reg, rn: Reg, rm: Reg, ra: Reg) {
        self.ins(enc::mla(rd, rn, rm, ra))
    }

    pub fn mls(&mut self, rd: Reg, rn: Reg, rm: Reg, ra: Reg) {
        self.ins(enc::mls(rd, rn, rm, ra))
    }

    pub fn mull(&mut self, op: Mull, lo: Reg, hi: Reg, rn: Reg, rm: Reg) {
        self.ins(enc::mull(op, lo, hi, rn, rm))
    }

    pub fn div(&mut self, signed: bool, rd: Reg, rn: Reg, rm: Reg) {
        self.ins(enc::div(signed, rd, rn, rm))
    }

    pub fn ext(&mut self, op: Ext, rd: Reg, rm: Reg, rot: u8) -> bool {
        self.opt(enc::ext(op, rd, rm, rot))
    }

    pub fn clz(&mut self, rd: Reg, rm: Reg) {
        self.ins(enc::clz(rd, rm))
    }

    // -- memory

    pub fn ldr(&mut self, m: Mem, rt: Reg, a: Addr) -> bool {
        self.opt(enc::ldst(true, m, rt, a))
    }

    pub fn str(&mut self, m: Mem, rt: Reg, a: Addr) -> bool {
        self.opt(enc::ldst(false, m, rt, a))
    }

    pub fn ldrd(&mut self, rt: Reg, rt2: Reg, a: Addr) -> bool {
        self.opt(enc::ldst_d(true, rt, rt2, a))
    }

    pub fn strd(&mut self, rt: Reg, rt2: Reg, a: Addr) -> bool {
        self.opt(enc::ldst_d(false, rt, rt2, a))
    }

    /// `ldm`/`stm`, `ldmdb`/`stmdb` (see [`enc::ldstm`]).
    pub fn ldstm(&mut self, load: bool, db: bool, rn: Reg, list: u16, wb: bool) -> bool {
        self.opt(enc::ldstm(load, db, rn, list, wb))
    }

    pub fn push(&mut self, list: u16) -> bool {
        self.opt(enc::push(list))
    }

    pub fn pop(&mut self, list: u16) -> bool {
        self.opt(enc::pop(list))
    }

    // -- control

    pub fn bx(&mut self, rm: Reg) {
        self.ins(enc::bx(rm))
    }

    pub fn blx(&mut self, rm: Reg) {
        self.ins(enc::blx(rm))
    }

    pub fn nop(&mut self) {
        self.ins(enc::nop())
    }

    pub fn udf(&mut self, imm: u32) {
        self.ins(enc::udf(imm))
    }

    /// Open an IT block: the next `1 + then.len()` instructions are
    /// conditional (see [`enc::it`]). Label branches can't go in one.
    pub fn it(&mut self, first: Cond, then: &[bool]) {
        debug_assert!(self.it_left == 0 && then.len() <= 3 && first != Cond::Al);
        self.ins(enc::it(first, then));
        self.it_left = 1 + then.len() as u8;
    }

    // -- labels and branches

    pub fn label(&mut self) -> Label {
        self.labels.push(UNBOUND);
        Label(self.labels.len() as u32 - 1)
    }

    pub fn bind(&mut self, l: Label) {
        debug_assert!(self.labels[l.0 as usize] == UNBOUND, "label bound twice");
        self.labels[l.0 as usize] = self.items.len() as u32;
        self.item(Kind::Bind);
    }

    fn item(&mut self, kind: Kind) {
        debug_assert!(self.it_left == 0, "branch item inside an IT block");
        let at = self.buf.len() as u32;
        self.items.push(Item { at, addr: at, size: 0, kind });
    }

    /// `b label`.
    pub fn b(&mut self, l: Label) {
        self.bcond(Cond::Al, l)
    }

    /// `b<cond> label`.
    pub fn bcond(&mut self, cond: Cond, l: Label) {
        self.item(Kind::B { cond, target: l.0 })
    }

    /// `cbz rn, label` (`nz`: `cbnz`); rn must be low.
    pub fn cbz(&mut self, nz: bool, rn: Reg, l: Label) {
        debug_assert!(rn.low());
        self.item(Kind::Cbz { rn, nz, target: l.0 })
    }

    /// `tbb`/`tbh [pc, rm]` over `targets`: jumps to `targets[rm]`. The
    /// code generator bounds-checks rm first. tbb is used while every
    /// entry fits a byte, else tbh.
    pub fn table(&mut self, rm: Reg, targets: &[Label]) {
        debug_assert!(!targets.is_empty());
        let first = self.ents.len() as u32;
        self.ents.extend(targets.iter().map(|l| l.0));
        self.item(Kind::Table { rm, first, n: targets.len() as u32, half: false });
    }

    // -- symbols

    fn fixup(&mut self, rel: Rel, sym: Sym) {
        let off = self.buf.len() as u32;
        self.fixups.push(Fixup { off, rel, sym });
    }

    /// `bl sym` (R_ARM_THM_CALL).
    pub fn bl(&mut self, sym: Sym) {
        self.fixup(Rel::Call, sym);
        self.ins(enc::bl(-4)) // REL addend -4, as gas writes it
    }

    /// `b.w sym`, a tail call (R_ARM_THM_JUMP24).
    pub fn b_sym(&mut self, sym: Sym) {
        self.fixup(Rel::Jump24, sym);
        self.ins(enc::b32(Cond::Al, -4))
    }

    /// `b<cond>.w sym` (R_ARM_THM_JUMP19), e.g. a conditional tail call.
    pub fn bcond_sym(&mut self, cond: Cond, sym: Sym) {
        debug_assert!(cond != Cond::Al);
        self.fixup(Rel::Jump19, sym);
        self.ins(enc::b32(cond, -4))
    }

    /// `movw rd, #:lower16:sym+addend; movt rd, #:upper16:sym+addend`.
    /// The REL addend lives in the instructions as a signed 16-bit value
    /// (as the patched tcc reads it): an addend outside -32768..=32767
    /// emits nothing and returns false (and fails a debug assertion).
    /// Give each constant its own symbol instead of a large addend.
    pub fn mov_addr(&mut self, rd: Reg, sym: Sym, addend: i32) -> bool {
        if !(-32768..=32767).contains(&addend) {
            debug_assert!(false, "mov_addr addend {} is not a signed 16-bit value", addend);
            return false;
        }
        let a = addend as u16 as u32;
        self.fixup(Rel::MovwAbs, sym);
        self.movw(rd, a);
        self.fixup(Rel::MovtAbs, sym);
        self.movt(rd, a);
        true
    }

    // -- layout

    fn target(&self, label: u32) -> (u32, u32) {
        let idx = self.labels[label as usize];
        debug_assert!(idx != UNBOUND, "branch to an unbound label");
        (idx, self.items[idx as usize].addr)
    }

    fn table_bytes(n: u32, half: bool) -> u32 {
        if half {
            2 * n
        } else {
            (n + 1) & !1
        }
    }

    fn table_size(&self, first: u32, n: u32, half: bool) -> u32 {
        let tramps = self.ents[first as usize..(first + n) as usize]
            .iter()
            .filter(|&&e| e & TRAMP != 0)
            .count() as u32;
        4 + Self::table_bytes(n, half) + 4 * tramps
    }

    /// The smallest size >= the current one at which item `i` reaches
    /// its target, with addresses as they stand.
    fn branch_size(&self, i: usize, cond: Cond, cbz: Option<bool>, target: u32) -> u32 {
        let it = self.items[i];
        let (j, t) = self.target(target);
        let fwd = j as usize > i;
        let mut s = it.size;
        loop {
            // the target moves with our size if it follows us
            let t = if fwd { t + (s - it.size) } else { t };
            let a = it.addr;
            let off = t as i32 - (a as i32 + 4);
            let ok = match (s, cbz) {
                (0, _) => fwd && t == a,
                (2, None) => enc::b16_ok(cond, off),
                (2, Some(_)) => enc::cbz_ok(off),
                // b.w covers ±16 MiB, more than any .text
                (4, None) => cond == Cond::Al || enc::b32_ok(cond, off),
                (4, Some(_)) => enc::b16_ok(Cond::Al, t as i32 - (a as i32 + 6)),
                _ => true,
            };
            if ok {
                return s;
            }
            s += 2;
        }
    }

    /// Mark table entries that need a trampoline, switch to tbh when a
    /// byte doesn't do. Returns whether anything changed.
    fn relax_table(&mut self, i: usize) -> bool {
        let it = self.items[i];
        let (first, n, half) = match it.kind {
            Kind::Table { first, n, half, .. } => (first, n, half),
            _ => unreachable!(),
        };
        let base = it.addr + 4;
        let max = if half { 0xffff } else { 0xff };
        let mut tramp_at = base + Self::table_bytes(n, half);
        let mut need_half = false;
        let mut changed = false;
        for k in first..first + n {
            let e = self.ents[k as usize];
            let t = if e & TRAMP != 0 {
                let t = tramp_at;
                tramp_at += 4;
                t
            } else {
                let (_, t) = self.target(e);
                if t < base {
                    self.ents[k as usize] |= TRAMP;
                    changed = true;
                    continue;
                }
                t
            };
            let d = (t - base) / 2;
            if d > max {
                if !half {
                    need_half = true;
                } else if e & TRAMP == 0 {
                    self.ents[k as usize] |= TRAMP;
                    changed = true;
                }
            }
        }
        if need_half {
            if let Kind::Table { ref mut half, .. } = self.items[i].kind {
                *half = true;
            }
            changed = true;
        }
        if changed {
            let (first, n, half) = match self.items[i].kind {
                Kind::Table { first, n, half, .. } => (first, n, half),
                _ => unreachable!(),
            };
            self.items[i].size = self.table_size(first, n, half);
        }
        changed
    }

    fn assign(&mut self) {
        let mut extra = 0;
        for it in self.items.iter_mut() {
            it.addr = it.at + extra;
            extra += it.size;
        }
    }

    fn relax(&mut self) {
        for i in 0..self.items.len() {
            if let Kind::Table { first, n, half, .. } = self.items[i].kind {
                self.items[i].size = self.table_size(first, n, half);
            }
        }
        loop {
            self.assign();
            let mut changed = false;
            for i in 0..self.items.len() {
                let s = match self.items[i].kind {
                    Kind::Bind => continue,
                    Kind::B { cond, target } => self.branch_size(i, cond, None, target),
                    Kind::Cbz { nz, target, .. } => self.branch_size(i, Cond::Al, Some(nz), target),
                    Kind::Table { .. } => {
                        changed |= self.relax_table(i);
                        continue;
                    }
                };
                if s != self.items[i].size {
                    self.items[i].size = s;
                    changed = true;
                }
            }
            if !changed {
                return;
            }
        }
    }

    fn emit_item(&self, it: &Item, out: &mut Vec<u8>, data: &mut Vec<(u32, u32)>) {
        let a = it.addr as i32;
        match it.kind {
            Kind::Bind => {}
            Kind::B { cond, target } => {
                let t = self.target(target).1 as i32;
                match it.size {
                    0 => {}
                    2 => enc::b16(cond, t - (a + 4)).put(out),
                    4 => enc::b32(cond, t - (a + 4)).put(out),
                    _ => {
                        enc::b16(cond.invert(), 2).put(out);
                        enc::b32(Cond::Al, t - (a + 6)).put(out);
                    }
                }
            }
            Kind::Cbz { rn, nz, target } => {
                let t = self.target(target).1 as i32;
                match it.size {
                    0 => {}
                    2 => enc::cbz(nz, rn, t - (a + 4)).put(out),
                    4 => {
                        enc::cbz(!nz, rn, 0).put(out);
                        enc::b16(Cond::Al, t - (a + 6)).put(out);
                    }
                    _ => {
                        enc::cbz(!nz, rn, 2).put(out);
                        enc::b32(Cond::Al, t - (a + 6)).put(out);
                    }
                }
            }
            Kind::Table { rm, first, n, half } => {
                enc::tb(half, Reg::PC, rm).put(out);
                let base = it.addr + 4;
                let tb = Self::table_bytes(n, half);
                let ents = &self.ents[first as usize..(first + n) as usize];
                let mut tramp = base + tb;
                for &e in ents {
                    let t = if e & TRAMP != 0 {
                        tramp += 4;
                        tramp - 4
                    } else {
                        self.target(e).1
                    };
                    let d = (t - base) / 2;
                    if half {
                        out.extend_from_slice(&(d as u16).to_le_bytes());
                    } else {
                        out.push(d as u8);
                    }
                }
                if !half && n & 1 != 0 {
                    out.push(0);
                }
                data.push((base, base + tb));
                let mut at = (base + tb) as i32;
                for &e in ents {
                    if e & TRAMP != 0 {
                        let t = self.target(e & !TRAMP).1 as i32;
                        enc::b32(Cond::Al, t - (at + 4)).put(out);
                        at += 4;
                    }
                }
            }
        }
    }

    /// Lay out the branches and produce the function's code.
    pub fn finish(mut self) -> Code {
        debug_assert!(self.it_left == 0, "unterminated IT block");
        self.relax();
        let extra: u32 = self.items.iter().map(|i| i.size).sum();
        let mut out = Vec::with_capacity(self.buf.len() + extra as usize);
        let mut data = Vec::new();
        let mut pos = 0usize;
        for it in &self.items {
            out.extend_from_slice(&self.buf[pos..it.at as usize]);
            pos = it.at as usize;
            debug_assert_eq!(out.len() as u32, it.addr);
            self.emit_item(it, &mut out, &mut data);
        }
        out.extend_from_slice(&self.buf[pos..]);
        // fixups move by the sizes of the items before them
        let mut fixups = core::mem::take(&mut self.fixups);
        let mut k = 0;
        let mut shift = 0;
        for f in fixups.iter_mut() {
            while k < self.items.len() && self.items[k].at <= f.off {
                shift += self.items[k].size;
                k += 1;
            }
            f.off += shift;
        }
        Code { bytes: out, fixups, data }
    }
}
