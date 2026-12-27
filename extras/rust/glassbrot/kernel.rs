//! kernel.rs - the machine code: one Mandelbrot kernel for each precision,
//! and the zoom's row scaler, made with asm.rs.
//!
//! A kernel does one row of one pass: from pixel X to XEND by SX, it skips
//! pixels already known, copies a colour that four known neighbours agree
//! on, and otherwise iterates. It looks at the stop flag before each pixel,
//! so a key is answered in microseconds.
//!
//! Numbers are Q29 (z and c: 3 bits before the point, 29 after); a product's
//! high word is then Q26. z only wraps after it has escaped: from |z| < 2,
//! with c's parts within 2, each new part is under 6, and wrapped modulo 8
//! it still is 2 or more, so the next test sees it.
//!
//!     FAST  7 cycles an iteration   high words only, good to 2^-26
//!     MID  11 cycles                64-bit products, good to 2^-29
//!     DEEP about 35 cycles          z in 64 bits (Q61)
//!
//! Each runs the first 8 iterations a test at a time (most pixels outside
//! escape there), then in blocks of 8 with no branches: each |z|^2 is ORed
//! into a register, and a block that has a bit of 4 or more set is run again
//! from its start, a test at a time, to find which iteration it was.

use crate::asm::*;

pub const FAST: i32 = 0;
pub const MID: i32 = 1;
pub const DEEP: i32 = 2;

// Colours: 1 to BANDS are iteration counts, over and over.
pub const INSIDE: u32 = 0; // proven: in the cardioid or the disc, or a cycle
pub const BANDS: u32 = 254;
pub const UNDECIDED: u32 = 255; // out of iterations: more may tell

// The kernel's arguments and memory: words of the array r0 points to.
pub const STOP: usize = 0; // the address of the stop flag
pub const X: usize = 1;
pub const XEND: usize = 2;
pub const SX: usize = 3;
pub const P: usize = 4; // the pixel at X
pub const KNOWN: usize = 5; // the row's bits: known pixels
pub const CR: usize = 6; // lo, hi (Q61)
pub const DCR: usize = 8; // lo, hi: for SX pixels
pub const CI: usize = 10; // lo, hi
pub const BLOCKS: usize = 12; // the most blocks of 8 iterations
pub const GUESS: usize = 13;
pub const O1: usize = 14; // neighbours are at P +- O1 and P +- O2
pub const O2: usize = 15;
pub const FILL: usize = 16; // the preview's square: 1, 2, 4 or 8
pub const FRESH: usize = 17; // a byte a cell of 8x8: nothing in it to keep
pub const ITERS: usize = 18; // counts iterations done
pub const REDO: usize = 19; // known pixels to do again: 1 UNDECIDED, 2 INSIDE too
pub const DONE: usize = 20; // counts pixels iterated
const CNT: usize = 21;
const REF: usize = 22; // 4 words: an old z, to find cycles
const SAVE: usize = 26; // 4 words: z at the block's start
pub const MAXED: usize = 30; // counts pixels that ran out of iterations
pub const PROVEN: usize = 31; // counts pixels iterated and found inside
pub const CTX_WORDS: usize = 32;

fn at(w: usize) -> u32 {
    (w * 4) as u32
}

const FOUR: u32 = 1 << 28; // 4.0 in Q26

/// One iteration: |z|^2 tested (to `out`) or ORed into the block's bits.
/// x, y, cr, ci = r1-r4, bits r5; uses r6-r10.
fn body_fast(a: &mut Asm, test: bool, out: usize) {
    a.smmul(6, 1, 1);
    a.smmla(7, 2, 2, 6); // x^2 + y^2
    a.smmls(6, 2, 2, 6); // x^2 - y^2
    if test {
        a.cmpi(7, FOUR);
        a.b(HS, out);
    } else {
        a.h(0x433d); // orrs r5, r7
    }
    a.smmul(7, 1, 2);
    a.ops(ADD, 1, 3, 6, LSL, 3);
    a.ops(ADD, 2, 4, 7, LSL, 4);
}

fn body_mid(a: &mut Asm, test: bool, out: usize) {
    a.smmul(6, 1, 1);
    a.op(ADD, 8, 1, 2);
    a.op(SUB, 9, 1, 2);
    a.smmla(6, 2, 2, 6);
    a.smull(7, 10, 1, 2);
    a.smull(8, 9, 8, 9); // (x + y)(x - y)
    if test {
        a.cmpi(6, FOUR);
        a.b(HS, out);
    } else {
        a.h(0x4335); // orrs r5, r6
    }
    a.ops(ADD, 2, 4, 7, LSR, 28);
    a.ops(ADD, 1, 3, 8, LSR, 29);
    a.ops(ADD, 2, 2, 10, LSL, 4);
    a.ops(ADD, 1, 1, 9, LSL, 3);
}

/// x = r1:r2, y = r3:r4 (hi:lo, the low word signed), r10 = 2, bits r11;
/// uses r5-r9, r12, lr. A 64x64 product's high half is three multiplies:
/// with signed low words, lo * lo is under one unit and is left out.
fn body_deep(a: &mut Asm, test: bool, out: usize) {
    a.smull(5, 6, 1, 1);
    a.smmul(9, 1, 2);
    a.smlal(5, 6, 9, 10);
    a.smull(7, 8, 3, 3);
    a.smmul(9, 3, 4);
    a.smlal(7, 8, 9, 10);
    a.smull(12, 14, 1, 3);
    a.smmul(9, 1, 4);
    a.smmla(9, 3, 2, 9);
    a.op(ADD | S, 12, 12, 9);
    a.ops(ADC, 14, 14, 9, ASR, 31);
    a.op(ADD, 9, 6, 8);
    if test {
        a.cmpi(9, FOUR);
        a.b(HS, out);
    } else {
        a.op(ORR, 11, 11, 9);
    }
    a.op(SUB | S, 5, 5, 7);
    a.op(SBC, 6, 6, 8);
    a.ldrd(7, 8, 0, at(CR));
    a.shift(1, 6, LSL, 3);
    a.ops(ORR, 1, 1, 5, LSR, 29);
    a.ops(ADD | S, 2, 7, 5, LSL, 3);
    a.op(ADC, 1, 8, 1);
    a.ops(ADD, 1, 1, 2, LSR, 31);
    a.ldrd(7, 8, 0, at(CI));
    a.shift(3, 14, LSL, 4);
    a.ops(ORR, 3, 3, 12, LSR, 28);
    a.ops(ADD | S, 4, 7, 12, LSL, 4);
    a.op(ADC, 3, 8, 3);
    a.ops(ADD, 3, 3, 4, LSR, 31);
}

fn body(a: &mut Asm, tier: i32, test: bool, out: usize) {
    if tier == FAST {
        body_fast(a, test, out);
    } else if tier == MID {
        body_mid(a, test, out);
    } else {
        body_deep(a, test, out);
    }
}

/// The kernel: extern "C" fn(ctx) -> 1 if the stop flag ended it, else 0.
pub fn mandel(a: &mut Asm, tier: i32) {
    let deep = tier == DEEP;
    let next = a.label();
    let advance = a.label();
    let known = a.label();
    let guess = a.label();
    let compute = a.label();
    let first = a.label();
    let step = a.label();
    let blocks = a.label();
    let block = a.label();
    let escaped = a.label();
    let found = a.label();
    let maxed = a.label();
    let interior = a.label();
    let inside = a.label();
    let store = a.label();
    let done = a.label();
    let stopped = a.label();

    a.enter();
    a.align();
    a.bind(next);
    a.ldr(1, 0, at(STOP));
    a.ldr(1, 1, 0);
    a.cmpi(1, 0);
    a.b(NE, stopped);
    a.ldrd(1, 2, 0, at(X));
    a.cmp(1, 2);
    a.b(GE, done);
    a.ldrd(4, 5, 0, at(P)); // r4 the pixel, r5 the known bits
    a.shift(2, 1, LSR, 5);
    a.ldr_reg(3, 5, 2, 2);
    a.ror_reg(3, 3, 1);
    a.opi(AND | S, 15, 3, 1);
    a.b(NE, known);

    // the guess: four neighbours of one colour
    a.bind(guess);
    a.ldr(6, 0, at(GUESS));
    a.cmpi(6, 0);
    a.b(EQ, compute);
    a.ldrd(5, 6, 0, at(O1));
    a.ldrb_reg(7, 4, 5);
    a.ldrb_reg(8, 4, 6);
    a.cmp(7, 8);
    a.b(NE, compute);
    a.opi(RSB, 5, 5, 0);
    a.opi(RSB, 6, 6, 0);
    a.ldrb_reg(8, 4, 5);
    a.cmp(7, 8);
    a.b(NE, compute);
    a.ldrb_reg(8, 4, 6);
    a.cmp(7, 8);
    a.b(EQ, store);
    a.b(AL, compute);

    a.bind(known);
    a.ldr(6, 0, at(REDO));
    a.cmpi(6, 0);
    a.b(EQ, advance);
    a.ldrb(7, 4, 0);
    a.cmpi(7, UNDECIDED);
    a.b(EQ, guess);
    a.cmpi(6, 2);
    a.b(NE, advance);
    a.cmpi(7, INSIDE);
    a.b(EQ, guess);
    a.b(AL, advance);

    // c, and what needs no iterating
    a.bind(compute);
    a.ldr(6, 0, at(DONE));
    a.opi(ADD, 6, 6, 1);
    a.str(6, 0, at(DONE));
    a.ldr(3, 0, at(CR + 1));
    a.ldr(4, 0, at(CI + 1));
    a.opi(ADD | S, 6, 3, 1 << 30);
    a.b(MI, first); // |cr| >= 2
    a.opi(ADD | S, 6, 4, 1 << 30);
    a.b(MI, first);
    a.smmul(8, 4, 4); // ci^2, Q26
    // the period-2 disc: (cr + 1)^2 + ci^2 < 1/16
    a.opi(ADD, 6, 3, 1 << 29);
    a.smmla(6, 6, 6, 8);
    a.cmpi(6, (1 << 22) - (1 << 15));
    a.b(LT, inside);
    // the cardioid: q = (cr - 1/4)^2 + ci^2, q (q + cr - 1/4) < ci^2 / 4
    a.opi(SUB, 6, 3, 1 << 27);
    a.smmla(7, 6, 6, 8);
    let iterate = a.label();
    a.cmpi(7, 1 << 27);
    a.b(GE, iterate);
    a.shift(7, 7, LSL, 3); // Q29
    a.op(ADD, 6, 6, 7);
    a.smmul(6, 6, 7);
    a.opi(ADD, 6, 6, 64); // short of the edge, by more than the rounding
    a.ops(SUB | S, 15, 6, 8, ASR, 2);
    a.b(LT, inside);

    // z = c, no cycle seen; n in lr (DEEP: r11)
    a.bind(iterate);
    let n = if deep { 11 } else { 14 };
    if deep {
        a.ldrd(2, 1, 0, at(CR));
        a.ops(ADD, 1, 1, 2, LSR, 31);
        a.ldrd(4, 3, 0, at(CI));
        a.ops(ADD, 3, 3, 4, LSR, 31);
        a.movw(10, 2);
    } else {
        a.mov(1, 3);
        a.mov(2, 4);
    }
    a.movw(6, 0x7fff);
    a.shift(6, 6, LSL, 16);
    a.str(6, 0, at(REF));
    a.movw(n, 1);

    a.align();
    a.bind(step);
    body(a, tier, true, found);
    a.opi(ADD, n, n, 1);
    a.cmpi(n, 9); // only the first time: a replay starts at 9 or more
    a.b(NE, step);

    a.bind(blocks);
    // blocks left: lr (DEEP: CNT, then r12)
    if deep {
        a.ldr(12, 0, at(BLOCKS));
        a.str(12, 0, at(CNT));
        a.movw(11, 0);
    } else {
        a.ldr(14, 0, at(BLOCKS));
        a.movw(5, 0);
    }
    a.align();
    a.bind(block);
    if deep {
        a.strd(1, 2, 0, at(SAVE));
        a.strd(3, 4, 0, at(SAVE + 2));
    } else {
        a.mov(11, 1);
        a.mov(12, 2);
    }
    let mut i = 0;
    while i < 8 {
        body(a, tier, false, 0);
        i += 1;
    }
    let bits = if deep { 11 } else { 5 };
    a.opi(AND | S, 15, bits, 0xf000_0000);
    a.b(NE, escaped);
    let left = if deep { 12 } else { 14 };
    if deep {
        a.ldr(12, 0, at(CNT));
    }
    a.opi(SUB | S, left, left, 1);
    a.b(EQ, maxed);
    // z where it was some blocks ago: it is in a cycle, for ever
    let nocycle = a.label();
    let noref = a.label();
    a.ldrd(6, 7, 0, at(REF));
    a.cmp(6, 1);
    a.b(NE, nocycle);
    a.cmp(7, 2);
    a.b(NE, nocycle);
    if deep {
        a.ldrd(6, 7, 0, at(REF + 2));
        a.cmp(6, 3);
        a.b(NE, nocycle);
        a.cmp(7, 4);
        a.b(NE, nocycle);
    }
    a.b(AL, interior);
    a.bind(nocycle);
    // a new one to look for after 1, 2, 4, 8.. blocks: a cycle of any length
    // is found in time
    a.ldr(6, 0, at(BLOCKS));
    a.op(SUB, 6, 6, left);
    a.opi(SUB, 7, 6, 1);
    a.op(AND | S, 15, 6, 7);
    a.b(NE, noref);
    a.strd(1, 2, 0, at(REF));
    if deep {
        a.strd(3, 4, 0, at(REF + 2));
    }
    a.bind(noref);
    if deep {
        a.str(12, 0, at(CNT));
    }
    a.b(AL, block);

    // the block again, a test at a time
    a.bind(escaped);
    if deep {
        a.ldrd(1, 2, 0, at(SAVE));
        a.ldrd(3, 4, 0, at(SAVE + 2));
        a.ldr(12, 0, at(CNT));
    } else {
        a.mov(1, 11);
        a.mov(2, 12);
    }
    a.ldr(6, 0, at(BLOCKS));
    a.op(SUB, 6, 6, left);
    a.shift(6, 6, LSL, 3);
    a.opi(ADD, n, 6, 9);
    a.b(AL, step);

    a.bind(first);
    a.movw(n, 1);
    a.bind(found);
    a.ldr(6, 0, at(ITERS));
    a.op(ADD, 6, 6, n);
    a.str(6, 0, at(ITERS));
    a.movw(6, BANDS);
    a.udiv(8, n, 6);
    a.mls(7, 8, 6, n);
    a.opi(ADD, 7, 7, 1);
    a.b(AL, store);

    a.bind(maxed);
    a.ldr(6, 0, at(ITERS));
    a.ldr(7, 0, at(BLOCKS));
    a.ops(ADD, 6, 6, 7, LSL, 3);
    a.str(6, 0, at(ITERS));
    a.ldr(6, 0, at(MAXED));
    a.opi(ADD, 6, 6, 1);
    a.str(6, 0, at(MAXED));
    a.movw(7, UNDECIDED);
    a.b(AL, store);

    a.bind(interior);
    a.ldr(6, 0, at(BLOCKS));
    a.op(SUB, 6, 6, left);
    a.ldr(7, 0, at(ITERS));
    a.ops(ADD, 7, 7, 6, LSL, 3);
    a.str(7, 0, at(ITERS));
    if tier == FAST {
        // rounded this much, an orbit near the edge can fall into a cycle
        // that isn't one: left for MID to tell
        a.ldr(6, 0, at(MAXED));
        a.opi(ADD, 6, 6, 1);
        a.str(6, 0, at(MAXED));
        a.movw(7, UNDECIDED);
        a.b(AL, store);
    }
    a.bind(inside);
    a.ldr(6, 0, at(PROVEN));
    a.opi(ADD, 6, 6, 1);
    a.str(6, 0, at(PROVEN));
    a.movw(7, INSIDE);

    // the colour r7 at the pixel, and known
    a.bind(store);
    a.ldr(1, 0, at(X));
    a.ldrd(4, 5, 0, at(P));
    a.strb(7, 4, 0);
    a.shift(2, 1, LSR, 5);
    a.opi(AND, 3, 1, 31);
    a.movw(6, 1);
    a.lsl_reg(6, 6, 3);
    a.ldr_reg(3, 5, 2, 2);
    a.op(ORR, 3, 3, 6);
    a.str_reg(3, 5, 2, 2);
    // the preview: its square, where there is nothing better
    a.ldrd(5, 6, 0, at(FILL));
    a.cmpi(5, 1);
    a.b(EQ, advance);
    a.shift(2, 1, LSR, 3);
    a.ldrb_reg(3, 6, 2);
    a.cmpi(3, 0);
    a.b(EQ, advance);
    a.ops(ORR, 7, 7, 7, LSL, 8);
    a.ops(ORR, 7, 7, 7, LSL, 16);
    let row = a.label();
    let four = a.label();
    let two = a.label();
    let rowend = a.label();
    a.mov(3, 5);
    a.bind(row);
    a.cmpi(5, 4);
    a.b(EQ, four);
    a.b(LT, two);
    a.str(7, 4, 4);
    a.bind(four);
    a.str(7, 4, 0);
    a.b(AL, rowend);
    a.bind(two);
    a.strh(7, 4, 0);
    a.bind(rowend);
    a.opi(ADD, 4, 4, 320);
    a.opi(SUB | S, 3, 3, 1);
    a.b(NE, row);

    a.bind(advance);
    a.ldr(3, 0, at(SX));
    a.ldr(1, 0, at(X));
    a.op(ADD, 1, 1, 3);
    a.str(1, 0, at(X));
    a.ldr(4, 0, at(P));
    a.op(ADD, 4, 4, 3);
    a.str(4, 0, at(P));
    a.ldrd(5, 6, 0, at(CR));
    a.ldrd(7, 8, 0, at(DCR));
    a.op(ADD | S, 5, 5, 7);
    a.op(ADC, 6, 6, 8);
    a.strd(5, 6, 0, at(CR));
    a.b(AL, next);

    a.bind(done);
    a.movw(0, 0);
    a.leave();
    a.bind(stopped);
    a.movw(0, 1);
    a.leave();
}

/// The zoom's row: extern "C" fn(args), args = to, from, u, du, count.
/// count pixels (a multiple of 4), each from[u >> 16], u += du.
pub fn scale(a: &mut Asm) {
    let top = a.label();
    a.enter();
    a.ldrd(1, 2, 0, 0);
    a.ldrd(3, 4, 0, 8);
    a.ldr(5, 0, 16);
    a.align();
    a.bind(top);
    let mut i = 6;
    while i < 10 {
        a.shift(i, 3, LSR, 16);
        a.op(ADD, 3, 3, 4);
        a.ldrb_reg(i, 2, i);
        i += 1;
    }
    a.ops(ORR, 6, 6, 7, LSL, 8);
    a.ops(ORR, 8, 8, 9, LSL, 8);
    a.ops(ORR, 6, 6, 8, LSL, 16);
    a.str(6, 1, 0);
    a.opi(ADD, 1, 1, 4);
    a.opi(SUB | S, 5, 5, 4);
    a.b(NE, top);
    a.leave();
}
