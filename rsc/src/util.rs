//! Small shared helpers, kept out of line and monomorphic for the
//! board's text.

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
}
