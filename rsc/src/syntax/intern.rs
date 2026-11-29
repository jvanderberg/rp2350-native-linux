//! The string interner: identifiers, lifetimes and labels become [`Sym`]s.
//!
//! One interner serves a whole compilation (the crate index and every body
//! arena), so a `Sym` means the same string everywhere. The names the
//! compiler itself looks for (path keywords, built-in macros) are interned
//! first, at fixed indexes, as the constants in [`sym`].

use alloc::vec::Vec;
use core::num::NonZeroU32;

/// An interned string. Lifetimes and labels keep their `'` (`'a`, `'static`);
/// raw identifiers drop their `r#` (`r#type` is the symbol `type`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Sym(NonZeroU32);

impl Sym {
    pub const fn from_index(i: u32) -> Sym {
        Sym(NonZeroU32::MIN.saturating_add(i))
    }
    pub const fn index(self) -> usize {
        (self.0.get() - 1) as usize
    }
}

/// The pre-interned symbols, in the order of [`PREDEFINED`].
pub mod sym {
    use super::Sym;
    pub const SELF_LOWER: Sym = Sym::from_index(0);
    pub const SELF_UPPER: Sym = Sym::from_index(1);
    pub const SUPER: Sym = Sym::from_index(2);
    pub const CRATE: Sym = Sym::from_index(3);
    pub const UNDERSCORE: Sym = Sym::from_index(4);
    pub const STATIC_LT: Sym = Sym::from_index(5);
    pub const ANON_LT: Sym = Sym::from_index(6);
    pub const C: Sym = Sym::from_index(7);
    pub const UNION: Sym = Sym::from_index(8);
    pub const AUTO: Sym = Sym::from_index(9);
    pub const DEFAULT: Sym = Sym::from_index(10);
    pub const MACRO_RULES: Sym = Sym::from_index(11);
    pub const RAW: Sym = Sym::from_index(12);
    pub const SAFE: Sym = Sym::from_index(13);
    // built-in macros (plan 3.1), contiguous so a range test finds them
    pub const PRINTLN: Sym = Sym::from_index(14);
    pub const PRINT: Sym = Sym::from_index(15);
    pub const EPRINTLN: Sym = Sym::from_index(16);
    pub const EPRINT: Sym = Sym::from_index(17);
    pub const FORMAT: Sym = Sym::from_index(18);
    pub const PANIC: Sym = Sym::from_index(19);
    pub const UNREACHABLE: Sym = Sym::from_index(20);
    pub const TODO: Sym = Sym::from_index(21);
    pub const UNIMPLEMENTED: Sym = Sym::from_index(22);
    pub const WRITE: Sym = Sym::from_index(23);
    pub const WRITELN: Sym = Sym::from_index(24);
    pub const ASSERT: Sym = Sym::from_index(25);
    pub const DEBUG_ASSERT: Sym = Sym::from_index(26);
    pub const ASSERT_EQ: Sym = Sym::from_index(27);
    pub const ASSERT_NE: Sym = Sym::from_index(28);
    pub const DEBUG_ASSERT_EQ: Sym = Sym::from_index(29);
    pub const DEBUG_ASSERT_NE: Sym = Sym::from_index(30);
    pub const VEC: Sym = Sym::from_index(31);
    pub const MATCHES: Sym = Sym::from_index(32);
    pub const DOC: Sym = Sym::from_index(33);
}

pub const PREDEFINED: [&str; 34] = [
    "self", "Self", "super", "crate", "_", "'static", "'_", "C", "union", "auto", "default",
    "macro_rules", "raw", "safe", "println", "print", "eprintln", "eprint", "format", "panic",
    "unreachable", "todo", "unimplemented", "write", "writeln", "assert", "debug_assert",
    "assert_eq", "assert_ne", "debug_assert_eq", "debug_assert_ne", "vec", "matches", "doc",
];

pub struct Interner {
    bytes: Vec<u8>,
    /// end offset of each symbol's bytes; symbol i is `bytes[ends[i-1]..ends[i]]`
    ends: Vec<u32>,
    /// open addressing: 0 = empty, else symbol index + 1
    table: Vec<u32>,
}

fn hash(s: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in s {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

impl Interner {
    /// An interner holding nothing, not even the predefined symbols; it
    /// allocates nothing. Only for moving a real one out of a `&mut`.
    pub const fn empty() -> Interner {
        Interner { bytes: Vec::new(), ends: Vec::new(), table: Vec::new() }
    }

    pub fn new() -> Interner {
        let mut it = Interner { bytes: Vec::with_capacity(4096), ends: Vec::with_capacity(256), table: Vec::new() };
        it.table.resize(512, 0);
        for s in PREDEFINED.iter() {
            it.intern(s.as_bytes());
        }
        it
    }

    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// Room for `n` more symbols of at most `bytes` bytes in all, so that
    /// interning them grows nothing (std.rmeta's strings, all at once).
    pub fn reserve(&mut self, n: usize, bytes: usize) {
        self.bytes.reserve(bytes);
        self.ends.reserve(n);
        if self.table.is_empty() {
            self.table.resize(512, 0);
        }
        while (self.ends.len() + n) * 2 > self.table.len() {
            self.grow();
        }
    }

    /// Bytes of heap the interner holds (for the memory measurements).
    pub fn heap_bytes(&self) -> usize {
        self.bytes.capacity() + 4 * self.ends.capacity() + 4 * self.table.capacity()
    }

    pub fn get(&self, s: Sym) -> &[u8] {
        let i = s.index();
        let lo = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.bytes[lo..self.ends[i] as usize]
    }

    pub fn str(&self, s: Sym) -> &str {
        match core::str::from_utf8(self.get(s)) {
            Ok(t) => t,
            Err(_) => "\u{fffd}",
        }
    }

    pub fn lookup(&self, s: &[u8]) -> Option<Sym> {
        if self.table.is_empty() {
            return None;
        }
        let mask = self.table.len() - 1;
        let mut slot = hash(s) as usize & mask;
        loop {
            let e = self.table[slot];
            if e == 0 {
                return None;
            }
            let sym = Sym::from_index(e - 1);
            if self.get(sym) == s {
                return Some(sym);
            }
            slot = (slot + 1) & mask;
        }
    }

    pub fn intern(&mut self, s: &[u8]) -> Sym {
        if self.table.is_empty() {
            self.table.resize(512, 0);
        }
        let mask = self.table.len() - 1;
        let mut slot = hash(s) as usize & mask;
        loop {
            let e = self.table[slot];
            if e == 0 {
                break;
            }
            let sym = Sym::from_index(e - 1);
            if self.get(sym) == s {
                return sym;
            }
            slot = (slot + 1) & mask;
        }
        let idx = self.ends.len() as u32;
        self.bytes.extend_from_slice(s);
        self.ends.push(self.bytes.len() as u32);
        self.table[slot] = idx + 1;
        if self.ends.len() * 2 > self.table.len() {
            self.grow();
        }
        Sym::from_index(idx)
    }

    fn grow(&mut self) {
        let n = self.table.len() * 2;
        let mut t = Vec::new();
        t.resize(n, 0u32);
        let mask = n - 1;
        for i in 0..self.ends.len() {
            let mut slot = hash(self.get(Sym::from_index(i as u32))) as usize & mask;
            while t[slot] != 0 {
                slot = (slot + 1) & mask;
            }
            t[slot] = i as u32 + 1;
        }
        self.table = t;
    }
}

impl Default for Interner {
    fn default() -> Interner {
        Interner::new()
    }
}
