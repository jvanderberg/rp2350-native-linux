// SPDX-License-Identifier: MIT
//! Regions as lists of rectangles that don't overlap: (x0, y0, x1, y1),
//! device pixels, x1 and y1 outside. A window's visible part is one, and
//! what of it is hidden (`layout`).

pub type R = [i32; 4];

pub fn isect(a: R, b: R) -> R {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

pub fn is_empty(r: R) -> bool {
    r[0] >= r[2] || r[1] >= r[3]
}

pub fn shift(rs: &[R], dx: i32, dy: i32) -> Vec<R> {
    rs.iter()
        .map(|r| [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy])
        .collect()
}

/// rs inside c.
pub fn clip(rs: &[R], c: R) -> Vec<R> {
    rs.iter()
        .map(|&r| isect(r, c))
        .filter(|&r| !is_empty(r))
        .collect()
}

/// Where a and b both are.
pub fn and(a: &[R], b: &[R]) -> Vec<R> {
    let mut out = Vec::new();
    for &x in a {
        for &y in b {
            let i = isect(x, y);
            if !is_empty(i) {
                out.push(i);
            }
        }
    }
    out
}

/// a less every rectangle of cuts.
pub fn minus(a: &[R], cuts: &[R]) -> Vec<R> {
    let mut cur: Vec<R> = a.iter().copied().filter(|&r| !is_empty(r)).collect();
    for &c in cuts {
        if is_empty(c) {
            continue;
        }
        let mut next = Vec::with_capacity(cur.len());
        for r in cur {
            let i = isect(r, c);
            if is_empty(i) {
                next.push(r);
                continue;
            }
            // above, below, then left and right of the cut
            for p in [
                [r[0], r[1], r[2], i[1]],
                [r[0], i[3], r[2], r[3]],
                [r[0], i[1], i[0], i[3]],
                [i[2], i[1], r[2], i[3]],
            ] {
                if !is_empty(p) {
                    next.push(p);
                }
            }
        }
        cur = next;
    }
    cur
}

/// The rows rs cover, y0..y1 (empty: y0 >= y1).
pub fn rows(rs: &[R]) -> (i32, i32) {
    rs.iter()
        .fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r[1]), b.max(r[3])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(rs: &[R]) -> i32 {
        rs.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum()
    }

    fn inside(rs: &[R], x: i32, y: i32) -> usize {
        rs.iter()
            .filter(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
            .count()
    }

    #[test]
    fn minus_is_exact() {
        let a = [[0, 0, 20, 10], [30, 0, 40, 40]];
        let cuts = [[5, 2, 35, 8], [0, 9, 100, 30], [38, 38, 50, 50]];
        let m = minus(&a, &cuts);
        for y in -2..45 {
            for x in -2..45 {
                let want = inside(&a, x, y) > 0 && inside(&cuts, x, y) == 0;
                assert_eq!(inside(&m, x, y), want as usize, "({x}, {y})");
            }
        }
        assert_eq!(area(&minus(&a, &[])), area(&a));
        assert!(minus(&a, &[[-10, -10, 100, 100]]).is_empty());
    }

    #[test]
    fn and_and_clip() {
        let a = [[0, 0, 10, 10], [10, 0, 20, 5]];
        assert_eq!(area(&and(&a, &[[5, 2, 15, 8]])), 5 * 6 + 5 * 3);
        assert_eq!(clip(&a, [8, 0, 12, 1]), vec![[8, 0, 10, 1], [10, 0, 12, 1]]);
        assert_eq!(rows(&a), (0, 10));
        assert_eq!(shift(&a, 1, 2)[1], [11, 2, 21, 7]);
    }
}
