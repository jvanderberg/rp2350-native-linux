// Host-only: std-lite's VecDeque (G36) against alloc's, by path: random
// sequences of push_back/push_front/pop_front/pop_back/clear with the
// contents (iter from both ends, get, Index, front, back, contains), len
// and capacity after each step; each item dropped once, in alloc's order;
// From<Vec> and FromIterator's capacities; Debug. Built and run by
// ../run.sh.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use stdlite::collections::VecDeque as SDeque;
use stdlite::iter::{DoubleEndedIterator as SDe, FromIterator as SFrom, Iterator as SIter};
use stdlite::option::Option as SOption;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

/// Logs its drop.
struct D(u32, Rc<RefCell<Vec<u32>>>);
impl Drop for D {
    fn drop(&mut self) {
        self.1.borrow_mut().push(self.0);
    }
}

fn same(a: &SDeque<u32>, b: &VecDeque<u32>, what: &str) {
    let mut fa = Vec::new();
    let mut it = a.iter();
    while let SOption::Some(x) = it.next() {
        fa.push(*x);
    }
    let fb: Vec<u32> = b.iter().copied().collect();
    let mut ra = Vec::new();
    let mut it = a.iter();
    while let SOption::Some(x) = SDe::next_back(&mut it) {
        ra.push(*x);
    }
    let rb: Vec<u32> = b.iter().rev().copied().collect();
    assert_eq!((&fa, &ra, a.len(), a.capacity(), a.is_empty()), (&fb, &rb, b.len(), b.capacity(), b.is_empty()), "{}", what);
    assert_eq!((o(a.front()).copied(), o(a.back()).copied()), (b.front().copied(), b.back().copied()));
    for i in 0..a.len() + 2 {
        assert_eq!(o(a.get(i)).copied(), b.get(i).copied());
        if i < a.len() {
            assert_eq!(a[i], b[i]);
        }
    }
    for x in 0..6 {
        assert_eq!(a.contains(&x), b.contains(&x));
    }
    let (lo, hi) = SIter::size_hint(&a.iter());
    assert_eq!((lo, o(hi)), b.iter().size_hint());
    assert_eq!(format!("{:?}", a), format!("{:?}", b));
}

fn main() {
    let mut n = 0;
    let mut r: u64 = 7;
    for round in 0..400 {
        let mut a: SDeque<u32> = if round % 3 == 0 { SDeque::with_capacity(round % 7) } else { SDeque::new() };
        let mut b: VecDeque<u32> = if round % 3 == 0 { VecDeque::with_capacity(round % 7) } else { VecDeque::new() };
        for step in 0..60 {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let op = (r >> 59) % 9;
            let v = ((r >> 40) % 6) as u32;
            match op {
                0 | 1 => {
                    a.push_back(v);
                    b.push_back(v);
                }
                2 | 3 => {
                    a.push_front(v);
                    b.push_front(v);
                }
                4 | 5 => assert_eq!(o(a.pop_front()), b.pop_front()),
                6 | 7 => assert_eq!(o(a.pop_back()), b.pop_back()),
                _ => {
                    if step % 5 == 0 {
                        a.clear();
                        b.clear();
                    } else if a.len() > 0 {
                        // get_mut, IndexMut, iter_mut from both ends
                        let i = v as usize % a.len();
                        if let SOption::Some(x) = a.get_mut(i) {
                            *x += 10;
                        }
                        if let Some(x) = b.get_mut(i) {
                            *x += 10;
                        }
                        a[0] += 1;
                        b[0] += 1;
                        let mut it = a.iter_mut();
                        if let SOption::Some(x) = SDe::next_back(&mut it) {
                            *x *= 2;
                        }
                        while let SOption::Some(x) = it.next() {
                            *x += 3;
                        }
                        let mut it = b.iter_mut();
                        if let Some(x) = it.next_back() {
                            *x *= 2;
                        }
                        for x in it {
                            *x += 3;
                        }
                        assert_eq!(o(a.get_mut(a.len())).is_none(), b.get_mut(b.len()).is_none());
                    }
                }
            }
            same(&a, &b, "ops");
            n += 1;
        }
    }
    // drops: each item once, in alloc's order, by pop, clear and drop
    for k in 0..12u32 {
        let la = Rc::new(RefCell::new(Vec::new()));
        let lb = Rc::new(RefCell::new(Vec::new()));
        {
            let mut a = SDeque::new();
            let mut b = VecDeque::new();
            for i in 0..k {
                if i % 3 == 0 {
                    a.push_front(D(i, la.clone()));
                    b.push_front(D(i, lb.clone()));
                } else {
                    a.push_back(D(i, la.clone()));
                    b.push_back(D(i, lb.clone()));
                }
            }
            drop(a.pop_front());
            drop(b.pop_front());
            if k % 2 == 0 {
                a.clear();
                b.clear();
                a.push_back(D(100, la.clone()));
                b.push_back(D(100, lb.clone()));
            }
        }
        assert_eq!(*la.borrow(), *lb.borrow(), "drops {}", k);
        n += 1;
    }
    // From<Vec> and FromIterator: alloc's capacities
    for len in 0..10u32 {
        let mut v = stdlite::vec::Vec::with_capacity(len as usize + 3);
        for i in 0..len {
            v.push(i);
        }
        let a: SDeque<u32> = stdlite::convert::From::from(v);
        let b: VecDeque<u32> = VecDeque::from(Vec::from_iter(0..len).into_iter().collect::<Vec<_>>().tap_cap(len as usize + 3));
        same(&a, &b, "from vec");
        let a: SDeque<u32> = SFrom::from_iter(stdlite::iter::Range { start: 0, end: len });
        let b: VecDeque<u32> = (0..len).collect();
        same(&a, &b, "from_iter");
        let mut a = a;
        let mut b = b;
        for i in 0..5 {
            a.push_front(i);
            b.push_front(i);
            same(&a, &b, "after from_iter");
        }
        n += 3;
    }
    // G111: the by-value iterator, from both ends, and what is left
    // dropped in alloc's order
    for k in 0..10u32 {
        for ops in 0..64u32 {
            let la = Rc::new(RefCell::new(Vec::new()));
            let lb = Rc::new(RefCell::new(Vec::new()));
            let mut a = SDeque::new();
            let mut b = VecDeque::new();
            for i in 0..k {
                if i % 3 == 1 {
                    a.push_front(D(i, la.clone()));
                    b.push_front(D(i, lb.clone()));
                } else {
                    a.push_back(D(i, la.clone()));
                    b.push_back(D(i, lb.clone()));
                }
            }
            let mut ia = stdlite::iter::IntoIterator::into_iter(a);
            let mut ib = b.into_iter();
            for step in 0..3 {
                let (x, y) = if (ops >> (2 * step)) & 1 == 0 { (o(ia.next()), ib.next()) } else { (o(SDe::next_back(&mut ia)), ib.next_back()) };
                assert_eq!(x.map(|d| d.0), y.map(|d| d.0));
                let (lo, hi) = SIter::size_hint(&ia);
                assert_eq!((lo, o(hi)), ib.size_hint());
            }
            drop(ia);
            drop(ib);
            assert_eq!(*la.borrow(), *lb.borrow(), "into_iter drops {} {:x}", k, ops);
            n += 1;
        }
    }
    println!("vecdeque_check: {} cases", n);
}

trait TapCap {
    fn tap_cap(self, cap: usize) -> Self;
}
impl TapCap for Vec<u32> {
    fn tap_cap(mut self, cap: usize) -> Vec<u32> {
        self.reserve_exact(cap - self.len());
        self
    }
}
