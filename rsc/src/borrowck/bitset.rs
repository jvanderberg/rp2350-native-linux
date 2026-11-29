//! Dense bitsets and bit matrices over `u32` words (the board's native
//! width). Sizes are fixed at creation; nothing here grows.
//!
//! A bit out of range is a borrowck bug: debug builds assert, release
//! builds ignore it (reads give false). No panic path in each inlined
//! bit operation: smaller and faster on the board.

use alloc::vec;
use alloc::vec::Vec;

#[inline(always)]
pub fn words(bits: usize) -> usize {
    (bits + 31) / 32
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BitSet {
    w: Vec<u32>,
}

impl BitSet {
    pub fn new(bits: usize) -> BitSet {
        BitSet { w: vec![0; words(bits)] }
    }
    pub fn bytes(&self) -> usize {
        self.w.len() * 4
    }
    #[inline(always)]
    pub fn contains(&self, i: usize) -> bool {
        debug_assert!(i / 32 < self.w.len());
        self.w.get(i / 32).is_some_and(|w| w & (1 << (i % 32)) != 0)
    }
    #[inline(always)]
    pub fn insert(&mut self, i: usize) {
        debug_assert!(i / 32 < self.w.len());
        if let Some(w) = self.w.get_mut(i / 32) {
            *w |= 1 << (i % 32);
        }
    }
    #[inline(always)]
    pub fn remove(&mut self, i: usize) {
        debug_assert!(i / 32 < self.w.len());
        if let Some(w) = self.w.get_mut(i / 32) {
            *w &= !(1 << (i % 32));
        }
    }
    pub fn clear(&mut self) {
        self.w.iter_mut().for_each(|x| *x = 0);
    }
    pub fn copy_from(&mut self, o: &BitSet) {
        self.w.copy_from_slice(&o.w);
    }
    pub fn copy_from_words(&mut self, w: &[u32]) {
        self.w.copy_from_slice(w);
    }
    /// `self |= o`; true if `self` changed.
    pub fn union(&mut self, o: &BitSet) -> bool {
        union_words(&mut self.w, &o.w)
    }
    pub fn subtract(&mut self, o: &BitSet) {
        for (a, b) in self.w.iter_mut().zip(&o.w) {
            *a &= !*b;
        }
    }
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.w.iter().all(|&x| x == 0)
    }
    pub fn iter(&self) -> Iter<'_> {
        Iter { w: &self.w, i: 0, cur: if self.w.is_empty() { 0 } else { self.w[0] } }
    }
    pub fn raw(&self) -> &[u32] {
        &self.w
    }
    /// Insert [lo, hi).
    pub fn insert_range(&mut self, lo: usize, hi: usize) {
        set_range(&mut self.w, lo, hi)
    }
}

/// Set bits [lo, hi) of `w`, a word at a time.
fn set_range(w: &mut [u32], lo: usize, hi: usize) {
    if lo >= hi {
        return;
    }
    let (a, b) = (lo / 32, (hi - 1) / 32);
    let first = !0u32 << (lo % 32);
    let last = !0u32 >> (31 - (hi - 1) % 32);
    if a == b {
        w[a] |= first & last;
        return;
    }
    w[a] |= first;
    for x in &mut w[a + 1..b] {
        *x = !0;
    }
    w[b] |= last;
}

#[inline(always)]
fn union_words(a: &mut [u32], b: &[u32]) -> bool {
    let mut ch = 0;
    for (x, y) in a.iter_mut().zip(b) {
        let n = *x | *y;
        ch |= n ^ *x;
        *x = n;
    }
    ch != 0
}

pub struct Iter<'a> {
    w: &'a [u32],
    i: usize,
    cur: u32,
}

impl Iterator for Iter<'_> {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        loop {
            if self.cur != 0 {
                let b = self.cur.trailing_zeros() as usize;
                self.cur &= self.cur - 1;
                return Some(self.i * 32 + b);
            }
            self.i += 1;
            if self.i >= self.w.len() {
                return None;
            }
            self.cur = self.w[self.i];
        }
    }
}

/// `rows` bitsets of `cols` bits each, in one allocation.
pub struct BitMatrix {
    stride: usize,
    w: Vec<u32>,
}

impl BitMatrix {
    pub fn new(rows: usize, cols: usize) -> BitMatrix {
        let stride = words(cols);
        BitMatrix { stride, w: vec![0; rows * stride] }
    }
    pub fn bytes(&self) -> usize {
        self.w.len() * 4
    }
    #[inline(always)]
    pub fn contains(&self, r: usize, c: usize) -> bool {
        debug_assert!(r * self.stride + c / 32 < self.w.len());
        self.w.get(r * self.stride + c / 32).is_some_and(|w| w & (1 << (c % 32)) != 0)
    }
    #[inline(always)]
    pub fn insert(&mut self, r: usize, c: usize) {
        debug_assert!(r * self.stride + c / 32 < self.w.len());
        if let Some(w) = self.w.get_mut(r * self.stride + c / 32) {
            *w |= 1 << (c % 32);
        }
    }
    /// Set columns [lo, hi) of row `r`, a word at a time.
    pub fn insert_range(&mut self, r: usize, lo: usize, hi: usize) {
        let s = self.stride;
        set_range(&mut self.w[r * s..(r + 1) * s], lo, hi);
    }
    /// The first `o.len()` words of row `r` |= `o` (a row of a narrower
    /// matrix: points only, without end markers).
    pub fn union_row_prefix(&mut self, r: usize, o: &[u32]) {
        let s = self.stride;
        union_words(&mut self.w[r * s..r * s + o.len()], o);
    }
    /// Row `r` |= `o`; true if it changed.
    pub fn union_row_with(&mut self, r: usize, o: &[u32]) -> bool {
        let s = self.stride;
        union_words(&mut self.w[r * s..r * s + s], o)
    }
    /// Row `dst` |= row `src`.
    pub fn union_rows(&mut self, src: usize, dst: usize) {
        if src == dst {
            return;
        }
        let s = self.stride;
        let (a, b) = if src < dst {
            let (lo, hi) = self.w.split_at_mut(dst * s);
            (&mut hi[..s], &lo[src * s..src * s + s])
        } else {
            let (lo, hi) = self.w.split_at_mut(src * s);
            (&mut lo[dst * s..dst * s + s], &hi[..s])
        };
        union_words(a, b);
    }
    #[inline(always)]
    pub fn row(&self, r: usize) -> &[u32] {
        &self.w[r * self.stride..(r + 1) * self.stride]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitset_ops() {
        let mut a = BitSet::new(70);
        a.insert(0);
        a.insert(33);
        a.insert(69);
        assert!(a.contains(33) && !a.contains(34));
        assert_eq!(a.iter().collect::<Vec<_>>(), [0, 33, 69]);
        let mut b = BitSet::new(70);
        b.insert(5);
        assert!(b.union(&a));
        assert!(!b.union(&a));
        b.subtract(&a);
        assert_eq!(b.iter().collect::<Vec<_>>(), [5]);
        let mut m = BitMatrix::new(3, 40);
        m.insert(0, 39);
        m.insert(2, 1);
        m.union_rows(0, 2);
        m.union_rows(2, 1);
        assert!(m.contains(1, 39) && m.contains(1, 1) && !m.contains(0, 1));
    }

    #[test]
    fn ranges() {
        for lo in 0..100usize {
            for hi in lo..100 {
                let mut a = BitSet::new(100);
                a.insert(lo.saturating_sub(1));
                let mut b = a.clone();
                a.insert_range(lo, hi);
                for i in lo..hi {
                    b.insert(i);
                }
                assert_eq!(a.raw(), b.raw(), "{lo}..{hi}");
            }
        }
    }
}
