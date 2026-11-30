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
