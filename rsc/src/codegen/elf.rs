//! The ELF32 ARM relocatable object writer. Owner: the backend workstream.
//!
//! Sections: `.text`, `.rodata`, `.data`, `.bss`, `.rel.text`,
//! `.rel.rodata`, `.rel.data` (each only when it has entries), `.symtab`,
//! `.strtab`, `.ARM.attributes` (v7-M, Thumb-2, no FP: the ATRANS
//! contract) and `.shstrtab`. The layout follows
//! `spikes/rsc-backend/mkobj.py`, which the board's tcc links.
//!
//! `.text` goes to a [`TextStore`] as each function is defined, so it
//! need not stay in memory (plan 4.1); everything else is kept until
//! [`Obj::write`].

use alloc::vec::Vec;

use crate::codegen::thumb::asm::Code;
use crate::codegen::thumb::enc;
use crate::codegen::thumb::Cond;
use crate::codegen::{Rel, Sym};

/// Where `.text` lives until the object is written. `Vec<u8>` keeps it in
/// memory; a scratch-file store (plan 4.1) appends to a file and replays
/// it from there, latching any I/O error for its owner to report.
pub trait TextStore {
    fn append(&mut self, bytes: &[u8]);
    fn len(&self) -> u32;
    /// Hand every stored byte to `out`, in order, in chunks of any size.
    fn replay(&mut self, out: &mut dyn FnMut(&[u8]));
}

impl TextStore for Vec<u8> {
    fn append(&mut self, bytes: &[u8]) {
        self.extend_from_slice(bytes)
    }
    fn len(&self) -> u32 {
        Vec::len(self) as u32
    }
    fn replay(&mut self, out: &mut dyn FnMut(&[u8])) {
        out(self)
    }
}

/// The sections a symbol can be defined in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Sec {
    Undef = 0,
    Text = 1,
    Rodata = 2,
    Data = 3,
    Bss = 4,
    /// A library's `.init_array` (G257: std's static initializers; host
    /// only, [`Obj::define_init`])
    InitArray = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bind {
    Local,
    Global,
}

const STB_LOCAL: u8 = 0;
const STB_GLOBAL: u8 = 1;
const STT_NOTYPE: u8 = 0;
const STT_OBJECT: u8 = 1;
const STT_FUNC: u8 = 2;
const STT_SECTION: u8 = 3;

const SHT_PROGBITS: u32 = 1;
const SHT_SYMTAB: u32 = 2;
const SHT_STRTAB: u32 = 3;
const SHT_NOBITS: u32 = 8;
const SHT_REL: u32 = 9;
#[cfg(not(feature = "board"))]
const SHT_INIT_ARRAY: u32 = 14;
const SHT_ARM_ATTRIBUTES: u32 = 0x7000_0003;
const SHF_WRITE: u32 = 1;
const SHF_ALLOC: u32 = 2;
const SHF_EXECINSTR: u32 = 4;

/// EABI version 5, soft-float ABI (what gas writes for -mfloat-abi=soft).
const EF_ARM: u32 = 0x0500_0200;

#[derive(Clone, Copy, Debug)]
struct SymRec {
    name: u32,
    value: u32,
    size: u32,
    sec: Sec,
    kind: u8,
    global: bool,
}

#[derive(Clone, Copy, Debug)]
struct RelRec {
    off: u32,
    sym: Sym,
    rel: Rel,
}

/// Name offsets of the mapping symbols in `.strtab`.
const NAME_T: u32 = 1;
const NAME_D: u32 = 4;

/// An object file under construction.
pub struct Obj<T: TextStore = Vec<u8>> {
    text: T,
    /// is `.text` currently in a `$d` (data) run?
    text_data: bool,
    rodata: Vec<u8>,
    data: Vec<u8>,
    bss: u32,
    /// alignment of .text, .rodata, .data, .bss
    align: [u32; 4],
    syms: Vec<SymRec>,
    strtab: Vec<u8>,
    /// `.text` mapping symbols: offset, is data
    maps: Vec<(u32, bool)>,
    /// relocations of .text, .rodata, .data
    rels: [Vec<RelRec>; 3],
    /// A library's object ([`Obj::split`]): calls between its functions
    /// stay relocations, so that each can go in its own archive member.
    #[cfg(not(feature = "board"))]
    pub keep_calls: bool,
    /// `.init_array` and its relocations ([`Obj::define_init`])
    #[cfg(not(feature = "board"))]
    init: (Vec<u8>, Vec<RelRec>),
}

impl Obj<Vec<u8>> {
    /// An object whose `.text` stays in memory.
    pub fn in_memory() -> Obj<Vec<u8>> {
        Obj::new(Vec::new())
    }
}

impl<T: TextStore> Obj<T> {
    pub fn new(text: T) -> Obj<T> {
        Obj {
            text,
            text_data: true, // so the first function gets its $t
            rodata: Vec::new(),
            data: Vec::new(),
            bss: 0,
            align: [4, 4, 4, 4],
            syms: Vec::new(),
            strtab: b"\0$t\0$d\0".to_vec(),
            maps: Vec::new(),
            rels: [Vec::new(), Vec::new(), Vec::new()],
            #[cfg(not(feature = "board"))]
            keep_calls: false,
            #[cfg(not(feature = "board"))]
            init: (Vec::new(), Vec::new()),
        }
    }

    /// A new symbol, undefined until one of the `define_*` calls. An
    /// undefined global is an external reference (`puts`, the runtime);
    /// a local must be defined before [`Obj::write`]. An empty name is
    /// fine for locals (string constants, vtables).
    pub fn declare(&mut self, name: &[u8], bind: Bind) -> Sym {
        let n = if name.is_empty() {
            0
        } else {
            let n = self.strtab.len() as u32;
            self.strtab.extend_from_slice(name);
            self.strtab.push(0);
            n
        };
        self.syms.push(SymRec {
            name: n,
            value: 0,
            size: 0,
            sec: Sec::Undef,
            kind: STT_NOTYPE,
            global: bind == Bind::Global,
        });
        Sym(self.syms.len() as u32 - 1)
    }

    /// Change a symbol's binding (before [`Obj::write`]).
    pub fn set_bind(&mut self, sym: Sym, bind: Bind) {
        self.syms[sym.0 as usize].global = bind == Bind::Global;
    }

    fn define(&mut self, sym: Sym, sec: Sec, value: u32, size: u32, kind: u8) {
        let s = &mut self.syms[sym.0 as usize];
        debug_assert!(s.sec == Sec::Undef, "symbol defined twice");
        s.sec = sec;
        s.value = value;
        s.size = size;
        s.kind = kind;
    }

    /// Is `sym` defined, and where (the Thumb bit included for functions)?
    pub fn sym_value(&self, sym: Sym) -> Option<(Sec, u32)> {
        let s = &self.syms[sym.0 as usize];
        if s.sec == Sec::Undef {
            None
        } else {
            Some((s.sec, s.value))
        }
    }

    /// Bytes of `.text` so far.
    pub fn text_len(&self) -> u32 {
        self.text.len()
    }

    /// Append a function's code to `.text` at a multiple of `align` (2
    /// or 4; padding is `nop`) and define `sym` as a Thumb function
    /// there. Calls and tail calls to functions already in `.text` are
    /// resolved here; the other fixups become relocations.
    pub fn define_fn(&mut self, sym: Sym, mut code: Code, align: u32) {
        debug_assert!(align == 2 || align == 4);
        if self.text.len() % align != 0 {
            self.text.append(&0xBF00u16.to_le_bytes());
        }
        self.align[0] = self.align[0].max(align);
        let start = self.text.len();
        if self.text_data {
            self.maps.push((start, false));
            self.text_data = false;
        }
        for &(s, e) in &code.data {
            self.maps.push((start + s, true));
            if e < code.bytes.len() as u32 {
                self.maps.push((start + e, false));
            } else {
                self.text_data = true;
            }
        }
        #[cfg(not(feature = "board"))]
        let resolve = !self.keep_calls;
        #[cfg(feature = "board")]
        let resolve = true;
        for f in code.fixups.iter() {
            let target = self.syms[f.sym.0 as usize];
            if target.sec == Sec::Text && resolve {
                let off = (target.value & !1) as i32 - (start + f.off + 4) as i32;
                let ins = match f.rel {
                    Rel::Call => Some(enc::bl(off)),
                    Rel::Jump24 => Some(enc::b32(Cond::Al, off)),
                    Rel::Jump19 if enc::b32_ok(Cond::Eq, off) => {
                        // keep the condition already in the instruction
                        let hw1 = u16::from_le_bytes([code.bytes[f.off as usize], code.bytes[f.off as usize + 1]]);
                        let c = (hw1 >> 6 & 0xf) as usize;
                        Some(enc::b32(Cond::ALL[c], off))
                    }
                    _ => None,
                };
                if let Some(ins) = ins {
                    let mut b = Vec::with_capacity(4);
                    ins.put(&mut b);
                    code.bytes[f.off as usize..f.off as usize + 4].copy_from_slice(&b);
                    continue;
                }
            }
            self.rels[0].push(RelRec { off: start + f.off, sym: f.sym, rel: f.rel });
        }
        self.text.append(&code.bytes);
        self.define(sym, Sec::Text, start | 1, code.bytes.len() as u32, STT_FUNC);
    }

    fn sec_buf(&mut self, sec: Sec) -> &mut Vec<u8> {
        match sec {
            Sec::Rodata => &mut self.rodata,
            Sec::Data => &mut self.data,
            #[cfg(not(feature = "board"))]
            Sec::InitArray => &mut self.init.0,
            _ => panic!("not a data section"),
        }
    }

    /// Append bytes to `.rodata` or `.data` at a multiple of `align`,
    /// without a symbol: their offset.
    pub fn append(&mut self, sec: Sec, bytes: &[u8], align: u32) -> u32 {
        let i = sec as usize - 1;
        self.align[i] = self.align[i].max(align);
        let b = self.sec_buf(sec);
        while b.len() as u32 % align != 0 {
            b.push(0);
        }
        let off = b.len() as u32;
        b.extend_from_slice(bytes);
        off
    }

    /// Define `sym` as an object holding `bytes` in `.rodata` or `.data`.
    pub fn define_data(&mut self, sym: Sym, sec: Sec, bytes: &[u8], align: u32) -> u32 {
        let off = self.append(sec, bytes, align);
        self.define(sym, sec, off, bytes.len() as u32, STT_OBJECT);
        off
    }

    /// G257: define `sym` as an `.init_array` entry calling `f` before
    /// `main` (musl's start runs them). Host only (`-Z build-std`).
    #[cfg(not(feature = "board"))]
    pub fn define_init(&mut self, sym: Sym, f: Sym) {
        let off = self.init.0.len() as u32;
        self.init.0.extend_from_slice(&[0; 4]);
        self.init.1.push(RelRec { off, sym: f, rel: Rel::Abs32 });
        self.define(sym, Sec::InitArray, off, 4, STT_OBJECT);
    }

    /// Define `sym` as `size` zero bytes in `.bss`.
    pub fn define_bss(&mut self, sym: Sym, size: u32, align: u32) -> u32 {
        self.align[3] = self.align[3].max(align);
        self.bss = (self.bss + align - 1) / align * align;
        let off = self.bss;
        self.bss += size;
        self.define(sym, Sec::Bss, off, size, STT_OBJECT);
        off
    }

    /// An `R_ARM_ABS32` at `off` in `.rodata` or `.data`: the word there
    /// becomes `sym` + the addend already stored in it. A function
    /// symbol's address keeps its Thumb bit (vtables, fn pointers).
    pub fn reloc(&mut self, sec: Sec, off: u32, sym: Sym) {
        let i = match sec {
            Sec::Rodata => 1,
            Sec::Data => 2,
            _ => panic!("ABS32 only in .rodata/.data"),
        };
        self.rels[i].push(RelRec { off, sym, rel: Rel::Abs32 });
    }

    /// Append a pointer word (`sym` + `addend`) to `.rodata` or `.data`:
    /// its offset.
    pub fn put_ptr(&mut self, sec: Sec, sym: Sym, addend: u32) -> u32 {
        let off = self.append(sec, &addend.to_le_bytes(), 4);
        self.reloc(sec, off, sym);
        off
    }

    /// The object in memory, in one allocation of its exact size: a Vec
    /// grown by doubling held both copies, and on the board its last one
    /// (164 KiB for std_btree's 110 KB object) was mapped above the ATRANS
    /// block's top as codegen ended, growing the block (G198).
    pub fn to_vec(&mut self) -> Vec<u8> {
        let mut n = 0;
        self.write(&mut |b: &[u8]| n += b.len());
        let mut v = Vec::with_capacity(n);
        self.write(&mut |b: &[u8]| v.extend_from_slice(b));
        v
    }

    /// Write the object to `out`.
    pub fn write(&mut self, out: &mut dyn FnMut(&[u8])) {
        // .symtab order: null, section symbols, mapping symbols, locals,
        // globals; `index` maps a Sym to its final position
        let mut tab: Vec<SymRec> = Vec::new();
        let null = SymRec { name: 0, value: 0, size: 0, sec: Sec::Undef, kind: STT_NOTYPE, global: false };
        tab.push(null);
        for sec in [Sec::Text, Sec::Rodata, Sec::Data, Sec::Bss] {
            tab.push(SymRec { sec, kind: STT_SECTION, ..null });
        }
        for &(off, d) in &self.maps {
            tab.push(SymRec { name: if d { NAME_D } else { NAME_T }, value: off, sec: Sec::Text, ..null });
        }
        if !self.rodata.is_empty() {
            tab.push(SymRec { name: NAME_D, sec: Sec::Rodata, ..null });
        }
        if !self.data.is_empty() {
            tab.push(SymRec { name: NAME_D, sec: Sec::Data, ..null });
        }
        let mut index = alloc::vec![0u32; self.syms.len()];
        for pass in [false, true] {
            for (i, s) in self.syms.iter().enumerate() {
                if s.global == pass {
                    index[i] = tab.len() as u32;
                    tab.push(*s);
                }
            }
        }
        let first_global = tab.len() as u32 - self.syms.iter().filter(|s| s.global).count() as u32;

        let mut symtab = Vec::with_capacity(tab.len() * 16);
        for s in &tab {
            let bind = if s.global { STB_GLOBAL } else { STB_LOCAL };
            symtab.extend_from_slice(&s.name.to_le_bytes());
            symtab.extend_from_slice(&s.value.to_le_bytes());
            symtab.extend_from_slice(&s.size.to_le_bytes());
            symtab.push(bind << 4 | s.kind);
            symtab.push(0);
            symtab.extend_from_slice(&(s.sec as u16).to_le_bytes());
        }
        let rel_bytes = |rels: &Vec<RelRec>| {
            let mut v = Vec::with_capacity(rels.len() * 8);
            for r in rels {
                v.extend_from_slice(&r.off.to_le_bytes());
                v.extend_from_slice(&(index[r.sym.0 as usize] << 8 | r.rel.elf_type()).to_le_bytes());
            }
            v
        };
        let rel_text = rel_bytes(&self.rels[0]);
        let rel_rodata = rel_bytes(&self.rels[1]);
        let rel_data = rel_bytes(&self.rels[2]);
        #[cfg(not(feature = "board"))]
        let (init, rel_init) = (&self.init.0[..], rel_bytes(&self.init.1));

        // .ARM.attributes: Tag_CPU_name "7-M", Tag_CPU_arch v7 (10),
        // Tag_CPU_arch_profile 'M', Tag_ARM_ISA_use 0, Tag_THUMB_ISA_use 2
        let sub: &[u8] = b"\x057-M\0\x06\x0a\x07M\x08\x00\x09\x02";
        let mut attrs = Vec::new();
        attrs.push(b'A');
        attrs.extend_from_slice(&(4 + 6 + 5 + sub.len() as u32).to_le_bytes());
        attrs.extend_from_slice(b"aeabi\0");
        attrs.push(1);
        attrs.extend_from_slice(&(5 + sub.len() as u32).to_le_bytes());
        attrs.extend_from_slice(sub);

        // section table: (name, type, flags, size, link, info, align, entsize)
        struct Sh {
            name: &'static [u8],
            typ: u32,
            flags: u32,
            size: u32,
            link: u32,
            info: u32,
            align: u32,
            entsize: u32,
        }
        let sh = |name, typ, flags, size, align| Sh { name, typ, flags, size, link: 0, info: 0, align, entsize: 0 };
        let mut shs = alloc::vec![
            sh(b".text", SHT_PROGBITS, SHF_ALLOC | SHF_EXECINSTR, self.text.len(), self.align[0]),
            sh(b".rodata", SHT_PROGBITS, SHF_ALLOC, self.rodata.len() as u32, self.align[1]),
            sh(b".data", SHT_PROGBITS, SHF_ALLOC | SHF_WRITE, self.data.len() as u32, self.align[2]),
            sh(b".bss", SHT_NOBITS, SHF_ALLOC | SHF_WRITE, self.bss, self.align[3]),
        ];
        // .symtab's index is known once the rel sections are counted
        let nrel = [&rel_text, &rel_rodata, &rel_data].iter().filter(|r| !r.is_empty()).count() as u32;
        let symtab_idx = 5 + nrel;
        let rels = [
            (&b".rel.text"[..], &rel_text, 1),
            (&b".rel.rodata"[..], &rel_rodata, 2),
            (&b".rel.data"[..], &rel_data, 3),
        ];
        // (a library's: section 5, Sec::InitArray, when there is one)
        #[cfg(not(feature = "board"))]
        let (symtab_idx, rels) = {
            let n = !init.is_empty() as u32;
            if n > 0 {
                shs.push(sh(b".init_array", SHT_INIT_ARRAY, SHF_ALLOC | SHF_WRITE, init.len() as u32, 4));
            }
            let mut v = rels.to_vec();
            v.push((&b".rel.init_array"[..], &rel_init, 5));
            (symtab_idx + n + !rel_init.is_empty() as u32, v)
        };
        for (name, r, info) in rels {
            if !r.is_empty() {
                shs.push(Sh { link: symtab_idx, info, entsize: 8, ..sh(name, SHT_REL, 0, r.len() as u32, 4) });
            }
        }
        shs.push(Sh {
            link: symtab_idx + 1,
            info: first_global,
            entsize: 16,
            ..sh(b".symtab", SHT_SYMTAB, 0, symtab.len() as u32, 4)
        });
        shs.push(sh(b".strtab", SHT_STRTAB, 0, self.strtab.len() as u32, 1));
        shs.push(sh(b".ARM.attributes", SHT_ARM_ATTRIBUTES, 0, attrs.len() as u32, 1));
        let mut shstrtab = alloc::vec![0u8];
        let mut names = Vec::new();
        for s in &shs {
            names.push(shstrtab.len() as u32);
            shstrtab.extend_from_slice(s.name);
            shstrtab.push(0);
        }
        names.push(shstrtab.len() as u32);
        shstrtab.extend_from_slice(b".shstrtab\0");
        shs.push(sh(b".shstrtab", SHT_STRTAB, 0, shstrtab.len() as u32, 1));

        // file offsets: the header, then each section's bytes in order
        let mut offs = Vec::new();
        let mut pos = 52u32;
        for s in &shs {
            pos = (pos + s.align - 1) / s.align * s.align;
            offs.push(pos);
            if s.typ != SHT_NOBITS {
                pos += s.size;
            }
        }
        let shoff = (pos + 3) & !3;

        let mut w = Writer { out, pos: 0 };
        let mut eh = Vec::with_capacity(52);
        eh.extend_from_slice(b"\x7fELF\x01\x01\x01\0\0\0\0\0\0\0\0\0");
        for h in [1u16, 40] {
            eh.extend_from_slice(&h.to_le_bytes()); // ET_REL, EM_ARM
        }
        for v in [1u32, 0, 0, shoff, EF_ARM] {
            eh.extend_from_slice(&v.to_le_bytes());
        }
        for h in [52u16, 0, 0, 40, shs.len() as u16 + 1, shs.len() as u16] {
            eh.extend_from_slice(&h.to_le_bytes());
        }
        w.put(&eh);

        let bodies: [&[u8]; 3] = [&self.rodata, &self.data, &[]];
        for (i, s) in shs.iter().enumerate() {
            w.pad_to(offs[i]);
            match i {
                0 => {
                    let w = &mut w;
                    self.text.replay(&mut |b: &[u8]| w.put(b));
                }
                1..=3 => w.put(bodies[i - 1]),
                _ => {
                    let b: &[u8] = match s.name {
                        b".rel.text" => &rel_text,
                        b".rel.rodata" => &rel_rodata,
                        b".rel.data" => &rel_data,
                        #[cfg(not(feature = "board"))]
                        b".init_array" => init,
                        #[cfg(not(feature = "board"))]
                        b".rel.init_array" => &rel_init,
                        b".symtab" => &symtab,
                        b".strtab" => &self.strtab,
                        b".ARM.attributes" => &attrs,
                        _ => &shstrtab,
                    };
                    w.put(b)
                }
            }
        }
        w.pad_to(shoff);
        w.put(&[0u8; 40]);
        for (i, s) in shs.iter().enumerate() {
            let mut h = [0u8; 40];
            for (k, v) in [names[i], s.typ, s.flags, 0, offs[i], s.size, s.link, s.info, s.align, s.entsize]
                .iter()
                .enumerate()
            {
                h[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            w.put(&h);
        }
    }
}

struct Writer<'a> {
    out: &'a mut dyn FnMut(&[u8]),
    pos: u32,
}

impl Writer<'_> {
    fn put(&mut self, b: &[u8]) {
        (self.out)(b);
        self.pos += b.len() as u32;
    }

    fn pad_to(&mut self, pos: u32) {
        const Z: [u8; 16] = [0; 16];
        while self.pos < pos {
            let n = ((pos - self.pos) as usize).min(16);
            self.put(&Z[..n]);
        }
    }
}

#[cfg(not(feature = "board"))]
impl Obj<Vec<u8>> {
    /// A library's object as `ar` members, so that a program links only
    /// the code it uses (tcc has no --gc-sections; it loads a member when
    /// it defines a symbol still undefined, until none does). Each global
    /// symbol's bytes (its function or object, up to the next symbol) are
    /// a member; a local referred to from one place goes with it, one
    /// referred to from more is made global (`prefix.N`, the build id's
    /// symbol as the prefix: no other object has those names) in a member
    /// of its own, and one nothing refers to is left out. A function's
    /// offset mod 4 is kept (its literal pools' alignment), an object's
    /// alignment is what its offset had, and a function's calls
    /// must be relocations ([`Obj::keep_calls`]). Host only (`-Z
    /// build-std`).
    pub fn split(&self, prefix: &str) -> Vec<Vec<u8>> {
        let lens = [self.text.len() as u32, self.rodata.len() as u32, self.data.len() as u32, self.bss, self.init.0.len() as u32];
        // units: (section, start, end, symbols), by section and start
        let mut starts: Vec<(Sec, u32, usize)> = Vec::new();
        for (i, s) in self.syms.iter().enumerate() {
            if s.sec != Sec::Undef {
                starts.push((s.sec, if s.sec == Sec::Text { s.value & !1 } else { s.value }, i));
            }
        }
        starts.sort_by_key(|u| (u.0 as u8, u.1, u.2));
        let mut units: Vec<(Sec, u32, u32, Vec<usize>)> = Vec::new();
        for (sec, at, i) in starts {
            match units.last_mut() {
                Some(u) if u.0 == sec && u.1 == at => u.3.push(i),
                // the first of a section takes what lies before it too
                Some(u) if u.0 == sec => units.push((sec, at, 0, alloc::vec![i])),
                _ => units.push((sec, 0, 0, alloc::vec![i])),
            }
        }
        for k in 0..units.len() {
            let sec = units[k].0;
            units[k].2 = match units.get(k + 1) {
                Some(n) if n.0 == sec => n.1,
                _ => lens[sec as usize - 1],
            };
        }
        let mut unit_of = alloc::vec![usize::MAX; self.syms.len()];
        for (k, u) in units.iter().enumerate() {
            for &i in &u.3 {
                unit_of[i] = k;
            }
        }
        let find = |sec: Sec, off: u32| units.iter().position(|u| u.0 == sec && u.1 <= off && off < u.2);
        // each relocation's unit, and who refers to whom
        let mut rels: Vec<(usize, RelRec)> = Vec::new();
        for (r, sec) in self.rels.iter().chain([&self.init.1]).zip([Sec::Text, Sec::Rodata, Sec::Data, Sec::InitArray]) {
            for x in r {
                if let Some(k) = find(sec, x.off) {
                    rels.push((k, *x));
                }
            }
        }
        let mut refs: Vec<Vec<usize>> = alloc::vec![Vec::new(); units.len()];
        for (k, r) in &rels {
            let t = unit_of[r.sym.0 as usize];
            if t != usize::MAX && t != *k && !refs[t].contains(k) {
                refs[t].push(*k);
            }
        }
        // members: a unit with a global is one; a local joins its one
        // referrer's; a local with more referrers is promoted
        let mut home = alloc::vec![usize::MAX; units.len()];
        let mut promoted = alloc::vec![false; self.syms.len()];
        for (k, u) in units.iter().enumerate() {
            if u.3.iter().any(|&i| self.syms[i].global) {
                home[k] = k;
            }
        }
        loop {
            let mut changed = false;
            for k in 0..units.len() {
                if home[k] == usize::MAX {
                    if let [r] = refs[k][..] {
                        if home[r] != usize::MAX {
                            home[k] = home[r];
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                let shared: Vec<usize> = (0..units.len()).filter(|&k| home[k] == usize::MAX && refs[k].len() > 1).collect();
                if shared.is_empty() {
                    break;
                }
                for k in shared {
                    home[k] = k;
                    for &i in &units[k].3 {
                        promoted[i] = true;
                    }
                }
            }
        }
        let name = |i: usize| -> Vec<u8> {
            if promoted[i] {
                return alloc::format!("{prefix}.{i}").into_bytes();
            }
            let n = &self.strtab[self.syms[i].name as usize..];
            n[..n.iter().position(|&b| b == 0).unwrap_or(0)].to_vec()
        };
        let mut members = Vec::new();
        for root in 0..units.len() {
            if home[root] != root {
                continue;
            }
            let mut m = Obj::in_memory();
            m.align = self.align;
            m.text_data = false;
            let mut map = alloc::vec![None; self.syms.len()];
            // where each of the member's units went
            let mut base = alloc::vec![0u32; units.len()];
            for (k, u) in units.iter().enumerate() {
                if home[k] != root {
                    continue;
                }
                let (start, end) = (u.1, u.2);
                // data: the alignment its offset had (at most 8)
                let align = if start == 0 { 8 } else { (1 << start.trailing_zeros()).min(8) };
                let at = match u.0 {
                    Sec::Text => {
                        while m.text.len() % 4 != start as usize % 4 {
                            m.text.extend_from_slice(&0xBF00u16.to_le_bytes());
                        }
                        let at = m.text.len() as u32;
                        // the mapping symbols: the state at the start, then
                        // the changes inside
                        let d = self.maps.iter().rev().find(|x| x.0 <= start).is_some_and(|x| x.1);
                        m.maps.push((at, d));
                        for &(o, d) in self.maps.iter().filter(|x| x.0 > start && x.0 < end) {
                            m.maps.push((at + o - start, d));
                        }
                        m.text.extend_from_slice(&self.text[start as usize..end as usize]);
                        at
                    }
                    Sec::Bss => {
                        while m.bss % align != 0 {
                            m.bss += 1;
                        }
                        m.bss += end - start;
                        m.bss - (end - start)
                    }
                    sec => {
                        let src = match sec {
                            Sec::Rodata => &self.rodata,
                            Sec::Data => &self.data,
                            _ => &self.init.0,
                        };
                        let b = m.sec_buf(sec);
                        while b.len() as u32 % align != 0 {
                            b.push(0);
                        }
                        let at = b.len() as u32;
                        b.extend_from_slice(&src[start as usize..end as usize]);
                        at
                    }
                };
                base[k] = at;
                for &i in &u.3 {
                    let s = self.syms[i];
                    let n = m.declare(&name(i), if s.global || promoted[i] { Bind::Global } else { Bind::Local });
                    // (a function's value has the Thumb bit)
                    let t = if s.sec == Sec::Text { s.value & 1 } else { 0 };
                    m.define(n, s.sec, (at + (s.value - t) - start) | t, s.size, s.kind);
                    map[i] = Some(n);
                }
            }
            for (k, r) in &rels {
                if home[*k] != root {
                    continue;
                }
                let t = r.sym.0 as usize;
                let sym = match map[t] {
                    Some(n) => n,
                    None => {
                        let n = m.declare(&name(t), Bind::Global);
                        map[t] = Some(n);
                        n
                    }
                };
                let u = &units[*k];
                let rec = RelRec { off: base[*k] + r.off - u.1, sym, rel: r.rel };
                match u.0 {
                    Sec::Text => m.rels[0].push(rec),
                    Sec::Rodata => m.rels[1].push(rec),
                    Sec::InitArray => m.init.1.push(rec),
                    _ => m.rels[2].push(rec),
                }
            }
            members.push(m.to_vec());
        }
        members
    }
}

/// An `ar` archive (`libstd.a`) of `members` (objects), with the GNU
/// symbol index that tcc's linker reads (the `/` member: each global
/// symbol a member defines, and that member's offset). Host only (`-Z
/// build-std`).
#[cfg(not(feature = "board"))]
pub fn archive(members: &[Vec<u8>]) -> Vec<u8> {
    let header = |out: &mut Vec<u8>, name: &str, size: usize| {
        let mut h = [b' '; 60];
        h[..name.len()].copy_from_slice(name.as_bytes());
        for (at, v) in [(16, "0"), (28, "0"), (34, "0"), (40, "644")] {
            h[at..at + v.len()].copy_from_slice(v.as_bytes());
        }
        let sz = alloc::format!("{size}");
        h[48..48 + sz.len()].copy_from_slice(sz.as_bytes());
        h[58..].copy_from_slice(b"`\n");
        out.extend_from_slice(&h);
    };
    let names: Vec<Vec<Vec<u8>>> = members.iter().map(|m| defined_globals(m)).collect();
    let count: usize = names.iter().map(|n| n.len()).sum();
    let strs: usize = names.iter().flatten().map(|n| n.len() + 1).sum();
    let isize = 4 + 4 * count + strs;
    let mut index = Vec::with_capacity(isize);
    index.extend_from_slice(&(count as u32).to_be_bytes());
    // each member's offset: after the magic and the index, in order
    let mut at = 8 + 60 + isize + isize % 2;
    for (m, n) in members.iter().zip(&names) {
        for _ in n {
            index.extend_from_slice(&(at as u32).to_be_bytes());
        }
        at += 60 + m.len() + m.len() % 2;
    }
    for n in names.iter().flatten() {
        index.extend_from_slice(n);
        index.push(0);
    }
    let mut out = b"!<arch>\n".to_vec();
    header(&mut out, "/", index.len());
    out.extend_from_slice(&index);
    if out.len() % 2 != 0 {
        out.push(b'\n');
    }
    for (k, m) in members.iter().enumerate() {
        header(&mut out, &alloc::format!("{k}.o/"), m.len());
        out.extend_from_slice(m);
        if out.len() % 2 != 0 {
            out.push(b'\n');
        }
    }
    out
}

/// The global symbols an object defines (its `.symtab`'s).
#[cfg(not(feature = "board"))]
pub fn defined_globals(obj: &[u8]) -> Vec<Vec<u8>> {
    syms_of(obj).into_iter().filter(|s| s.1 && s.2).map(|s| s.0).collect()
}

/// An object's named symbols: (name, global, defined).
#[cfg(not(feature = "board"))]
pub fn syms_of(obj: &[u8]) -> Vec<(Vec<u8>, bool, bool)> {
    let w16 = |o: usize| u16::from_le_bytes([obj[o], obj[o + 1]]) as usize;
    let w32 = |o: usize| u32::from_le_bytes([obj[o], obj[o + 1], obj[o + 2], obj[o + 3]]) as usize;
    let mut out = Vec::new();
    let (shoff, shnum) = (w32(0x20), w16(0x30));
    for i in 0..shnum {
        let sh = shoff + 40 * i;
        if w32(sh + 4) != SHT_SYMTAB as usize {
            continue;
        }
        let (off, size, link) = (w32(sh + 16), w32(sh + 20), w32(sh + 24));
        let strs = w32(shoff + 40 * link + 16);
        for s in (off..off + size).step_by(16) {
            let (name, info, shndx) = (w32(s), obj[s + 12], w16(s + 14));
            let n = &obj[strs + name..];
            let n = &n[..n.iter().position(|&b| b == 0).unwrap_or(n.len())];
            if !n.is_empty() && info & 15 != STT_SECTION {
                out.push((n.to_vec(), info >> 4 == STB_GLOBAL, shndx != 0));
            }
        }
    }
    out
}
