//! The encoder against GNU as: every case is assembled from text by
//! `arm-none-eabi-as -mthumb -march=armv7-m` and the bytes compared.
//! Gas picks the narrowest encoding of an unqualified mnemonic, so a
//! match checks both the encoding and the choice of the 16-bit form.
//! Run with `--nocapture` to see the counts.

use super::asm::{Asm, Label};
use super::enc::{self, Addr, Dp, Ext, Mem, Mull, Test};
use super::{Cond, Flags, Ins, Op2, Reg, Shift, ShiftKind};
use crate::codegen::testutil::{gas, scratch, skip_without, Elf};

const NAMES: [&str; 16] = [
    "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "sp", "lr", "pc",
];
const CONDS: [&str; 15] = [
    "eq", "ne", "hs", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "",
];

fn r(x: Reg) -> &'static str {
    NAMES[x.0 as usize]
}

fn bytes(i: Ins) -> Vec<u8> {
    let mut v = Vec::new();
    i.put(&mut v);
    v
}

fn shtext(sh: Shift) -> String {
    if sh.is_none() {
        return String::new();
    }
    let k = ["lsl", "lsr", "asr", "ror"][sh.kind as usize];
    format!(", {} #{}", k, sh.amt)
}

fn s(f: Flags) -> &'static str {
    if f == Flags::Set {
        "s"
    } else {
        ""
    }
}

/// Cases accepted by our encoder, and texts we reject (gas must too).
#[derive(Default)]
struct Cases {
    ok: Vec<(String, Vec<u8>)>,
    rejected: Vec<String>,
}

impl Cases {
    fn add(&mut self, text: String, i: Option<Ins>) {
        match i {
            Some(i) => self.ok.push((text, bytes(i))),
            None => self.rejected.push(text),
        }
    }

    fn add_bytes(&mut self, text: String, b: Vec<u8>) {
        self.ok.push((text, b))
    }
}

/// Assemble the cases, one label before each, and compare each case's
/// bytes; then check that gas rejects every text we reject.
fn check(name: &str, cases: &Cases) {
    if skip_without("as") {
        return;
    }
    let dir = scratch(name);
    let mut src = String::new();
    for (i, (t, _)) in cases.ok.iter().enumerate() {
        src.push_str(&format!("c{}:\n\t{}\n", i, t));
    }
    src.push_str(&format!("c{}:\n", cases.ok.len()));
    let obj = gas(&dir, "ok", &src).unwrap_or_else(|e| panic!("{}: gas failed:\n{}", name, e));
    let elf = Elf::parse(&obj);
    let text = elf.section(".text");
    let syms = elf.symbols();
    let mut bad = Vec::new();
    for (i, (t, ours)) in cases.ok.iter().enumerate() {
        let a = syms[&format!("c{}", i)].0 as usize;
        let b = syms[&format!("c{}", i + 1)].0 as usize;
        if &text[a..b] != ours.as_slice() {
            bad.push(format!("  {:<40} ours {:02x?} gas {:02x?}", t.replace('\n', "; "), ours, &text[a..b]));
        }
    }
    // gas must reject what we reject: one error per line
    let mut accepted = Vec::new();
    if !cases.rejected.is_empty() {
        let src: String = cases.rejected.iter().map(|t| format!("\t{}\n", t)).collect();
        let err = match gas(&dir, "rej", &src) {
            Ok(_) => String::new(),
            Err(e) => e,
        };
        for (i, t) in cases.rejected.iter().enumerate() {
            // the prelude is 3 lines; case i is on line 4 + i
            if !err.contains(&format!(".s:{}: Error", 4 + i)) {
                accepted.push(format!("  {}", t));
            }
        }
    }
    eprintln!(
        "{}: {} cases match gas, {} rejected by both",
        name,
        cases.ok.len() - bad.len(),
        cases.rejected.len() - accepted.len()
    );
    if !bad.is_empty() || !accepted.is_empty() {
        let n = bad.len();
        bad.truncate(40);
        let m = accepted.len();
        accepted.truncate(20);
        panic!(
            "{}: {} mismatches:\n{}\n{} texts gas accepts but we reject:\n{}",
            name,
            n,
            bad.join("\n"),
            m,
            accepted.join("\n")
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

const DPS: [(Dp, &str); 10] = [
    (Dp::And, "and"),
    (Dp::Bic, "bic"),
    (Dp::Orr, "orr"),
    (Dp::Orn, "orn"),
    (Dp::Eor, "eor"),
    (Dp::Add, "add"),
    (Dp::Adc, "adc"),
    (Dp::Sbc, "sbc"),
    (Dp::Sub, "sub"),
    (Dp::Rsb, "rsb"),
];

const REGS: [Reg; 6] = [Reg::R0, Reg::R1, Reg::R7, Reg::R8, Reg::R12, Reg::LR];

const SHIFTS: [Shift; 5] = [
    Shift::NONE,
    Shift { kind: ShiftKind::Lsl, amt: 1 },
    Shift { kind: ShiftKind::Lsr, amt: 32 },
    Shift { kind: ShiftKind::Asr, amt: 5 },
    Shift { kind: ShiftKind::Ror, amt: 31 },
];

fn imms() -> Vec<u32> {
    let mut v = vec![
        0, 1, 4, 7, 8, 31, 100, 255, 256, 257, 0x1fe, 0x3fc, 0x400, 508, 512, 1020, 1024, 4092, 4095, 4096,
        0xab00ab, 0xab00ab00, 0xabababab, 0x00ff00ff, 0x80000000, 0xff000000, 0x7f800000, 0x3fc00, 0xfffffff9,
        0xffffff01, 0xffffff00, 0xfffff001, 0xfffff000, 0xfffffe04, 0xffffffff, 0x12345678, 0xfffe, 0x10001,
        0xffff0000, 0x55555555, 0xfffffc04, 0xff00ff00, 0x00ab00ab, 0xfffffffc, 0xfffffe00,
    ];
    for x in [0x80u32, 0xab, 0xff] {
        for n in [8, 9, 15, 23, 24, 31] {
            v.push(x.rotate_right(n));
        }
    }
    v
}

#[test]
fn gas_dp_reg() {
    let mut c = Cases::default();
    for &(op, name) in &DPS {
        for f in [Flags::Set, Flags::Keep] {
            for &rd in &REGS {
                for &rn in &REGS {
                    for &rm in &REGS {
                        for &sh in &SHIFTS {
                            if sh != Shift::NONE && (rd != rn || rn == rm) {
                                continue; // fewer shifted cases
                            }
                            let t = format!("{}{} {}, {}, {}{}", name, s(f), r(rd), r(rn), r(rm), shtext(sh));
                            c.add(t, enc::dp(op, f, false, rd, rn, Op2::Reg(rm, sh)));
                        }
                    }
                }
            }
        }
    }
    // in an IT block the 16-bit forms keep the flags
    for &(op, name) in &DPS {
        for f in [Flags::Set, Flags::Keep] {
            for (rd, rn, rm) in [(Reg::R0, Reg::R0, Reg::R1), (Reg::R0, Reg::R1, Reg::R2), (Reg::R0, Reg::R1, Reg::R0)] {
                let mut b = bytes(enc::it(Cond::Ne, &[]));
                b.extend(bytes(enc::dp(op, f, true, rd, rn, Op2::r(rm)).unwrap()));
                c.add_bytes(format!("it ne\n\t{}{}ne {}, {}, {}", name, s(f), r(rd), r(rn), r(rm)), b);
            }
        }
    }
    // add with sp
    for (rd, rn, rm) in [(Reg::SP, Reg::SP, Reg::R0), (Reg::R0, Reg::SP, Reg::R0), (Reg::R0, Reg::R0, Reg::SP), (Reg::R8, Reg::SP, Reg::R8)] {
        c.add(format!("add {}, {}, {}", r(rd), r(rn), r(rm)), enc::dp(Dp::Add, Flags::Keep, false, rd, rn, Op2::r(rm)));
    }
    check("dp_reg", &c);
}

#[test]
fn gas_dp_imm() {
    let mut c = Cases::default();
    let pairs = [
        (Reg::R0, Reg::R0),
        (Reg::R0, Reg::R1),
        (Reg::R7, Reg::R7),
        (Reg::R1, Reg::R7),
        (Reg::R8, Reg::R8),
        (Reg::R8, Reg::R0),
        (Reg::R0, Reg::R8),
        (Reg::R12, Reg::LR),
    ];
    let sp_pairs = [(Reg::SP, Reg::SP), (Reg::R0, Reg::SP), (Reg::R7, Reg::SP), (Reg::R8, Reg::SP)];
    for &(op, name) in &DPS {
        for f in [Flags::Set, Flags::Keep] {
            for v in imms() {
                for &(rd, rn) in pairs.iter().chain(sp_pairs.iter()) {
                    if rn == Reg::SP && !(op == Dp::Add || op == Dp::Sub) {
                        continue;
                    }
                    if rn == Reg::SP && f == Flags::Set && rd == Reg::SP {
                        continue; // gas takes "adds sp, sp" but it's unused
                    }
                    let i = enc::dp(op, f, false, rd, rn, Op2::Imm(v));
                    let flipped = matches!(i, Some(Ins::N(_))) && matches!(op, Dp::Add | Dp::Sub) && v > 0x7fff_ffff;
                    let t = if flipped {
                        // ours: add #-k as the 16-bit sub #k (same flags); gas stays 32-bit
                        let n = if op == Dp::Add { "sub" } else { "add" };
                        format!("{}{} {}, {}, #0x{:x}", n, s(f), r(rd), r(rn), v.wrapping_neg())
                    } else {
                        format!("{}{} {}, {}, #0x{:x}", name, s(f), r(rd), r(rn), v)
                    };
                    c.add(t, i);
                }
            }
        }
    }
    for f in [Flags::Set, Flags::Keep] {
        for v in [0u32, 1, 7, 8, 255, 256, 0xffffffff, 4095] {
            let mut b = bytes(enc::it(Cond::Eq, &[]));
            match enc::dp(Dp::Add, f, true, Reg::R0, Reg::R0, Op2::Imm(v)) {
                Some(i) => b.extend(bytes(i)),
                None => continue,
            }
            // gas picks addw by itself only outside IT blocks
            let w = if b.len() == 6 && b[3] & 0xfb == 0xf2 { "w" } else { "" };
            if b.len() == 4 && v > 0x7fff_ffff {
                c.add_bytes(format!("it eq\n\tsub{}eq r0, r0, #0x{:x}", s(f), v.wrapping_neg()), b);
                continue;
            }
            c.add_bytes(format!("it eq\n\tadd{}{}eq r0, r0, #0x{:x}", s(f), w, v), b);
        }
    }
    check("dp_imm", &c);
}

#[test]
fn gas_mov_mvn() {
    let mut c = Cases::default();
    let rds = [Reg::R0, Reg::R7, Reg::R8, Reg::R12, Reg::LR];
    for f in [Flags::Set, Flags::Keep] {
        for &rd in &rds {
            for v in imms().into_iter().chain([0xffff, 0x1234, 0xabcd, 0x10000, 0xfffe0001]) {
                c.add(format!("mov{} {}, #0x{:x}", s(f), r(rd), v), enc::mov(f, false, rd, Op2::Imm(v)));
                if enc::t2_imm(v).is_some() {
                    c.add(format!("mvn{} {}, #0x{:x}", s(f), r(rd), v), enc::mvn(f, false, rd, Op2::Imm(v)));
                } else {
                    // ours: mvn #v as mov #~v when that is shorter or the only form
                    c.add(format!("mov{} {}, #0x{:x}", s(f), r(rd), !v), enc::mvn(f, false, rd, Op2::Imm(v)));
                }
            }
            for &rm in &REGS {
                c.add(format!("mov{} {}, {}", s(f), r(rd), r(rm)), enc::mov(f, false, rd, Op2::r(rm)));
                for &sh in &SHIFTS {
                    c.add(format!("mvn{} {}, {}{}", s(f), r(rd), r(rm), shtext(sh)), enc::mvn(f, false, rd, Op2::Reg(rm, sh)));
                }
            }
        }
    }
    for (rd, rm) in [(Reg::SP, Reg::R0), (Reg::R0, Reg::SP), (Reg::SP, Reg::R8), (Reg::R8, Reg::SP)] {
        c.add(format!("mov {}, {}", r(rd), r(rm)), enc::mov(Flags::Keep, false, rd, Op2::r(rm)));
    }
    for v in [0u32, 0xffff, 0x1234, 0x8000] {
        for &rd in &rds {
            c.add(format!("movw {}, #0x{:x}", r(rd), v), Some(enc::movw(rd, v)));
            c.add(format!("movt {}, #0x{:x}", r(rd), v), Some(enc::movt(rd, v)));
        }
    }
    // mov in an IT block
    for (f, t) in [(Flags::Keep, "moveq"), (Flags::Set, "movseq")] {
        let mut b = bytes(enc::it(Cond::Eq, &[]));
        b.extend(bytes(enc::mov(f, true, Reg::R0, Op2::Imm(5)).unwrap()));
        c.add_bytes(format!("it eq\n\t{} r0, #5", t), b);
        let mut b = bytes(enc::it(Cond::Eq, &[]));
        b.extend(bytes(enc::mov(f, true, Reg::R0, Op2::r(Reg::R1)).unwrap()));
        c.add_bytes(format!("it eq\n\t{} r0, r1", t), b);
    }
    check("mov_mvn", &c);
}

#[test]
fn gas_shift() {
    let mut c = Cases::default();
    let kinds = [
        (ShiftKind::Lsl, "lsl", [1u8, 5, 31]),
        (ShiftKind::Lsr, "lsr", [1, 16, 32]),
        (ShiftKind::Asr, "asr", [1, 31, 32]),
        (ShiftKind::Ror, "ror", [1, 8, 31]),
    ];
    let pairs = [(Reg::R0, Reg::R1), (Reg::R0, Reg::R0), (Reg::R7, Reg::R2), (Reg::R8, Reg::R1), (Reg::R0, Reg::R8), (Reg::LR, Reg::R12)];
    for &(k, name, amts) in &kinds {
        for f in [Flags::Set, Flags::Keep] {
            for &(rd, rm) in &pairs {
                for &n in &amts {
                    c.add(format!("{}{} {}, {}, #{}", name, s(f), r(rd), r(rm), n), enc::shift(k, f, false, rd, rm, n));
                }
                c.add(format!("{}{} {}, {}, #33", name, s(f), r(rd), r(rm)), enc::shift(k, f, false, rd, rm, 33));
            }
            for (rd, rn, rm) in [(Reg::R0, Reg::R0, Reg::R1), (Reg::R0, Reg::R1, Reg::R2), (Reg::R7, Reg::R7, Reg::R6), (Reg::R8, Reg::R8, Reg::R1), (Reg::R0, Reg::R0, Reg::R8)] {
                c.add(format!("{}{} {}, {}, {}", name, s(f), r(rd), r(rn), r(rm)), Some(enc::shift_reg(k, f, false, rd, rn, rm)));
            }
        }
    }
    check("shift", &c);
}

#[test]
fn gas_test_ops() {
    let mut c = Cases::default();
    let ops = [(Test::Tst, "tst"), (Test::Teq, "teq"), (Test::Cmn, "cmn"), (Test::Cmp, "cmp")];
    for &(op, name) in &ops {
        for rn in [Reg::R0, Reg::R7, Reg::R8, Reg::LR] {
            for v in imms() {
                let i = enc::test(op, rn, Op2::Imm(v));
                if op == Test::Cmn && i.map(|i| i.len()) == Some(2) {
                    // ours: cmn #-k as the 16-bit cmp #k (same flags); gas keeps cmn.w
                    c.add(format!("cmp {}, #0x{:x}", r(rn), v.wrapping_neg()), i);
                    continue;
                }
                c.add(format!("{} {}, #0x{:x}", name, r(rn), v), i);
            }
            for rm in [Reg::R0, Reg::R1, Reg::R8, Reg::LR] {
                for &sh in &SHIFTS {
                    c.add(format!("{} {}, {}{}", name, r(rn), r(rm), shtext(sh)), enc::test(op, rn, Op2::Reg(rm, sh)));
                }
            }
        }
    }
    c.add("cmp sp, r0".into(), enc::test(Test::Cmp, Reg::SP, Op2::r(Reg::R0)));
    check("test_ops", &c);
}

#[test]
fn gas_mul_div_ext() {
    let mut c = Cases::default();
    for f in [Flags::Set, Flags::Keep] {
        for (rd, rn, rm) in [
            (Reg::R0, Reg::R1, Reg::R0),
            (Reg::R0, Reg::R0, Reg::R1),
            (Reg::R0, Reg::R1, Reg::R2),
            (Reg::R8, Reg::R1, Reg::R8),
            (Reg::R3, Reg::R3, Reg::R3),
            (Reg::R12, Reg::LR, Reg::R9),
        ] {
            c.add(format!("mul{} {}, {}, {}", s(f), r(rd), r(rn), r(rm)), enc::mul(f, false, rd, rn, rm));
        }
    }
    let quads = [(Reg::R0, Reg::R1, Reg::R2, Reg::R3), (Reg::R8, Reg::R9, Reg::R10, Reg::R11), (Reg::R12, Reg::LR, Reg::R0, Reg::R7)];
    for &(a, b, d, e) in &quads {
        c.add(format!("mla {}, {}, {}, {}", r(a), r(b), r(d), r(e)), Some(enc::mla(a, b, d, e)));
        c.add(format!("mls {}, {}, {}, {}", r(a), r(b), r(d), r(e)), Some(enc::mls(a, b, d, e)));
        for (op, n) in [(Mull::Smull, "smull"), (Mull::Umull, "umull"), (Mull::Smlal, "smlal"), (Mull::Umlal, "umlal")] {
            c.add(format!("{} {}, {}, {}, {}", n, r(a), r(b), r(d), r(e)), Some(enc::mull(op, a, b, d, e)));
        }
        c.add(format!("sdiv {}, {}, {}", r(a), r(b), r(d)), Some(enc::div(true, a, b, d)));
        c.add(format!("udiv {}, {}, {}", r(a), r(b), r(d)), Some(enc::div(false, a, b, d)));
        c.add(format!("clz {}, {}", r(a), r(b)), Some(enc::clz(a, b)));
    }
    for (op, n) in [(Ext::Sxth, "sxth"), (Ext::Sxtb, "sxtb"), (Ext::Uxth, "uxth"), (Ext::Uxtb, "uxtb")] {
        for (rd, rm) in [(Reg::R0, Reg::R1), (Reg::R7, Reg::R7), (Reg::R8, Reg::R0), (Reg::R0, Reg::LR)] {
            for rot in [0u8, 8, 16, 24] {
                let t = if rot == 0 { format!("{} {}, {}", n, r(rd), r(rm)) } else { format!("{} {}, {}, ror #{}", n, r(rd), r(rm), rot) };
                c.add(t, enc::ext(op, rd, rm, rot));
            }
        }
    }
    check("mul_div_ext", &c);
}

#[test]
fn gas_ldst() {
    let mut c = Cases::default();
    let ws = [(Mem::B, "b"), (Mem::H, "h"), (Mem::W, ""), (Mem::Sb, "sb"), (Mem::Sh, "sh")];
    let offs = [0i32, 1, 2, 4, 31, 62, 124, 128, 252, 1020, 1024, 4095, 4096, -1, -4, -255, -256];
    for &(m, wn) in &ws {
        for load in [true, false] {
            if !load && (m == Mem::Sb || m == Mem::Sh) {
                continue;
            }
            let op = if load { "ldr" } else { "str" };
            for rt in [Reg::R0, Reg::R7, Reg::R8, Reg::LR] {
                for rn in [Reg::R0, Reg::R1, Reg::R7, Reg::R8, Reg::SP] {
                    for &off in &offs {
                        c.add(format!("{}{} {}, [{}, #{}]", op, wn, r(rt), r(rn), off), enc::ldst(load, m, rt, Addr::Off(rn, off)));
                        if rt != rn && off.abs() <= 256 {
                            c.add(format!("{}{} {}, [{}, #{}]!", op, wn, r(rt), r(rn), off), enc::ldst(load, m, rt, Addr::Pre(rn, off)));
                            c.add(format!("{}{} {}, [{}], #{}", op, wn, r(rt), r(rn), off), enc::ldst(load, m, rt, Addr::Post(rn, off)));
                        }
                    }
                    if rn == Reg::SP {
                        continue;
                    }
                    for rm in [Reg::R0, Reg::R2, Reg::R8] {
                        for sh in 0..4u8 {
                            let t = if sh == 0 {
                                format!("{}{} {}, [{}, {}]", op, wn, r(rt), r(rn), r(rm))
                            } else {
                                format!("{}{} {}, [{}, {}, lsl #{}]", op, wn, r(rt), r(rn), r(rm), sh)
                            };
                            c.add(t, enc::ldst(load, m, rt, Addr::Idx(rn, rm, sh)));
                        }
                    }
                }
            }
        }
    }
    for load in [true, false] {
        let op = if load { "ldrd" } else { "strd" };
        for (rt, rt2) in [(Reg::R0, Reg::R1), (Reg::R2, Reg::R7), (Reg::R8, Reg::R9), (Reg::R4, Reg::LR)] {
            for rn in [Reg::R3, Reg::R10, Reg::SP] {
                for off in [0i32, 4, 8, 1020, -1020, -8, 2, 1024] {
                    c.add(format!("{} {}, {}, [{}, #{}]", op, r(rt), r(rt2), r(rn), off), enc::ldst_d(load, rt, rt2, Addr::Off(rn, off)));
                    c.add(format!("{} {}, {}, [{}, #{}]!", op, r(rt), r(rt2), r(rn), off), enc::ldst_d(load, rt, rt2, Addr::Pre(rn, off)));
                    c.add(format!("{} {}, {}, [{}], #{}", op, r(rt), r(rt2), r(rn), off), enc::ldst_d(load, rt, rt2, Addr::Post(rn, off)));
                }
            }
        }
    }
    check("ldst", &c);
}

fn list_text(list: u16) -> String {
    let v: Vec<&str> = (0..16).filter(|i| list & (1 << i) != 0).map(|i| NAMES[i]).collect();
    format!("{{{}}}", v.join(", "))
}

#[test]
fn gas_ldm_push() {
    let mut c = Cases::default();
    let lists = [0x0006u16, 0x00f0, 0x0102, 0x4006, 0x0001, 0x0100, 0x0003, 0x1ffe, 0x4000];
    for load in [true, false] {
        for db in [false, true] {
            for rn in [Reg::R0, Reg::R1, Reg::R7, Reg::R8] {
                for &list in &lists {
                    for wb in [false, true] {
                        if wb && list & rn.bit() != 0 {
                            continue;
                        }
                        let op = match (load, db) {
                            (true, false) => "ldmia",
                            (false, false) => "stmia",
                            (true, true) => "ldmdb",
                            (false, true) => "stmdb",
                        };
                        let t = format!("{} {}{}, {}", op, r(rn), if wb { "!" } else { "" }, list_text(list));
                        c.add(t, enc::ldstm(load, db, rn, list, wb));
                    }
                }
            }
        }
    }
    for list in [0x4010u16, 0x4ff0, 0x0100, 0x4000, 0x0001, 0x00f0, 0x0300, 0x40ff, 0x5000] {
        c.add(format!("push {}", list_text(list)), enc::push(list));
    }
    for list in [0x8010u16, 0x8ff0, 0x0100, 0x8000, 0x0001, 0x00f0, 0x0300, 0x80ff, 0x4000, 0x4010] {
        c.add(format!("pop {}", list_text(list)), enc::pop(list));
    }
    check("ldm_push", &c);
}

#[test]
fn gas_misc() {
    let mut c = Cases::default();
    for rm in [Reg::R0, Reg::R7, Reg::R8, Reg::LR] {
        c.add(format!("bx {}", r(rm)), Some(enc::bx(rm)));
        c.add(format!("blx {}", r(rm)), Some(enc::blx(rm)));
    }
    for (rn, rm) in [(Reg::R0, Reg::R1), (Reg::R8, Reg::R9), (Reg::PC, Reg::R3)] {
        c.add(format!("tbb [{}, {}]", r(rn), r(rm)), Some(enc::tb(false, rn, rm)));
        c.add(format!("tbh [{}, {}, lsl #1]", r(rn), r(rm)), Some(enc::tb(true, rn, rm)));
    }
    c.add("nop".into(), Some(enc::nop()));
    c.add("nop.w".into(), Some(enc::nop_w()));
    for v in [0u32, 1, 255, 256, 0x1234, 0xffff] {
        c.add(format!("udf #{}", v), Some(enc::udf(v)));
    }
    // IT blocks of every shape, filled with conditional nops
    let shapes: [&[bool]; 8] = [&[], &[true], &[false], &[true, true], &[true, false], &[false, true], &[false, false, true], &[true, false, false]];
    for cond in [Cond::Eq, Cond::Ne, Cond::Hs, Cond::Lt, Cond::Gt, Cond::Le] {
        for &sh in &shapes {
            let mut name = String::from("it");
            let mut body = String::new();
            let mut b = bytes(enc::it(cond, sh));
            body.push_str(&format!("\n\tnop{}", CONDS[cond as usize]));
            b.extend(bytes(enc::nop()));
            for &t in sh {
                name.push(if t { 't' } else { 'e' });
                let cc = if t { cond } else { cond.invert() };
                body.push_str(&format!("\n\tnop{}", CONDS[cc as usize]));
                b.extend(bytes(enc::nop()));
            }
            c.add_bytes(format!("{} {}{}", name, CONDS[cond as usize], body), b);
        }
    }
    check("misc", &c);
}

#[test]
fn t2_imm_matches_tcc() {
    // the four forms and a rotation, as tcc's t2_imm returns them
    assert_eq!(enc::t2_imm(0xab), Some(0xab));
    assert_eq!(enc::t2_imm(0x00ab00ab), Some(0x1ab));
    assert_eq!(enc::t2_imm(0xab00ab00), Some(0x2ab));
    assert_eq!(enc::t2_imm(0xabababab), Some(0x3ab));
    assert_eq!(enc::t2_imm(0x80000000), Some(0x400));
    assert_eq!(enc::t2_imm(0x101), None);
    // every encodable value round-trips through the expansion
    for imm in 0..4096u32 {
        let v = expand(imm);
        if let Some(v) = v {
            assert_eq!(enc::t2_imm(v).and_then(expand), Some(v), "imm12 {:#x}", imm);
        }
    }
}

/// ThumbExpandImm.
fn expand(imm12: u32) -> Option<u32> {
    let b = imm12 & 0xff;
    if imm12 >> 10 == 0 {
        match imm12 >> 8 & 3 {
            0 => Some(b),
            1 if b != 0 => Some(b | b << 16),
            2 if b != 0 => Some(b << 8 | b << 24),
            3 if b != 0 => Some(b * 0x01010101),
            _ => None,
        }
    } else {
        Some((0x80 | (imm12 & 0x7f)).rotate_right(imm12 >> 7))
    }
}

#[test]
fn flags_any_is_shortest() {
    for &(op, _) in &DPS {
        for &rd in &REGS {
            for &rn in &REGS {
                for v in [Op2::r(Reg::R1), Op2::r(Reg::R8), Op2::Imm(3), Op2::Imm(200), Op2::Imm(0xab00)] {
                    for it in [false, true] {
                        let a = enc::dp(op, Flags::Any, it, rd, rn, v).map(|i| i.len());
                        let s = enc::dp(op, Flags::Set, it, rd, rn, v).map(|i| i.len());
                        let k = enc::dp(op, Flags::Keep, it, rd, rn, v).map(|i| i.len());
                        let best = [s, k].iter().flatten().min().copied();
                        assert_eq!(a, best, "{:?} {:?} {:?} {:?} it={}", op, rd, rn, v, it);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// the assembler buffer: branches, cbz, tables against gas

/// A program for both sides: `ours` builds it in an Asm, `text` is the
/// same in gas syntax with labels L<n>.
struct Prog {
    asm: Asm,
    labels: Vec<Label>,
    text: String,
}

impl Prog {
    fn new() -> Prog {
        Prog { asm: Asm::new(), labels: Vec::new(), text: String::new() }
    }

    fn label(&mut self) -> usize {
        let l = self.asm.label();
        self.labels.push(l);
        self.labels.len() - 1
    }

    fn bind(&mut self, l: usize) {
        self.asm.bind(self.labels[l]);
        self.text.push_str(&format!("L{}:\n", l));
    }

    fn nops(&mut self, n: usize) {
        for _ in 0..n {
            self.asm.nop();
        }
        if n > 0 {
            self.text.push_str(&format!("\t.rept {}\n\tnop\n\t.endr\n", n));
        }
    }

    fn b(&mut self, c: Cond, l: usize) {
        self.asm.bcond(c, self.labels[l]);
        self.text.push_str(&format!("\tb{} L{}\n", CONDS[c as usize], l));
    }

    fn compare(self, name: &str) -> super::asm::Code {
        let code = self.asm.finish();
        if skip_without("as") {
            return code;
        }
        let dir = scratch(name);
        let obj = gas(&dir, name, &self.text).unwrap_or_else(|e| panic!("{}: gas failed:\n{}", name, e));
        let elf = Elf::parse(&obj);
        let g = elf.section(".text");
        if g != code.bytes.as_slice() {
            let k = g.iter().zip(code.bytes.iter()).position(|(a, b)| a != b).unwrap_or(g.len().min(code.bytes.len()));
            panic!(
                "{}: differs from gas at byte {:#x} (sizes ours {} gas {}): ours {:02x?} gas {:02x?}",
                name,
                k,
                code.bytes.len(),
                g.len(),
                &code.bytes[k.saturating_sub(4)..(k + 8).min(code.bytes.len())],
                &g[k.saturating_sub(4)..(k + 8).min(g.len())]
            );
        }
        eprintln!("{}: {} bytes match gas", name, g.len());
        let _ = std::fs::remove_dir_all(&dir);
        code
    }
}

#[test]
fn gas_branches() {
    // forward and backward b / b<cond> around every range boundary
    let mut p = Prog::new();
    let gaps = [1usize, 2, 60, 125, 126, 127, 128, 129, 1020, 1022, 1023, 1024, 1025, 1030];
    for &cond in &[Cond::Al, Cond::Ne, Cond::Lt] {
        for &g in &gaps {
            let l = p.label();
            p.b(cond, l);
            p.nops(g);
            p.bind(l);
            p.nops(1);
            let m = p.label();
            p.bind(m);
            p.nops(g);
            p.b(cond, m);
            p.nops(1);
        }
    }
    // a big gap: b<cond>.w and b.w over 300 KiB
    let l = p.label();
    p.b(Cond::Eq, l);
    p.b(Cond::Al, l);
    p.nops(150_000);
    p.bind(l);
    p.nops(1);
    let code = p.compare("branches");
    assert!(code.fixups.is_empty() && code.data.is_empty());
}

#[test]
fn branch_relaxation_edges() {
    // a branch to the next instruction takes no bytes; to itself, 2
    let mut a = Asm::new();
    let l = a.label();
    a.b(l);
    a.bind(l);
    let m = a.label();
    a.cbz(false, Reg::R0, m);
    a.bind(m);
    let s = a.label();
    a.bind(s);
    a.b(s);
    let code = a.finish();
    assert_eq!(code.bytes, bytes(enc::b16(Cond::Al, -4)));

    // b<cond> beyond 1 MiB: b<!cond> over a b.w
    let mut a = Asm::new();
    let l = a.label();
    a.bcond(Cond::Eq, l);
    for _ in 0..(600 * 1024) {
        a.nop();
    }
    a.bind(l);
    let code = a.finish();
    let mut want = bytes(enc::b16(Cond::Ne, 2));
    want.extend(bytes(enc::b32(Cond::Al, 600 * 2048)));
    assert_eq!(&code.bytes[..6], &want[..]);
    // decode: the b.w lands on the label
    assert_eq!(code.bytes.len(), 6 + 600 * 2048);
}

#[test]
fn gas_cbz() {
    // cbz/cbnz in range, and the relaxed forms (cb!z over b.n / b.w,
    // and backward targets) spelled out for gas
    let mut p = Prog::new();
    for &(nz, g) in &[(false, 1usize), (true, 2), (false, 61), (false, 62), (true, 63), (false, 64), (true, 1000), (false, 1030), (true, 2000)] {
        let l = p.label();
        p.asm.cbz(nz, Reg::R3, p.labels[l]);
        let n = if nz { "cbnz" } else { "cbz" };
        let inv = if nz { "cbz" } else { "cbnz" };
        let off = 2 * g as i32 - 2; // target - (cbz + 4) if 2 bytes
        if enc::cbz_ok(off) {
            p.text.push_str(&format!("\t{} r3, L{}\n", n, l));
        } else if 2 * g <= 2040 {
            p.text.push_str(&format!("\t{} r3, 1f\n\tb.n L{}\n1:\n", inv, l));
        } else {
            p.text.push_str(&format!("\t{} r3, 1f\n\tb.w L{}\n1:\n", inv, l));
        }
        p.nops(g);
        p.bind(l);
        p.nops(1);
    }
    let m = p.label();
    p.bind(m);
    p.nops(3);
    p.asm.cbz(true, Reg::R0, p.labels[m]);
    p.text.push_str(&format!("\tcbz r0, 1f\n\tb.n L{}\n1:\n", m));
    p.nops(1);
    p.compare("cbz");
}

#[test]
fn gas_tables() {
    let mut p = Prog::new();
    // tbb with 3 forward targets, an odd count (pad byte)
    let ls: Vec<usize> = (0..3).map(|_| p.label()).collect();
    let back = p.label();
    p.bind(back);
    p.nops(1);
    let labels: Vec<Label> = ls.iter().map(|&l| p.labels[l]).collect();
    p.asm.table(Reg::R2, &labels);
    p.text.push_str("\ttbb [pc, r2]\nT0:\n");
    for &l in &ls {
        p.text.push_str(&format!("\t.byte (L{}-T0)/2\n", l));
    }
    p.text.push_str("\t.byte 0\n");
    for &l in &ls {
        p.nops(5);
        p.bind(l);
    }
    p.nops(1);
    // tbh: a target 600 bytes on, and one backward (trampoline)
    let far = p.label();
    let near = p.label();
    p.asm.table(Reg::R1, &[p.labels[near], p.labels[back], p.labels[far]]);
    p.text.push_str(&format!(
        "\ttbh [pc, r1, lsl #1]\nT1:\n\t.hword (L{}-T1)/2\n\t.hword (Tr-T1)/2\n\t.hword (L{}-T1)/2\nTr:\n\tb.w L{}\n",
        near, far, back
    ));
    p.bind(near);
    p.nops(300);
    p.bind(far);
    p.nops(1);
    let code = p.compare("tables");
    assert_eq!(code.data.len(), 2);
    let (s, e) = code.data[0];
    assert_eq!(e - s, 4);
    let (s, e) = code.data[1];
    assert_eq!(e - s, 6);
}

#[test]
fn table_bytes_to_halfwords() {
    // a tbb whose last entry is beyond 510 bytes switches to tbh
    let mut a = Asm::new();
    let x = a.label();
    let y = a.label();
    a.table(Reg::R0, &[x, y]);
    a.bind(x);
    for _ in 0..300 {
        a.nop();
    }
    a.bind(y);
    let code = a.finish();
    assert_eq!(&code.bytes[..4], &bytes(enc::tb(true, Reg::PC, Reg::R0))[..]);
    assert_eq!(&code.bytes[4..8], &[2, 0, 0x2e, 0x01]); // 4/2 and 604/2
}

// the register and addend checks (debug builds)

#[test]
#[should_panic(expected = "pc as an operand")]
fn pc_as_data_operand_asserts() {
    enc::dp(Dp::Add, Flags::Any, false, Reg::R0, Reg::PC, Op2::r(Reg::R1));
}

#[test]
#[should_panic(expected = "sp in Eor")]
fn sp_outside_its_forms_asserts() {
    enc::dp(Dp::Eor, Flags::Any, false, Reg::SP, Reg::SP, Op2::Imm(4));
}

#[test]
#[should_panic(expected = "sp/pc as a data register")]
fn sp_as_load_target_asserts() {
    enc::ldst(true, Mem::W, Reg::SP, Addr::Off(Reg::R0, 0));
}

#[test]
#[should_panic(expected = "pc in a store list")]
fn pc_in_push_asserts() {
    enc::push(Reg::PC.bit());
}

#[test]
#[should_panic(expected = "not a signed 16-bit value")]
fn mov_addr_addend_out_of_range_asserts() {
    let mut a = Asm::new();
    a.mov_addr(Reg::R0, crate::codegen::Sym(0), 0x8000);
}

#[test]
fn mov_addr_addend_limits() {
    let mut a = Asm::new();
    assert!(a.mov_addr(Reg::R0, crate::codegen::Sym(0), -32768));
    assert!(a.mov_addr(Reg::R0, crate::codegen::Sym(0), 32767));
    let code = a.finish();
    assert_eq!(code.fixups.len(), 4);
    assert_eq!(&code.bytes[..4], &bytes(enc::movw(Reg::R0, 0x8000))[..]);
}
