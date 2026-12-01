//! Small shared helpers, kept out of line and monomorphic for the
//! board's text.

use alloc::vec::Vec;

/// Sort in place: a heapsort, a few hundred bytes of text where each
/// `sort_unstable` instantiation is 2-5 KiB (the board's text is scarce).
/// Not stable; pack a compound key into the u64 (`a << 32 | b` sorts as
/// `(a, b)`).
pub fn sort_u64(v: &mut [u64]) {
    fn down(v: &mut [u64], mut i: usize, n: usize) {
        loop {
            let mut c = 2 * i + 1;
            if c >= n {
                return;
            }
            if c + 1 < n && v[c + 1] > v[c] {
                c += 1;
            }
            if v[i] >= v[c] {
                return;
            }
            v.swap(i, c);
            i = c;
        }
    }
    let n = v.len();
    for i in (0..n / 2).rev() {
        down(v, i, n);
    }
    for end in (1..n).rev() {
        v.swap(0, end);
        down(v, 0, end);
    }
}

/// A map from u32 ids (`Sym`, `FnId`, `TyId`: never `u32::MAX`) to u32
/// values: open addressing, linear probing, grown at 3/4 load. For tables
/// whose keys are a few of a large id space (the crate's ids come after
/// std's): a dense Vec indexed by the id spans all of std's ids at the
/// first use. One monomorphic type, for the board's text.
#[derive(Default, Clone)]
pub struct IdMap {
    t: Vec<(u32, u32)>,
    n: usize,
}

const EMPTY: u32 = u32::MAX;

impl IdMap {
    /// The slot holding `key`, or the empty one where it goes (`t` not empty).
    #[inline(never)]
    fn slot(&self, key: u32) -> usize {
        let m = self.t.len() - 1;
        let mut i = (key.wrapping_mul(0x9e37_79b1) >> (32 - self.t.len().trailing_zeros())) as usize;
        loop {
            let k = self.t[i].0;
            if k == key || k == EMPTY {
                return i;
            }
            i = (i + 1) & m;
        }
    }

    #[inline(never)]
    pub fn get(&self, key: u32) -> Option<u32> {
        if self.t.is_empty() {
            return None;
        }
        let s = self.t[self.slot(key)];
        if s.0 == key { Some(s.1) } else { None }
    }

    #[inline(never)]
    pub fn insert(&mut self, key: u32, val: u32) {
        debug_assert!(key != EMPTY);
        if (self.n + 1) * 4 > self.t.len() * 3 {
            let old = core::mem::take(&mut self.t);
            self.t = alloc::vec![(EMPTY, 0); (old.len() * 2).max(16)];
            for (k, v) in old {
                if k != EMPTY {
                    let i = self.slot(k);
                    self.t[i] = (k, v);
                }
            }
        }
        let i = self.slot(key);
        if self.t[i].0 == EMPTY {
            self.n += 1;
        }
        self.t[i] = (key, val);
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The (key, value) pairs, in no order.
    pub fn iter(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.t.iter().copied().filter(|x| x.0 != EMPTY)
    }
}

/// A Vec in pages of `P` (each its own allocation): growing never copies
/// and leaves no hole, and the slack is under one page. A big Vec that
/// doubles copies itself (no mremap on the board) and its old block is a
/// hole below the new one, which the ATRANS block's size counts (G198:
/// std_btree needed 2.5 MiB of block for 1.5 MiB of heap).
#[derive(Clone, Debug)]
pub struct Paged<T, const P: usize> {
    pages: Vec<Vec<T>>,
    n: usize,
}

impl<T, const P: usize> Default for Paged<T, P> {
    fn default() -> Self {
        Paged { pages: Vec::new(), n: 0 }
    }
}

impl<T, const P: usize> Paged<T, P> {
    pub fn len(&self) -> usize {
        self.n
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    pub fn push(&mut self, x: T) {
        if self.n % P == 0 {
            self.pages.push(Vec::with_capacity(P));
        }
        self.pages[self.n / P].push(x);
        self.n += 1;
    }
    pub fn get(&self, i: usize) -> Option<&T> {
        self.pages.get(i / P).and_then(|p| p.get(i % P))
    }
    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        self.pages.get_mut(i / P).and_then(|p| p.get_mut(i % P))
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.pages.iter().flatten()
    }
}

impl<T, const P: usize> core::ops::Index<usize> for Paged<T, P> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.pages[i / P][i % P]
    }
}

impl<T, const P: usize> core::ops::IndexMut<usize> for Paged<T, P> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.pages[i / P][i % P]
    }
}

/// Values for ids `0..n`, each made on first use and kept: a library's
/// fns and FnInfos (std has ~2,700; a compile decodes a few dozen to a few
/// hundred). Sparse: an [`IdMap`] from the id to its box, not a slot per
/// id (C5: 4 B a fn, ~11 KB a table, for fns never used).
pub struct LazySlots<T> {
    n: u32,
    at: core::cell::RefCell<IdMap>,
    items: core::cell::RefCell<Vec<alloc::boxed::Box<T>>>,
}

impl<T> Default for LazySlots<T> {
    fn default() -> Self {
        LazySlots::new(0)
    }
}

impl<T: Clone> Clone for LazySlots<T> {
    fn clone(&self) -> Self {
        LazySlots { n: self.n, at: core::cell::RefCell::new(self.at.borrow().clone()), items: core::cell::RefCell::new(self.items.borrow().clone()) }
    }
}

impl<T> LazySlots<T> {
    pub fn new(n: u32) -> Self {
        LazySlots { n, at: Default::default(), items: Default::default() }
    }
    pub fn len(&self) -> usize {
        self.n as usize
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    /// The value for `i` (< len), made by `f` the first time.
    pub fn get_or_init(&self, i: u32, f: impl FnOnce() -> T) -> &T {
        if let Some(k) = self.at.borrow().get(i) {
            return self.item(k);
        }
        // (no borrow held while `f` runs: it may ask for others)
        let v = alloc::boxed::Box::new(f());
        if let Some(k) = self.at.borrow().get(i) {
            return self.item(k);
        }
        let k = {
            let mut items = self.items.borrow_mut();
            items.push(v);
            items.len() as u32 - 1
        };
        self.at.borrow_mut().insert(i, k);
        self.item(k)
    }
    fn item(&self, k: u32) -> &T {
        let p: *const T = &*self.items.borrow()[k as usize];
        // SAFETY: a box is only ever pushed, never removed or replaced
        // while `self` is shared (only `get_mut`, under `&mut self`, reaches
        // one mutably), and its value doesn't move when `items` grows. So
        // the value lives, unchanged, as long as this borrow of `self`.
        unsafe { &*p }
    }
    /// The value for `i`, if it was made.
    pub fn get_mut(&mut self, i: u32) -> Option<&mut T> {
        let k = self.at.get_mut().get(i)?;
        Some(&mut *self.items.get_mut()[k as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn heapsort() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for n in [0usize, 1, 2, 3, 7, 64, 1000] {
            let mut v: Vec<u64> = (0..n)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    x % 50
                })
                .collect();
            let mut w = v.clone();
            w.sort_unstable();
            sort_u64(&mut v);
            assert_eq!(v, w);
        }
    }

    #[test]
    fn lazy_slots() {
        let s: LazySlots<alloc::string::String> = LazySlots::new(100);
        let a = s.get_or_init(7, || "seven".into());
        let mut made = 0;
        for i in 0..100u32 {
            s.get_or_init(i, || {
                made += 1;
                alloc::format!("{i}")
            });
        }
        assert_eq!((a.as_str(), made), ("seven", 99));
        // a value made while another is being made
        let t: LazySlots<u32> = LazySlots::new(4);
        assert_eq!(*t.get_or_init(0, || *t.get_or_init(1, || 5) + 1), 6);
        let mut c = s.clone();
        c.get_mut(3).unwrap().push('!');
        assert_eq!((c.get_or_init(3, || unreachable!()).as_str(), s.get_or_init(3, || unreachable!()).as_str()), ("3!", "3"));
        assert!(LazySlots::<u8>::new(2).get_mut(0).is_none());
    }

    #[test]
    fn idmap() {
        let mut m = IdMap::default();
        assert_eq!(m.get(3), None);
        for k in 0..5000u32 {
            m.insert(k * 7 + 1, k);
        }
        m.insert(8, 99);
        assert_eq!(m.len(), 5000);
        for k in 0..5000u32 {
            assert_eq!(m.get(k * 7 + 1), Some(if k == 1 { 99 } else { k }));
            assert_eq!(m.get(k * 7 + 2), None);
        }
        assert_eq!(m.iter().count(), 5000);
    }
}
