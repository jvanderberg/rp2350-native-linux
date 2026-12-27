//! asm.rs - a small Thumb-2 assembler, run at start-up. tinyrust has no
//! asm!, and its own code for a 64-bit multiply is hundreds of times slower
//! than the instruction, so kernel.rs writes its machine code with this.
//! Every instruction is the 32-bit (wide) form unless it says otherwise.

pub const EQ: u32 = 0;
pub const NE: u32 = 1;
pub const HS: u32 = 2;
pub const MI: u32 = 4;
pub const GE: u32 = 10;
pub const LT: u32 = 11;
pub const AL: u32 = 14;

pub const LSL: u32 = 0;
pub const LSR: u32 = 1;
pub const ASR: u32 = 2;

// data-processing opcodes, for op() and opi(); add S for the flags
pub const AND: u32 = 0xea00;
pub const ORR: u32 = 0xea40;
pub const ADD: u32 = 0xeb00;
pub const ADC: u32 = 0xeb40;
pub const SBC: u32 = 0xeb60;
pub const SUB: u32 = 0xeba0;
pub const RSB: u32 = 0xebc0;
pub const S: u32 = 0x10;

pub struct Asm {
    pub code: Vec<u16>,
    labels: Vec<i32>,
    fix_at: Vec<usize>,
    fix_cond: Vec<u32>,
    fix_label: Vec<usize>,
}

impl Asm {
    pub fn new() -> Asm {
        Asm {
            code: Vec::with_capacity(4096),
            labels: Vec::new(),
            fix_at: Vec::new(),
            fix_cond: Vec::new(),
            fix_label: Vec::new(),
        }
    }

    pub fn h(&mut self, a: u32) {
        self.code.push(a as u16);
    }

    pub fn w(&mut self, a: u32, b: u32) {
        self.code.push(a as u16);
        self.code.push(b as u16);
    }

    // ---- labels and branches ----

    pub fn label(&mut self) -> usize {
        self.labels.push(-1);
        self.labels.len() - 1
    }

    pub fn bind(&mut self, l: usize) {
        self.labels[l] = self.code.len() as i32;
    }

    /// An 8-byte boundary, for a loop's top.
    pub fn align(&mut self) {
        while self.code.len() & 3 != 0 {
            self.h(0xbf00);
        }
    }

    pub fn b(&mut self, cond: u32, l: usize) {
        self.fix_at.push(self.code.len());
        self.fix_cond.push(cond);
        self.fix_label.push(l);
        self.w(0, 0);
    }

    /// Fills in the branches.
    pub fn finish(&mut self) {
        let mut i = 0;
        while i < self.fix_at.len() {
            let at = self.fix_at[i];
            let to = self.labels[self.fix_label[i]];
            assert!(to >= 0);
            let off = ((to - at as i32 - 2) * 2) as u32;
            let s = (off >> 31) & 1;
            let c = self.fix_cond[i];
            if c == AL {
                let j1 = ((off >> 23) & 1) ^ s ^ 1;
                let j2 = ((off >> 22) & 1) ^ s ^ 1;
                self.code[at] = (0xf000 | s << 10 | ((off >> 12) & 0x3ff)) as u16;
                self.code[at + 1] = (0x9000 | j1 << 13 | j2 << 11 | ((off >> 1) & 0x7ff)) as u16;
            } else {
                let j1 = (off >> 18) & 1;
                let j2 = (off >> 19) & 1;
                self.code[at] = (0xf000 | s << 10 | c << 6 | ((off >> 12) & 0x3f)) as u16;
                self.code[at + 1] = (0x8000 | j1 << 13 | j2 << 11 | ((off >> 1) & 0x7ff)) as u16;
            }
            i += 1;
        }
    }

    // ---- data processing ----

    /// d = n OP (m SHIFT by)
    pub fn ops(&mut self, op: u32, d: u32, n: u32, m: u32, shift: u32, by: u32) {
        self.w(op | n, (by >> 2) << 12 | d << 8 | (by & 3) << 6 | shift << 4 | m);
    }

    pub fn op(&mut self, op: u32, d: u32, n: u32, m: u32) {
        self.ops(op, d, n, m, LSL, 0);
    }

    /// d = n OP v; v is 0-255, or 8 bits shifted left
    pub fn opi(&mut self, op: u32, d: u32, n: u32, v: u32) {
        let imm = if v < 256 {
            v
        } else {
            let lz = v.leading_zeros();
            let b = v >> (24 - lz);
            assert!(b << (24 - lz) == v);
            (8 + lz) << 7 | (b & 0x7f)
        };
        // the immediate form of 0xeaXX is 0xf0XX
        let base = op - 0xea00 + 0xf000;
        self.w(base | (imm >> 11) << 10 | n, ((imm >> 8) & 7) << 12 | d << 8 | (imm & 0xff));
    }

    pub fn cmp(&mut self, n: u32, m: u32) {
        self.op(SUB | S, 15, n, m);
    }

    pub fn cmpi(&mut self, n: u32, v: u32) {
        self.opi(SUB | S, 15, n, v);
    }

    pub fn mov(&mut self, d: u32, m: u32) {
        self.op(ORR, d, 15, m);
    }

    pub fn shift(&mut self, d: u32, m: u32, shift: u32, by: u32) {
        self.ops(ORR, d, 15, m, shift, by);
    }

    pub fn movw(&mut self, d: u32, v: u32) {
        self.w(0xf240 | ((v >> 11) & 1) << 10 | v >> 12, ((v >> 8) & 7) << 12 | d << 8 | (v & 0xff));
    }

    /// d = m << (n & 31), for n below 256
    pub fn lsl_reg(&mut self, d: u32, m: u32, n: u32) {
        self.w(0xfa00 | m, 0xf000 | d << 8 | n);
    }

    pub fn ror_reg(&mut self, d: u32, m: u32, n: u32) {
        self.w(0xfa60 | m, 0xf000 | d << 8 | n);
    }

    // ---- multiplies: one cycle each on the M33 ----

    /// hi:lo = n * m, signed
    pub fn smull(&mut self, lo: u32, hi: u32, n: u32, m: u32) {
        self.w(0xfb80 | n, lo << 12 | hi << 8 | m);
    }

    /// hi:lo += n * m
    pub fn smlal(&mut self, lo: u32, hi: u32, n: u32, m: u32) {
        self.w(0xfbc0 | n, lo << 12 | hi << 8 | m);
    }

    /// d = (n * m) >> 32, rounded (smmulr): as fast as cutting it off, and a
    /// long orbit's errors then average out
    pub fn smmul(&mut self, d: u32, n: u32, m: u32) {
        self.w(0xfb50 | n, 0xf010 | d << 8 | m);
    }

    /// d = a + ((n * m) >> 32)
    pub fn smmla(&mut self, d: u32, n: u32, m: u32, a: u32) {
        self.w(0xfb50 | n, a << 12 | d << 8 | 0x10 | m);
    }

    /// d = (a:0 - n * m) >> 32
    pub fn smmls(&mut self, d: u32, n: u32, m: u32, a: u32) {
        self.w(0xfb60 | n, a << 12 | d << 8 | 0x10 | m);
    }

    /// d = a - n * m
    pub fn mls(&mut self, d: u32, n: u32, m: u32, a: u32) {
        self.w(0xfb00 | n, a << 12 | d << 8 | 0x10 | m);
    }

    pub fn udiv(&mut self, d: u32, n: u32, m: u32) {
        self.w(0xfbb0 | n, 0xf0f0 | d << 8 | m);
    }

    // ---- memory ----

    pub fn ldr(&mut self, t: u32, n: u32, off: u32) {
        self.w(0xf8d0 | n, t << 12 | off);
    }

    pub fn str(&mut self, t: u32, n: u32, off: u32) {
        self.w(0xf8c0 | n, t << 12 | off);
    }

    pub fn ldrd(&mut self, t: u32, t2: u32, n: u32, off: u32) {
        self.w(0xe9d0 | n, t << 12 | t2 << 8 | off >> 2);
    }

    pub fn strd(&mut self, t: u32, t2: u32, n: u32, off: u32) {
        self.w(0xe9c0 | n, t << 12 | t2 << 8 | off >> 2);
    }

    /// t = the word at n + (m << by)
    pub fn ldr_reg(&mut self, t: u32, n: u32, m: u32, by: u32) {
        self.w(0xf850 | n, t << 12 | by << 4 | m);
    }

    pub fn str_reg(&mut self, t: u32, n: u32, m: u32, by: u32) {
        self.w(0xf840 | n, t << 12 | by << 4 | m);
    }

    pub fn ldrb_reg(&mut self, t: u32, n: u32, m: u32) {
        self.w(0xf810 | n, t << 12 | m);
    }

    pub fn ldrb(&mut self, t: u32, n: u32, off: u32) {
        self.w(0xf890 | n, t << 12 | off);
    }

    pub fn strb(&mut self, t: u32, n: u32, off: u32) {
        self.w(0xf880 | n, t << 12 | off);
    }

    pub fn strh(&mut self, t: u32, n: u32, off: u32) {
        self.w(0xf8a0 | n, t << 12 | off);
    }

    // ---- the ends of a function: extern "C" fn(*mut i32) -> i32 ----

    pub fn enter(&mut self) {
        self.w(0xe92d, 0x4ff0); // push {r4-r11, lr}
    }

    pub fn leave(&mut self) {
        self.w(0xe8bd, 0x8ff0); // pop {r4-r11, pc}
    }
}
