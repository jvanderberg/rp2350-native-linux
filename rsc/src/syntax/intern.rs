//! The string interner: identifiers, lifetimes and labels become [`Sym`]s.
//!
//! One interner serves a whole compilation (the crate index and every body
//! arena), so a `Sym` means the same string everywhere. The names the
//! compiler itself looks for (path keywords, built-in macros) are interned
//! first, at fixed indexes, as the constants in [`sym`].
//!
//! A block of strings can stay outside it until used (std.rmeta's, item
//! 8): each has its symbol, but a place in the table only once it was
//! asked for (G262: the block's own hash index, [`LazyStrs::find`], finds
//! the others), and its bytes are read through a [`LazyStrs`] on the
//! first `get`, into an append-only arena.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, UnsafeCell};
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

/// A block of distinct strings (std.rmeta's: the writer's interner), read
/// one at a time when used.
pub trait LazyStrs {
    /// String `k` of the block.
    fn read(&self, k: u32) -> Vec<u8>;
    /// The index of the block's string `s` ([`hash`] `h`), if it has it.
    fn find(&self, s: &[u8], h: u32) -> Option<u32>;
}

/// The lazy strings read: each a 2-byte length (they are names) and the
/// bytes. A place is chunk << 11 | offset.
///
/// Its invariants, which make `get`'s slices sound:
/// - a chunk is written only past its fill, so what a slice covers is
///   never written again;
/// - chunks are never moved or freed but in `Drop`, so a slice lives as
///   long as the interner (`get` borrows it);
/// - one thread: the interner is `!Sync` (and `!Send`: an `Rc`), so no
///   access to `chunks` overlaps another.
struct Arena {
    /// (start, capacity) of each chunk, from `Box<[u8]>`s (no reference
    /// into the Vec lives past a call: one thread, `!Sync`)
    chunks: UnsafeCell<Vec<(*mut u8, usize)>>,
    /// bytes used of the last chunk
    fill: Cell<usize>,
}

/// A small class of the board's allocator.
const CHUNK: usize = 2048;

impl Arena {
    fn push(&self, s: &[u8]) -> u32 {
        debug_assert!(s.len() <= 0xffff, "a lazy string of {} bytes: not a name", s.len());
        let s = &s[..s.len().min(0xffff)];
        let h = (s.len() as u16).to_le_bytes();
        let need = 2 + s.len();
        // SAFETY: see `chunks`
        let ch = unsafe { &mut *self.chunks.get() };
        if ch.last().is_none_or(|c| self.fill.get() + need > c.1) {
            let cap = need.max(CHUNK);
            let b = alloc::vec![0u8; cap].into_boxed_slice();
            ch.push((alloc::boxed::Box::into_raw(b) as *mut u8, cap));
            self.fill.set(0);
        }
        let (base, off) = (ch[ch.len() - 1].0, self.fill.get());
        // SAFETY: off + need <= the chunk's capacity, and no slice handed
        // out covers these bytes (they are past the fill)
        unsafe {
            core::ptr::copy_nonoverlapping(h.as_ptr(), base.add(off), 2);
            core::ptr::copy_nonoverlapping(s.as_ptr(), base.add(off + 2), s.len());
        }
        self.fill.set(off + need);
        ((ch.len() - 1) << 11 | off) as u32
    }

    fn get(&self, p: u32) -> &[u8] {
        // SAFETY: see `chunks`
        let (base, _) = unsafe { (&*self.chunks.get())[(p >> 11) as usize] };
        // SAFETY: `push` wrote a length and that many bytes at the place,
        // which are never written again or freed before the arena is
        // dropped (it takes `&mut`, so no slice outlives it)
        unsafe {
            let q = base.add((p & 0x7ff) as usize);
            core::slice::from_raw_parts(q.add(2), u16::from_le_bytes([*q, *q.add(1)]) as usize)
        }
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        for &(b, n) in self.chunks.get_mut().iter() {
            // SAFETY: each chunk is a `Box<[u8]>` of `n` bytes, freed once
            unsafe { drop(alloc::boxed::Box::from_raw(core::ptr::slice_from_raw_parts_mut(b, n))) }
        }
    }
}

/// The lazy block: symbols `lo..lo + at.len()`.
struct Lazy {
    src: Rc<dyn LazyStrs>,
    lo: u32,
    /// the strings that were symbols before the block (no symbol of it):
    /// their indexes, in order
    dups: Vec<u32>,
    /// per symbol: 2k + 1 while unread (string k of `src`), else 2r: its
    /// place in the arena is `places[r]` (F3c: 2 bytes a symbol)
    at: Vec<Cell<u16>>,
    places: UnsafeCell<Vec<u32>>,
    arena: Arena,
}

/// A lazy block holds fewer strings (`at` is 15 bits and a tag).
const MAX_LAZY: usize = 1 << 15;

impl Lazy {
    /// Unread symbol `v`'s string index, or a read one's place.
    fn place(&self, v: u16) -> Result<u32, u32> {
        // SAFETY: one thread, and no reference into `places` lives past
        // a call (as `Arena::chunks`)
        let pl = unsafe { &*self.places.get() };
        if v & 1 == 0 {
            Ok(pl[(v >> 1) as usize])
        } else {
            Err((v >> 1) as u32)
        }
    }
}

/// A table entry: the hash's top 12 bits (the fingerprint: a probe reads
/// a lazy string for one in 4096 others), and the symbol index + 1 below
/// them.
const TAG: u32 = 0xfff0_0000;

pub struct Interner {
    bytes: Vec<u8>,
    /// end offset of each symbol's bytes (but the lazy block's); the n-th
    /// is `bytes[ends[n-1]..ends[n]]`
    ends: Vec<u32>,
    /// open addressing: 0 = empty, else the hash's top bits (`TAG`) and
    /// symbol index + 1; at most 3/4 full (`used` entries)
    table: Vec<u32>,
    used: usize,
    lazy: Option<Lazy>,
}

/// A probe's first slot of `n`: from the hash's low 20 bits (the top
/// ones are the fingerprint).
fn start(h: u32, n: usize) -> usize {
    ((h & 0xf_ffff) as u64 * n as u64 >> 20) as usize
}

/// FNV-1a (the table's, and a lazy block's index, [`LazyStrs::find`]).
pub fn hash(s: &[u8]) -> u32 {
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
        Interner { bytes: Vec::new(), ends: Vec::new(), table: Vec::new(), used: 0, lazy: None }
    }

    pub fn new() -> Interner {
        let mut it = Interner { bytes: Vec::with_capacity(4096), ends: Vec::with_capacity(256), table: Vec::new(), used: 0, lazy: None };
        it.table.resize(512, 0);
        for s in PREDEFINED.iter() {
            it.intern(s.as_bytes());
        }
        it
    }

    pub fn len(&self) -> usize {
        self.ends.len() + self.lazy.as_ref().map_or(0, |z| z.at.len())
    }

    /// Room for `n` more symbols of at most `bytes` bytes in all, so that
    /// interning them grows nothing (std.rmeta's strings, all at once).
    pub fn reserve(&mut self, n: usize, bytes: usize) {
        self.bytes.reserve(bytes);
        self.ends.reserve(n);
        if self.table.is_empty() {
            self.table.resize(512, 0);
        }
        while (self.used + n) * 4 > self.table.len() * 3 {
            self.grow();
        }
    }

    /// Bytes of heap the interner holds (for the memory measurements).
    pub fn heap_bytes(&self) -> usize {
        // SAFETY: see `Arena::chunks`
        let z = self.lazy.as_ref().map_or(0, |z| 2 * z.at.capacity() + 4 * unsafe { &*z.places.get() }.capacity() + unsafe { &*z.arena.chunks.get() }.iter().map(|c| c.1).sum::<usize>());
        self.bytes.capacity() + 4 * self.ends.capacity() + 4 * self.table.capacity() + z
    }

    /// The lazy block (once): the `n` strings of `src` are symbols from
    /// here on, in order, but those that are symbols already: (index,
    /// symbol) of each, in order. None: there is one, or `n` is too many.
    pub fn begin_lazy(&mut self, src: Rc<dyn LazyStrs>, n: usize) -> Option<Vec<(u32, Sym)>> {
        if self.lazy.is_some() || n >= MAX_LAZY {
            return None;
        }
        let mut dups = Vec::new();
        for i in 0..self.ends.len() {
            let s = self.get(Sym::from_index(i as u32));
            if let Some(k) = src.find(s, hash(s)).filter(|&k| (k as usize) < n) {
                // in order (a few: no sort's code)
                let at = dups.partition_point(|d: &(u32, Sym)| d.0 < k);
                dups.insert(at, (k, Sym::from_index(i as u32)));
            }
        }
        let mut at = Vec::with_capacity(n - dups.len());
        let mut d = dups.iter().map(|d| d.0).peekable();
        for k in 0..n as u32 {
            if d.next_if_eq(&k).is_none() {
                at.push(Cell::new((2 * k + 1) as u16));
            }
        }
        let (lo, dups_k) = (self.len() as u32, dups.iter().map(|d| d.0).collect());
        self.lazy = Some(Lazy { src, lo, dups: dups_k, at, places: UnsafeCell::default(), arena: Arena { chunks: UnsafeCell::new(Vec::new()), fill: Cell::new(0) } });
        Some(dups)
    }

    /// The lazy block's symbol for `s` (hash `h`), if it has one; its
    /// bytes kept (a rehash reads nothing).
    #[inline(never)]
    fn lazy_find(&self, s: &[u8], h: u32) -> Option<u32> {
        let z = self.lazy.as_ref()?;
        let k = z.src.find(s, h)?;
        let j = k as usize - z.dups.partition_point(|&d| d < k);
        let c = z.at.get(j)?;
        match z.place(c.get()) {
            Ok(_) => {}
            Err(x) if x == k => {
                let p = z.arena.push(s);
                // SAFETY: as in `Lazy::place`
                let pl = unsafe { &mut *z.places.get() };
                c.set(2 * pl.len() as u16);
                pl.push(p);
            }
            Err(_) => return None,
        }
        Some(z.lo + j as u32)
    }

    pub fn get(&self, s: Sym) -> &[u8] {
        let mut i = s.index();
        if let Some(z) = &self.lazy {
            if let Some(j) = i.checked_sub(z.lo as usize) {
                match z.at.get(j) {
                    Some(c) => {
                        let p = match z.place(c.get()) {
                            Ok(p) => p,
                            Err(k) => {
                                let p = z.arena.push(&z.src.read(k));
                                // SAFETY: as in `Lazy::place`
                                let pl = unsafe { &mut *z.places.get() };
                                c.set(2 * pl.len() as u16);
                                pl.push(p);
                                p
                            }
                        };
                        return z.arena.get(p);
                    }
                    None => i -= z.at.len(),
                }
            }
        }
        let lo = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.bytes[lo..self.ends[i] as usize]
    }

    pub fn str(&self, s: Sym) -> &str {
        match core::str::from_utf8(self.get(s)) {
            Ok(t) => t,
            Err(_) => "\u{fffd}",
        }
    }

    /// `s`'s symbol, or the empty slot where it would go.
    fn find(&self, s: &[u8], h: u32) -> Result<Sym, usize> {
        let n = self.table.len();
        let mut slot = start(h, n);
        loop {
            let e = self.table[slot];
            if e == 0 {
                return Err(slot);
            }
            let sym = Sym::from_index((e & !TAG) - 1);
            if e & TAG == h & TAG && self.get(sym) == s {
                return Ok(sym);
            }
            slot += 1;
            if slot == n {
                slot = 0;
            }
        }
    }

    pub fn lookup(&self, s: &[u8]) -> Option<Sym> {
        if self.table.is_empty() {
            return None;
        }
        let h = hash(s);
        self.find(s, h).ok().or_else(|| self.lazy_find(s, h).map(Sym::from_index))
    }

    /// `s`'s symbol, a new one when it has none.
    pub fn intern(&mut self, s: &[u8]) -> Sym {
        if self.table.is_empty() {
            self.table.resize(512, 0);
        }
        let h = hash(s);
        let slot = match self.find(s, h) {
            Ok(sym) => return sym,
            Err(slot) => slot,
        };
        let idx = match self.lazy_find(s, h) {
            Some(i) => i,
            None => {
                let i = self.len() as u32;
                assert!(i < !TAG, "too many symbols");
                self.bytes.extend_from_slice(s);
                self.ends.push(self.bytes.len() as u32);
                i
            }
        };
        self.table[slot] = h & TAG | (idx + 1);
        self.used += 1;
        if self.used * 4 > self.table.len() * 3 {
            self.grow();
        }
        Sym::from_index(idx)
    }

    fn grow(&mut self) {
        // half again (F3c: not double)
        let n = self.table.len() * 3 / 2;
        let mut t = Vec::new();
        t.resize(n, 0u32);
        let mut used = 0;
        let mut put = |h: u32, i: usize| {
            used += 1;
            let mut slot = start(h, n);
            while t[slot] != 0 {
                slot += 1;
                if slot == n {
                    slot = 0;
                }
            }
            t[slot] = h & TAG | (i as u32 + 1);
        };
        let (lo, nl) = self.lazy.as_ref().map_or((usize::MAX, 0), |z| (z.lo as usize, z.at.len()));
        for e in 0..self.ends.len() {
            let a = if e == 0 { 0 } else { self.ends[e - 1] as usize };
            put(hash(&self.bytes[a..self.ends[e] as usize]), if e < lo { e } else { e + nl });
        }
        // the block's that were read (the others: through its index)
        if let Some(z) = &self.lazy {
            for (j, c) in z.at.iter().enumerate() {
                if let Ok(p) = z.place(c.get()) {
                    put(hash(z.arena.get(p)), lo + j);
                }
            }
        }
        self.table = t;
        self.used = used;
    }
}

impl Default for Interner {
    fn default() -> Interner {
        Interner::new()
    }
}
