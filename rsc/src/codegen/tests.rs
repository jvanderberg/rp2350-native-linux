//! Object writer tests: an object built through the codegen API (the
//! spike's `mkobj.py` program, grown), compared with the same program
//! assembled by gas, and read back by `readelf -a` and `objdump -dr`.
//! The same object is what `harness/codegen-link-test.sh` links with the board's tcc.

use crate::codegen::elf::{Bind, Obj, Sec};
use crate::codegen::testutil::{gas, run, scratch, skip_without, Elf};
use crate::codegen::thumb::asm::Asm;
use crate::codegen::thumb::enc::{Addr, Dp, Mem};
use crate::codegen::thumb::{Cond, Flags, Op2, Reg};

const MSG: &[u8] = b"hello from rsc's Thumb-2 backend\0";

/// The link-test program. `main` (exit status 42 when all is well):
///
/// ```text
/// puts(msg)
/// r = fnp(c_helper(6), *counter_p)   // C calls back rs_add; blx via .data
/// if r != 42 || rs_add(40, 2) != 42  -> 1
/// if sum(8) != 36                    -> 2
/// bss_word = 7; if bss_word != 7     -> 3
/// return sel(2)                      // tbb switch: 42
/// ```
pub fn build_link_object() -> Vec<u8> {
    let mut o = Obj::in_memory();
    let puts = o.declare(b"puts", Bind::Global);
    let c_helper = o.declare(b"c_helper", Bind::Global);
    let rs_add = o.declare(b"rs_add", Bind::Global);
    let main = o.declare(b"main", Bind::Global);
    let sum = o.declare(b"sum", Bind::Local);
    let sel = o.declare(b"sel", Bind::Local);
    let rs_zero = o.declare(b"rs_zero", Bind::Local);
    let rs_ret = o.declare(b"rs_ret", Bind::Local);
    let msg = o.declare(b"", Bind::Local);
    let counter = o.declare(b"counter", Bind::Global);
    let counter_p = o.declare(b"counter_p", Bind::Global);
    let fnp = o.declare(b"fnp", Bind::Local);
    let bss_word = o.declare(b"bss_word", Bind::Local);

    o.define_data(msg, Sec::Rodata, MSG, 1);
    o.define_data(counter, Sec::Data, &0u32.to_le_bytes(), 4);
    let off = o.define_data(counter_p, Sec::Data, &0u32.to_le_bytes(), 4);
    o.reloc(Sec::Data, off, counter);
    let off = o.define_data(fnp, Sec::Data, &0u32.to_le_bytes(), 4);
    o.reloc(Sec::Data, off, rs_add);
    o.define_bss(bss_word, 4, 4);

    // rs_add(a, b) = a + b
    let mut a = Asm::new();
    a.dp(Dp::Add, Flags::Any, Reg::R0, Reg::R0, Op2::r(Reg::R1));
    a.bx(Reg::LR);
    o.define_fn(rs_add, a.finish(), 2);

    let mut a = Asm::new();
    let fail1 = a.label();
    let fail2 = a.label();
    let fail3 = a.label();
    a.push(Reg::R4.bit() | Reg::LR.bit());
    a.mov_addr(Reg::R0, msg, 0);
    a.bl(puts);
    a.mov(Flags::Any, Reg::R0, Op2::Imm(6));
    a.bl(c_helper);
    a.mov_addr(Reg::R1, counter_p, 0);
    a.ldr(Mem::W, Reg::R1, Addr::Off(Reg::R1, 0));
    a.ldr(Mem::W, Reg::R1, Addr::Off(Reg::R1, 0));
    a.mov_addr(Reg::R2, fnp, 0);
    a.ldr(Mem::W, Reg::R2, Addr::Off(Reg::R2, 0));
    a.blx(Reg::R2);
    a.cmp(Reg::R0, Op2::Imm(42));
    a.bcond(Cond::Ne, fail1);
    a.mov(Flags::Any, Reg::R0, Op2::Imm(40));
    a.mov(Flags::Any, Reg::R1, Op2::Imm(2));
    a.bl(rs_add); // backward: resolved by the writer
    a.cmp(Reg::R0, Op2::Imm(42));
    a.bcond(Cond::Ne, fail1);
    a.mov(Flags::Any, Reg::R0, Op2::Imm(8));
    a.bl(sum);
    a.cmp(Reg::R0, Op2::Imm(36));
    a.bcond(Cond::Ne, fail2);
    a.mov_addr(Reg::R3, bss_word, 0);
    a.mov(Flags::Any, Reg::R0, Op2::Imm(7));
    a.str(Mem::W, Reg::R0, Addr::Off(Reg::R3, 0));
    a.mov(Flags::Any, Reg::R0, Op2::Imm(0));
    a.ldr(Mem::W, Reg::R0, Addr::Off(Reg::R3, 0));
    a.cmp(Reg::R0, Op2::Imm(7));
    a.bcond(Cond::Ne, fail3);
    a.mov(Flags::Any, Reg::R0, Op2::Imm(2));
    a.bl(sel);
    a.pop(Reg::R4.bit() | Reg::PC.bit());
    // cold blocks at the end
    for (l, v) in [(fail1, 1), (fail2, 2), (fail3, 3)] {
        a.bind(l);
        a.mov(Flags::Any, Reg::R0, Op2::Imm(v));
        a.pop(Reg::R4.bit() | Reg::PC.bit());
    }
    o.define_fn(main, a.finish(), 4);

    // sum(n) = n + (n-1) + ... + 1, with cbz and a backward branch
    let mut a = Asm::new();
    let top = a.label();
    let done = a.label();
    a.mov(Flags::Any, Reg::R1, Op2::Imm(0));
    a.bind(top);
    a.cbz(false, Reg::R0, done);
    a.dp(Dp::Add, Flags::Any, Reg::R1, Reg::R1, Op2::r(Reg::R0));
    a.dp(Dp::Sub, Flags::Any, Reg::R0, Reg::R0, Op2::Imm(1));
    a.b(top);
    a.bind(done);
    a.mov(Flags::Keep, Reg::R0, Op2::r(Reg::R1));
    a.b_sym(rs_ret); // tail call (JUMP24)
    o.define_fn(sum, a.finish(), 2);

    // sel(x): a tbb switch over 4 cases; case 3 is behind the table
    // (a trampoline), x >= 4 tail-calls rs_zero (JUMP19)
    let mut a = Asm::new();
    let start = a.label();
    let l3 = a.label();
    let ls = [a.label(), a.label(), a.label()];
    a.b(start);
    a.bind(l3);
    a.mov(Flags::Any, Reg::R0, Op2::Imm(30));
    a.bx(Reg::LR);
    a.bind(start);
    a.cmp(Reg::R0, Op2::Imm(4));
    a.bcond_sym(Cond::Hs, rs_zero);
    a.table(Reg::R0, &[ls[0], ls[1], ls[2], l3]);
    for (k, l) in ls.iter().enumerate() {
        a.bind(*l);
        a.mov(Flags::Any, Reg::R0, Op2::Imm([10, 20, 42][k]));
        a.bx(Reg::LR);
    }
    o.define_fn(sel, a.finish(), 2);

    let mut a = Asm::new();
    a.mov(Flags::Any, Reg::R0, Op2::Imm(0));
    a.bx(Reg::LR);
    o.define_fn(rs_zero, a.finish(), 2);
    let mut a = Asm::new();
    a.bx(Reg::LR);
    o.define_fn(rs_ret, a.finish(), 2);

    o.to_vec()
}

/// The same program for gas.
const GAS_SRC: &str = r#"
	.global puts, c_helper, rs_add, main, counter, counter_p
	@ global here only so that gas keeps their relocations, as we do
	@ for forward calls
	.global sum, sel, rs_zero, rs_ret
	.type rs_add, %function
	.thumb_func
rs_add:
	adds r0, r0, r1
	bx lr
	.p2align 2,,
	.type main, %function
	.thumb_func
main:
	push {r4, lr}
	movw r0, #:lower16:msg
	movt r0, #:upper16:msg
	bl puts
	movs r0, #6
	bl c_helper
	movw r1, #:lower16:counter_p
	movt r1, #:upper16:counter_p
	ldr r1, [r1]
	ldr r1, [r1]
	movw r2, #:lower16:fnp
	movt r2, #:upper16:fnp
	ldr r2, [r2]
	blx r2
	cmp r0, #42
	bne fail1
	movs r0, #40
	movs r1, #2
RESOLVED:
	bl rs_add
	cmp r0, #42
	bne fail1
	movs r0, #8
	bl sum
	cmp r0, #36
	bne fail2
	movw r3, #:lower16:bss_word
	movt r3, #:upper16:bss_word
	movs r0, #7
	str r0, [r3]
	movs r0, #0
	ldr r0, [r3]
	cmp r0, #7
	bne fail3
	movs r0, #2
	bl sel
	pop {r4, pc}
fail1:
	movs r0, #1
	pop {r4, pc}
fail2:
	movs r0, #2
	pop {r4, pc}
fail3:
	movs r0, #3
	pop {r4, pc}
	.type sum, %function
	.thumb_func
sum:
	movs r1, #0
1:	cbz r0, 2f
	adds r1, r1, r0
	subs r0, #1
	b 1b
2:	mov r0, r1
	b.w rs_ret
	.type sel, %function
	.thumb_func
sel:
	b 3f
L3:	movs r0, #30
	bx lr
3:	cmp r0, #4
	bhs.w rs_zero
	tbb [pc, r0]
T:	.byte (L0-T)/2, (L1-T)/2, (L2-T)/2, (Tr-T)/2
Tr:	b.w L3
L0:	movs r0, #10
	bx lr
L1:	movs r0, #20
	bx lr
L2:	movs r0, #42
	bx lr
	.type rs_zero, %function
	.thumb_func
rs_zero:
	movs r0, #0
	bx lr
	.type rs_ret, %function
	.thumb_func
rs_ret:
	bx lr

	.section .rodata
msg:	.asciz "hello from rsc's Thumb-2 backend"
	.data
	.p2align 2
counter: .word 0
counter_p: .word counter
fnp:	.word rs_add
	.bss
	.p2align 2
bss_word: .space 4
"#;

/// (section, offset, type) of every relocation, from `readelf -rW`.
fn relocs(dir: &std::path::PathBuf, file: &str) -> Vec<(String, u32, String, String)> {
    let out = run("readelf", &["-rW"], &dir.join(file));
    let mut sec = String::new();
    let mut v = Vec::new();
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("Relocation section '") {
            sec = rest.split('\'').next().unwrap().to_string();
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 3 && f[2].starts_with("R_ARM_") {
            let off = u32::from_str_radix(f[0], 16).unwrap();
            v.push((sec.clone(), off, f[2].to_string(), f.last().unwrap().to_string()));
        }
    }
    v
}

#[test]
fn object_matches_gas_and_reads_back() {
    let obj = build_link_object();
    if let Some(p) = std::env::var_os("RSC_LINK_OBJ") {
        std::fs::write(p, &obj).unwrap();
    }
    if skip_without("as") || skip_without("readelf") || skip_without("objdump") {
        return;
    }
    let dir = scratch("obj");
    std::fs::write(dir.join("ours.o"), &obj).unwrap();
    let g = gas(&dir, "gas", GAS_SRC).unwrap_or_else(|e| panic!("gas failed:\n{}", e));
    std::fs::write(dir.join("gas.o"), &g).unwrap();

    // .text: byte for byte, except the call we resolved (gas leaves a
    // relocation there)
    let (ours, theirs) = (Elf::parse(&obj), Elf::parse(&g));
    let resolved = theirs.symbols()["RESOLVED"].0 as usize;
    let (mut t1, mut t2) = (ours.section(".text").to_vec(), theirs.section(".text").to_vec());
    assert_eq!(t1.len(), t2.len(), ".text sizes");
    t1[resolved..resolved + 4].fill(0);
    t2[resolved..resolved + 4].fill(0);
    assert_eq!(t1, t2, ".text differs from gas");
    assert_eq!(ours.section(".rodata"), theirs.section(".rodata"));
    assert_eq!(ours.section(".data"), theirs.section(".data"));

    // relocations: the same places and types; gas names locals by
    // section symbol, so only global names are compared
    let mut r1 = relocs(&dir, "ours.o");
    let mut r2: Vec<_> = relocs(&dir, "gas.o")
        .into_iter()
        .filter(|r| !(r.0 == ".rel.text" && r.1 == resolved as u32))
        .collect();
    let globals = ["puts", "c_helper", "rs_add", "counter", "counter_p"];
    for r in r1.iter_mut().chain(r2.iter_mut()) {
        if !globals.contains(&r.3.as_str()) {
            r.3.clear();
        }
    }
    r1.sort();
    r2.sort();
    assert_eq!(r1, r2, "relocations differ from gas");

    // readelf -a reads it without a warning; symbols and attributes
    let re = run("readelf", &["-aW"], &dir.join("ours.o"));
    for want in [
        "REL (Relocatable file)",
        "Version5 EABI, soft-float ABI",
        "Tag_CPU_name: \"7-M\"",
        "Tag_CPU_arch_profile: Microcontroller",
        "Tag_THUMB_ISA_use: Thumb-2",
        "FUNC    GLOBAL DEFAULT    1 main",
        "FUNC    LOCAL  DEFAULT    1 sel",
        "OBJECT  GLOBAL DEFAULT    3 counter_p",
        "OBJECT  LOCAL  DEFAULT    4 bss_word",
        "NOTYPE  GLOBAL DEFAULT  UND puts",
        "R_ARM_THM_CALL",
        "R_ARM_THM_JUMP24",
        "R_ARM_THM_JUMP19",
        "R_ARM_THM_MOVW_ABS_NC",
        "R_ARM_THM_MOVT_ABS",
        "R_ARM_ABS32",
    ] {
        assert!(re.contains(want), "readelf -a lacks {:?}:\n{}", want, re);
    }
    // function symbols carry the Thumb bit, mapping symbols are present
    let syms = ours.symbols();
    assert_eq!(syms["main"].0 & 1, 1);
    assert_eq!(syms["main"].0, theirs.symbols()["main"].0);
    assert!(syms.contains_key("$t") && syms.contains_key("$d"));
    // the table is data: objdump shows it as .word/.short, not code
    let od = run("objdump", &["-dr"], &dir.join("ours.o"));
    assert!(!od.contains("UNDEFINED") && !od.contains("<illegal"), "{}", od);
    let rs_add_call = format!("{:x}:\tf7ff ffe", resolved); // bl back to 0
    assert!(od.contains(&rs_add_call) || od.contains("bl\t0 <rs_add>"), "{}", od);
    eprintln!(
        "object: {} bytes, .text {} bytes = gas, {} relocations = gas; readelf/objdump clean",
        obj.len(),
        t1.len(),
        r1.len()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn symbols_order_locals_first() {
    let mut o = Obj::in_memory();
    let g = o.declare(b"g", Bind::Global);
    let l = o.declare(b"l", Bind::Local);
    let mut a = Asm::new();
    a.bx(Reg::LR);
    o.define_fn(l, a.finish(), 2);
    let mut a = Asm::new();
    a.bl(l);
    a.bx(Reg::LR);
    o.define_fn(g, a.finish(), 2);
    let v = o.to_vec();
    let e = Elf::parse(&v);
    let st = e.secs.iter().find(|s| s.0 == ".symtab").unwrap();
    // sh_info = first global: null, 4 sections, $t, l -> 7
    assert_eq!(st.5, 7);
    let syms = e.symbols();
    assert_eq!(syms["l"], (1, 1));
    assert_eq!(syms["g"].0, 3);
    // the call to l was resolved: no .rel.text
    assert!(e.secs.iter().all(|s| s.0 != ".rel.text"));
}

/// G257: a library's `.init_array` entry (a std static's run-time
/// initializer) goes in the archive member of the static that refers to
/// it, with the fn it calls: a program links (and runs) it only with the
/// static.
#[test]
fn split_keeps_init_entry_with_its_static() {
    use crate::codegen::elf::syms_of;
    let mut o = Obj::in_memory();
    o.keep_calls = true;
    let w = o.declare(b"w", Bind::Local);
    let mut a = Asm::new();
    a.bx(Reg::LR);
    o.define_fn(w, a.finish(), 2);
    let f = o.declare(b"f", Bind::Global);
    let mut a = Asm::new();
    a.bx(Reg::LR);
    o.define_fn(f, a.finish(), 2);
    let s = o.declare(b"rs.static.2", Bind::Global);
    o.define_data(s, Sec::Data, &[0; 4], 4);
    let e = o.declare(b"", Bind::Local);
    o.put_ptr(Sec::Data, e, 0);
    o.define_init(e, w);
    let t = o.declare(b"t", Bind::Global);
    o.define_data(t, Sec::Data, &[1; 4], 4);
    let members = o.split("p");
    let defines = |m: &Vec<u8>, n: &[u8]| syms_of(m).iter().any(|x| x.0 == n && x.2);
    let secs = |m: &Vec<u8>| Elf::parse(m).secs.iter().map(|s| s.0.clone()).collect::<Vec<String>>();
    let m = members.iter().find(|m| defines(m, b"rs.static.2")).expect("the static's member");
    assert!(defines(m, b"w"), "the initializer joins the static's member");
    let ss = secs(m);
    assert!(ss.iter().any(|s| s == ".init_array") && ss.iter().any(|s| s == ".rel.init_array"), "{ss:?}");
    assert_eq!(members.iter().filter(|m| secs(m).iter().any(|s| s == ".init_array")).count(), 1);
}
