//! `std::iter`: Iterator and IntoIterator (docs/rsc-m6-plan.md 3.2, in
//! core's shapes), the adapters (closures' too, phase 2), Sum, Product,
//! FromIterator and Extend, and `std::ops::Range` (re-exported by the
//! compiler's std::ops) with its Iterator impl over a sealed Step.
//!
//! Each method visits the elements rustc's does, in the same order, and
//! is as lazy: an adapter calls its inner iterator only from its own
//! `next`/`next_back`/`nth`, and calls a closure where core's does.
//! Workarounds for rsc gaps are marked with the gap's name (G1, G5, G6:
//! docs/rsc-m6-plan.md), to undo when they close.

use super::cmp::{Ord, Ordering, PartialEq, PartialOrd};
use super::clone::Clone;
use super::default::Default;
use super::fmt;
use super::mem::size_of;
use super::ops::{Add, Mul};
use super::option::Option::{self, None, Some};
use super::result::Result;

pub trait Iterator {
    type Item;

    fn next(&mut self) -> Option<Self::Item>;

    /// The bounds on the number of items left (core's default).
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }

    /// Not core's: what core's specializations know of the type. Bit 0
    /// (TL) is core's TrustedLen (size_hint's upper bound is exact), bit 1
    /// (TRA) its TrustedRandomAccessNoCoerce (Zip's index path), bit 2
    /// (TRAC) its TrustedRandomAccess proper (G123: Skip's and StepBy's
    /// TrustedLen need it; vec::IntoIter of Copy items has TRA only).
    /// They pick Vec's capacity in `collect` and `extend`, and Zip's
    /// pulls, as in rustc. An iterator outside std has none.
    fn __rsc_spec() -> u8
    where
        Self: Sized,
    {
        0
    }

    /// Not core's (G206): whether alloc collects this into a Vec<U> in
    /// place by index: a vec::IntoIter of Copy items (core's NonDrop, so
    /// TrustedRandomAccessNoCoerce) of U's align and no smaller size,
    /// through the adapters both InPlaceIterable and TRA (Map, Enumerate,
    /// Copied, Cloned, Skip). A constant (mono's C1 folds it).
    fn __rsc_in_place<U>() -> bool
    where
        Self: Sized,
    {
        false
    }

    /// Every item, then their number.
    /// (core's: count, last, for_each, max, min, sum and product go
    /// through fold, which some adapters override.)
    fn count(self) -> usize
    where
        Self: Sized,
    {
        self.fold(0, |n: usize, _: Self::Item| n + 1)
    }

    fn last(self) -> Option<Self::Item>
    where
        Self: Sized,
    {
        self.fold(None, |_: Option<Self::Item>, x: Self::Item| Some(x))
    }

    /// `n` items skipped (fewer when it ends), then the next: core's
    /// advance_by, then next. No `Self: Sized` (3.4: callable on a
    /// `dyn Iterator`, as core's).
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        if self.__rsc_advance_by(n) != 0 {
            return None;
        }
        self.next()
    }

    /// core's `advance_by`, the count not skipped (0 for Ok). This
    /// default is core's for `?Sized` (`next` n times); core 1.97's for a
    /// Sized iterator is a try_fold, which std-lite's adapters take as
    /// their override (`advance_by_try_fold`), so they pull as core's.
    #[doc(hidden)]
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        let mut i = 0;
        while i < n {
            if self.next().is_none() {
                return n - i;
            }
            i += 1;
        }
        0
    }

    /// The first item, then every `step`th: `nth(step - 1)` each time.
    fn step_by(self, step: usize) -> StepBy<Self>
    where
        Self: Sized,
    {
        assert!(step != 0);
        StepBy { iter: self, step_minus_one: step - 1, first_take: true }
    }

    fn chain<U: IntoIterator<Item = Self::Item>>(self, other: U) -> Chain<Self, U::IntoIter>
    where
        Self: Sized,
    {
        Chain { a: Some(self), b: Some(other.into_iter()) }
    }

    fn zip<U: IntoIterator>(self, other: U) -> Zip<Self, U::IntoIter>
    where
        Self: Sized,
    {
        Zip { a: self, b: other.into_iter() }
    }

    fn enumerate(self) -> Enumerate<Self>
    where
        Self: Sized,
    {
        Enumerate { iter: self, count: 0 }
    }

    fn peekable(self) -> Peekable<Self>
    where
        Self: Sized,
    {
        Peekable { iter: self, peeked: None }
    }

    /// G212: core's Fuse (std-lite has no FusedIterator, so always the
    /// `Option<I>` form, cleared at the first None).
    fn fuse(self) -> Fuse<Self>
    where
        Self: Sized,
    {
        Fuse { iter: Some(self) }
    }

    fn skip(self, n: usize) -> Skip<Self>
    where
        Self: Sized,
    {
        Skip { iter: self, n }
    }

    fn take(self, n: usize) -> Take<Self>
    where
        Self: Sized,
    {
        Take { iter: self, n }
    }

    fn by_ref(&mut self) -> &mut Self
    where
        Self: Sized,
    {
        self
    }

    fn sum<S: Sum<Self::Item>>(self) -> S
    where
        Self: Sized,
    {
        S::sum(self)
    }

    fn product<P: Product<Self::Item>>(self) -> P
    where
        Self: Sized,
    {
        P::product(self)
    }

    fn collect<B: FromIterator<Self::Item>>(self) -> B
    where
        Self: Sized,
    {
        B::from_iter(self)
    }

    /// The last of the greatest (core's `max_by(Ord::cmp)`).
    fn max(self) -> Option<Self::Item>
    where
        Self: Sized,
        Self::Item: Ord,
    {
        let mut it = self;
        match it.next() {
            Some(first) => Some(it.fold(first, |m: Self::Item, x: Self::Item| if Ord::cmp(&m, &x) == Ordering::Greater { m } else { x })),
            None => None,
        }
    }

    /// The first of the least.
    fn min(self) -> Option<Self::Item>
    where
        Self: Sized,
        Self::Item: Ord,
    {
        let mut it = self;
        match it.next() {
            Some(first) => Some(it.fold(first, |m: Self::Item, x: Self::Item| if Ord::cmp(&m, &x) == Ordering::Greater { x } else { m })),
            None => None,
        }
    }

    fn rev(self) -> Rev<Self>
    where
        Self: Sized + DoubleEndedIterator,
    {
        Rev { iter: self }
    }

    fn copied(self) -> Copied<Self>
    where
        Self: Sized,
    {
        Copied { it: self }
    }

    fn cloned(self) -> Cloned<Self>
    where
        Self: Sized,
    {
        Cloned { it: self }
    }

    // ---- phase 2: the closure adapters and consumers ----

    fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F>
    where
        Self: Sized,
    {
        Map { iter: self, f }
    }

    fn filter<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> Filter<Self, P>
    where
        Self: Sized,
    {
        Filter { iter: self, pred: predicate }
    }

    fn filter_map<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> FilterMap<Self, F>
    where
        Self: Sized,
    {
        FilterMap { iter: self, f }
    }

    fn take_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> TakeWhile<Self, P>
    where
        Self: Sized,
    {
        TakeWhile { iter: self, done: false, pred: predicate }
    }

    fn skip_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> SkipWhile<Self, P>
    where
        Self: Sized,
    {
        SkipWhile { iter: self, done: false, pred: predicate }
    }

    /// G56: `f` returns any IntoIterator (a Vec, an Option, a Chars), as
    /// core's.
    fn flat_map<U: IntoIterator, F: FnMut(Self::Item) -> U>(self, f: F) -> FlatMap<Self, U, F>
    where
        Self: Sized,
    {
        FlatMap { iter: Some(Map { iter: self, f }), front: None, back: None }
    }

    /// G56: each item's items in turn (the items are IntoIterators), as
    /// core's.
    fn flatten(self) -> Flatten<Self>
    where
        Self: Sized,
        Self::Item: IntoIterator,
    {
        Flatten { iter: Some(self), front: None, back: None }
    }

    fn inspect<F: FnMut(&Self::Item)>(self, f: F) -> Inspect<Self, F>
    where
        Self: Sized,
    {
        Inspect { iter: self, f }
    }

    /// G138: core's: each item into the first B when `f` is true of it,
    /// else the second (`extend_one`), in order, through fold.
    fn partition<B, F>(self, f: F) -> (B, B)
    where
        Self: Sized,
        B: Default + Extend<Self::Item>,
        F: FnMut(&Self::Item) -> bool,
    {
        let mut f = f;
        let mut left: B = Default::default();
        let mut right: B = Default::default();
        self.fold((), |_: (), x: Self::Item| {
            if f(&x) {
                left.extend_one(x);
            } else {
                right.extend_one(x);
            }
        });
        (left, right)
    }

    /// G138 (G32's bound, 446d122c): core's, as its `(A, B)` Extend does
    /// it (room for the lower bound in each, then `extend_one` each
    /// half, through fold), without that impl.
    fn unzip<A, B, FromA, FromB>(self) -> (FromA, FromB)
    where
        FromA: Default + Extend<A>,
        FromB: Default + Extend<B>,
        Self: Sized + Iterator<Item = (A, B)>,
    {
        let mut a: FromA = Default::default();
        let mut b: FromB = Default::default();
        let (lower, _) = self.size_hint();
        if lower > 0 {
            a.extend_reserve(lower);
            b.extend_reserve(lower);
        }
        self.fold((), |_: (), (x, y): (A, B)| {
            a.extend_one(x);
            b.extend_one(y);
        });
        (a, b)
    }

    /// G138: `f(&mut state, item)` each `next`, ending at the first None
    /// it gives. Not fused, as core's: a later `next` asks again.
    fn scan<St, B, F: FnMut(&mut St, Self::Item) -> Option<B>>(self, initial_state: St, f: F) -> Scan<Self, St, F>
    where
        Self: Sized,
    {
        Scan { iter: self, f, state: initial_state }
    }

    /// G138: `predicate(item)` each `next`, ending at its first None. Not
    /// fused, as core's.
    fn map_while<B, P: FnMut(Self::Item) -> Option<B>>(self, predicate: P) -> MapWhile<Self, P>
    where
        Self: Sized,
    {
        MapWhile { iter: self, predicate }
    }

    /// G138: the items again and again, from a clone of the start each
    /// round; none at all when the start has none.
    fn cycle(self) -> Cycle<Self>
    where
        Self: Sized + Clone,
    {
        Cycle { orig: self.clone(), iter: self }
    }

    fn fold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B
    where
        Self: Sized,
    {
        let mut it = self;
        let mut f = f;
        let mut acc = init;
        while let Some(x) = it.next() {
            acc = f(acc, x);
        }
        acc
    }

    fn for_each<F: FnMut(Self::Item)>(self, f: F)
    where
        Self: Sized,
    {
        let mut f = f;
        self.fold((), |_: (), x: Self::Item| f(x))
    }

    /// Up to the first item `f` is true of. G99: any, all, find, find_map
    /// and position go through try_fold, as core's do, so each adapter
    /// pulls from its inner iterator as core's try_fold does (StepBy's
    /// first item by `next`, not `nth(0)`). The Err of the Result is
    /// core's ControlFlow::Break.
    fn any<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool
    where
        Self: Sized,
    {
        let mut f = f;
        let r: Result<(), ()> = self.try_fold((), |_: (), x: Self::Item| if f(x) { Result::Err(()) } else { Result::Ok(()) });
        r.is_err()
    }

    fn all<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool
    where
        Self: Sized,
    {
        let mut f = f;
        let r: Result<(), ()> = self.try_fold((), |_: (), x: Self::Item| if f(x) { Result::Ok(()) } else { Result::Err(()) });
        r.is_ok()
    }

    fn find<P: FnMut(&Self::Item) -> bool>(&mut self, predicate: P) -> Option<Self::Item>
    where
        Self: Sized,
    {
        let mut p = predicate;
        let r: Result<(), Self::Item> = self.try_fold((), |_: (), x: Self::Item| if p(&x) { Result::Err(x) } else { Result::Ok(()) });
        match r {
            Result::Err(x) => Some(x),
            Result::Ok(_) => None,
        }
    }

    /// G56: the first `Some(f(x))`.
    fn find_map<B, F: FnMut(Self::Item) -> Option<B>>(&mut self, f: F) -> Option<B>
    where
        Self: Sized,
    {
        let mut f = f;
        let r: Result<(), B> = self.try_fold((), |_: (), x: Self::Item| match f(x) {
            Some(b) => Result::Err(b),
            None => Result::Ok(()),
        });
        match r {
            Result::Err(b) => Some(b),
            Result::Ok(_) => None,
        }
    }

    /// G56: core's, by `next` (R is an Option or a Result: `RscTry`
    /// stands in for core's unstable Try).
    fn try_fold<B, F: FnMut(B, Self::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R
    where
        Self: Sized,
    {
        let mut f = f;
        let mut acc = init;
        while let Some(x) = self.next() {
            match f(acc, x).__rsc_branch() {
                Result::Ok(b) => acc = b,
                Result::Err(r) => return r,
            }
        }
        R::__rsc_output(acc)
    }

    fn position<P: FnMut(Self::Item) -> bool>(&mut self, predicate: P) -> Option<usize>
    where
        Self: Sized,
    {
        let mut p = predicate;
        let mut i: usize = 0;
        let r: Result<(), usize> = self.try_fold((), |_: (), x: Self::Item| {
            if p(x) {
                return Result::Err(i);
            }
            i += 1;
            Result::Ok(())
        });
        match r {
            Result::Err(k) => Some(k),
            Result::Ok(_) => None,
        }
    }

    /// G138: core's rposition: `try_rfold` from `len()`, counting down,
    /// the index from the front of the first match from the back.
    fn rposition<P: FnMut(Self::Item) -> bool>(&mut self, predicate: P) -> Option<usize>
    where
        Self: Sized + ExactSizeIterator + DoubleEndedIterator,
    {
        let mut p = predicate;
        let n = ExactSizeIterator::len(self);
        let r: Result<usize, usize> = self.try_rfold(n, |i: usize, x: Self::Item| {
            let i = i - 1;
            if p(x) {
                return Result::Err(i);
            }
            Result::Ok(i)
        });
        match r {
            Result::Err(k) => Some(k),
            Result::Ok(_) => None,
        }
    }


    /// The last of the greatest keys; `f` once per item, in order.
    fn max_by_key<B: Ord, F: FnMut(&Self::Item) -> B>(self, f: F) -> Option<Self::Item>
    where
        Self: Sized,
    {
        by_key(self, f, true)
    }

    /// The first of the least.
    fn min_by_key<B: Ord, F: FnMut(&Self::Item) -> B>(self, f: F) -> Option<Self::Item>
    where
        Self: Sized,
    {
        by_key(self, f, false)
    }

    /// G91: the last of the greatest by `compare` (core's: reduce, with
    /// cmp::max_by: an Equal keeps the later item).
    fn max_by<F: FnMut(&Self::Item, &Self::Item) -> Ordering>(self, compare: F) -> Option<Self::Item>
    where
        Self: Sized,
    {
        by_compare(self, compare, true)
    }

    /// G91: the first of the least by `compare`.
    fn min_by<F: FnMut(&Self::Item, &Self::Item) -> Ordering>(self, compare: F) -> Option<Self::Item>
    where
        Self: Sized,
    {
        by_compare(self, compare, false)
    }

    /// G87: core 1.97's: lexicographic, `self` by try_fold and `other` by
    /// next (iter_compare).
    fn cmp<I: IntoIterator<Item = Self::Item>>(self, other: I) -> Ordering
    where
        Self: Sized,
        Self::Item: Ord,
    {
        let r = iter_compare(self, other.into_iter(), |x: Self::Item, y: Self::Item| match Ord::cmp(&x, &y) {
            Ordering::Equal => Result::Ok(()),
            o => Result::Err(o),
        });
        match r {
            Result::Ok(o) => o,
            Result::Err(o) => o,
        }
    }

    fn partial_cmp<I: IntoIterator>(self, other: I) -> Option<Ordering>
    where
        Self: Sized,
        Self::Item: PartialOrd<I::Item>,
    {
        let r = iter_compare(self, other.into_iter(), |x: Self::Item, y: I::Item| match pcmp::of(&x, &y) {
            (true, Ordering::Equal) => Result::Ok(()),
            (true, o) => Result::Err(Some(o)),
            (false, _) => Result::Err(None),
        });
        match r {
            Result::Ok(o) => Some(o),
            Result::Err(o) => o,
        }
    }

    /// core 1.97's: two TrustedLen iterators of different lengths are
    /// unequal before any item is pulled (SpecIterEq).
    fn eq<I: IntoIterator>(self, other: I) -> bool
    where
        Self: Sized,
        Self::Item: PartialEq<I::Item>,
    {
        let b = other.into_iter();
        if Self::__rsc_spec() & 1 != 0 && <I::IntoIter as Iterator>::__rsc_spec() & 1 != 0 {
            let same = match (self.size_hint().1, b.size_hint().1) {
                (Some(x), Some(y)) => x == y,
                (None, None) => true,
                _ => false,
            };
            if !same {
                return false;
            }
        }
        let r = iter_compare(self, b, |x: Self::Item, y: I::Item| if PartialEq::eq(&x, &y) { Result::Ok(()) } else { Result::Err(()) });
        match r {
            Result::Ok(o) => o == Ordering::Equal,
            Result::Err(()) => false,
        }
    }

    fn ne<I: IntoIterator>(self, other: I) -> bool
    where
        Self: Sized,
        Self::Item: PartialEq<I::Item>,
    {
        !Iterator::eq(self, other)
    }

    fn lt<I: IntoIterator>(self, other: I) -> bool
    where
        Self: Sized,
        Self::Item: PartialOrd<I::Item>,
    {
        Iterator::partial_cmp(self, other) == Some(Ordering::Less)
    }

    fn le<I: IntoIterator>(self, other: I) -> bool
    where
        Self: Sized,
        Self::Item: PartialOrd<I::Item>,
    {
        matches!(Iterator::partial_cmp(self, other), Some(Ordering::Less | Ordering::Equal))
    }

    fn gt<I: IntoIterator>(self, other: I) -> bool
    where
        Self: Sized,
        Self::Item: PartialOrd<I::Item>,
    {
        Iterator::partial_cmp(self, other) == Some(Ordering::Greater)
    }

    fn ge<I: IntoIterator>(self, other: I) -> bool
    where
        Self: Sized,
        Self::Item: PartialOrd<I::Item>,
    {
        matches!(Iterator::partial_cmp(self, other), Some(Ordering::Greater | Ordering::Equal))
    }
}

/// PartialOrd::partial_cmp as (whether Some, the ordering). `Option`
/// here is the prelude's: core's on the host, as core's PartialOrd
/// returns there; rsc's std one under rsc.
mod pcmp {
    use super::super::cmp::{Ordering, PartialOrd};

    pub fn of<A: PartialOrd<B>, B>(x: &A, y: &B) -> (bool, Ordering) {
        match PartialOrd::partial_cmp(x, y) {
            Some(o) => (true, o),
            None => (false, Ordering::Equal),
        }
    }
}

/// G91: max_by and min_by (core's reduce: the first by `next`, the rest
/// by fold; cmp::max_by keeps the later of two Equal, min_by the earlier).
fn by_compare<T, I: Iterator<Item = T>, F: FnMut(&T, &T) -> Ordering>(iter: I, compare: F, max: bool) -> Option<T> {
    let mut it = iter;
    let mut compare = compare;
    let first = match it.next() {
        Some(x) => x,
        None => return None,
    };
    Some(it.fold(first, |a: T, b: T| {
        let greater = compare(&a, &b) == Ordering::Greater;
        if greater == max { a } else { b }
    }))
}

/// G87: core 1.97's iter_compare: `a` by try_fold (its try_for_each),
/// `b` by next. Ok(the lengths' order) when `a` ends first or both do,
/// Ok(Greater) when `b` does, Err(r) when `f` stops with r.
fn iter_compare<A: Iterator, B: Iterator, T, F: FnMut(A::Item, B::Item) -> Result<(), T>>(a: A, b: B, f: F) -> Result<Ordering, T> {
    let mut a = a;
    let mut b = b;
    let mut f = f;
    let r: Result<(), Result<Ordering, T>> = a.try_fold((), |_: (), x: A::Item| match b.next() {
        None => Result::Err(Result::Ok(Ordering::Greater)),
        Some(y) => match f(x, y) {
            Result::Ok(()) => Result::Ok(()),
            Result::Err(t) => Result::Err(Result::Err(t)),
        },
    });
    match r {
        Result::Ok(()) => Result::Ok(match b.next() {
            None => Ordering::Equal,
            Some(_) => Ordering::Less,
        }),
        Result::Err(e) => e,
    }
}

pub trait DoubleEndedIterator: Iterator {
    fn next_back(&mut self) -> Option<Self::Item>;

    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        if self.__rsc_advance_back_by(n) != 0 {
            return None;
        }
        self.next_back()
    }

    /// G99: core's, by `next_back` (each adapter's as core's).
    fn try_rfold<B, F: FnMut(B, Self::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R
    where
        Self: Sized,
    {
        let mut f = f;
        let mut acc = init;
        while let Some(x) = self.next_back() {
            match f(acc, x).__rsc_branch() {
                Result::Ok(b) => acc = b,
                Result::Err(r) => return r,
            }
        }
        R::__rsc_output(acc)
    }

    fn rfold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B
    where
        Self: Sized,
    {
        let mut it = self;
        let mut f = f;
        let mut acc = init;
        while let Some(x) = it.next_back() {
            acc = f(acc, x);
        }
        acc
    }

    /// The last item `predicate` is true of, by try_rfold.
    fn rfind<P: FnMut(&Self::Item) -> bool>(&mut self, predicate: P) -> Option<Self::Item>
    where
        Self: Sized,
    {
        let mut p = predicate;
        let r: Result<(), Self::Item> = self.try_rfold((), |_: (), x: Self::Item| if p(&x) { Result::Err(x) } else { Result::Ok(()) });
        match r {
            Result::Err(x) => Some(x),
            Result::Ok(_) => None,
        }
    }

    /// core's `advance_back_by`: `next_back` n times; the count not
    /// skipped.
    #[doc(hidden)]
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        let mut i = 0;
        while i < n {
            if self.next_back().is_none() {
                return n - i;
            }
            i += 1;
        }
        0
    }
}

pub trait ExactSizeIterator: Iterator {
    fn len(&self) -> usize {
        let (lower, upper) = self.size_hint();
        match upper {
            Some(u) => assert!(u == lower),
            None => assert!(false),
        }
        lower
    }

}

pub trait IntoIterator {
    type Item;
    type IntoIter: Iterator<Item = Self::Item>;
    fn into_iter(self) -> Self::IntoIter;
}

impl<I: Iterator> IntoIterator for I {
    type Item = I::Item;
    type IntoIter = I;
    fn into_iter(self) -> I {
        self
    }
}

/// G132: what `&mut I` and `Box<I>` need of an iterator that may be a
/// `dyn Iterator`: a sized one's own spec bits and try_fold, a dyn's
/// defaults (nothing known; try_fold by `next`, which has a vtable slot).
/// The blanket impl is for sized I only (S's G208), so the two don't meet.
pub trait __RscSpecOf: Iterator {
    fn __rsc_spec_of() -> u8;
    fn __rsc_try_fold_of<B, F: FnMut(B, Self::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R;
}

impl<I: Iterator> __RscSpecOf for I {
    fn __rsc_spec_of() -> u8 {
        I::__rsc_spec()
    }
    fn __rsc_try_fold_of<B, F: FnMut(B, I::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R {
        self.try_fold(init, f)
    }
}

impl<'d, T> __RscSpecOf for dyn Iterator<Item = T> + 'd {
    fn __rsc_spec_of() -> u8 {
        0
    }
    /// Iterator::try_fold's default, by `next`.
    fn __rsc_try_fold_of<B, F: FnMut(B, T) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R {
        let mut f = f;
        let mut acc = init;
        while let Some(x) = self.next() {
            match f(acc, x).__rsc_branch() {
                Result::Ok(b) => acc = b,
                Result::Err(r) => return r,
            }
        }
        R::__rsc_output(acc)
    }
}

/// core's `impl<I: Iterator + ?Sized> Iterator for &mut I`, through
/// G132's __RscSpecOf so `&mut dyn Iterator` works too; TrustedLen passes
/// on for a sized I.
impl<'a, I: __RscSpecOf + ?Sized> Iterator for &'a mut I {
    type Item = I::Item;
    fn __rsc_spec() -> u8 {
        I::__rsc_spec_of() & 1
    }
    fn next(&mut self) -> Option<I::Item> {
        (**self).next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (**self).size_hint()
    }
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        (**self).nth(n)
    }
    fn try_fold<B, F: FnMut(B, I::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R {
        (**self).__rsc_try_fold_of(init, f)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        (**self).__rsc_advance_by(n)
    }
    /// By this impl's try_fold (`&mut self`: ok_fold of `self` itself
    /// would call I's, a dyn's default).
    fn fold<B, F: FnMut(B, I::Item) -> B>(self, init: B, f: F) -> B {
        let mut me = self;
        ok_fold(&mut me, init, f)
    }
}

impl<I: DoubleEndedIterator> DoubleEndedIterator for &mut I {
    fn next_back(&mut self) -> Option<I::Item> {
        (**self).next_back()
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        (**self).nth_back(n)
    }
    fn try_rfold<B, F: FnMut(B, I::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R {
        (**self).try_rfold(init, f)
    }
    fn rfold<B, F: FnMut(B, I::Item) -> B>(self, init: B, f: F) -> B {
        ok_rfold(self, init, f)
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        (**self).__rsc_advance_back_by(n)
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for &mut I {}

pub trait FromIterator<A>: Sized {
    fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self;
}

pub trait Extend<A> {
    fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T);

    /// core's (unstable) hooks, which `unzip` uses: one item, and room
    /// for `additional` more first.
    fn extend_one(&mut self, item: A) {
        self.extend(Some(item));
    }

    fn extend_reserve(&mut self, additional: usize) {
        let _ = additional;
    }
}

// __rsc_spec's bits, as literals: TL = 1, TRA = 2 (NoCoerce), TRAC = 4

// ---- size_hint arithmetic (core's, saturating) ----

fn sat_add(a: usize, b: usize) -> usize {
    if a > usize::MAX - b { usize::MAX } else { a + b }
}

fn sat_sub(a: usize, b: usize) -> usize {
    if a > b { a - b } else { 0 }
}

fn min_usize(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

// ---- the adapters ----

#[derive(Clone)]
pub struct Rev<I> {
    iter: I,
}

impl<I: DoubleEndedIterator> Iterator for Rev<I> {
    type Item = I::Item;
    fn __rsc_spec() -> u8 {
        I::__rsc_spec() & 1
    }
    fn next(&mut self) -> Option<I::Item> {
        self.iter.next_back()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        self.iter.nth_back(n)
    }
    fn try_fold<B, F: FnMut(B, I::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R {
        self.iter.try_rfold(init, f)
    }
    fn fold<B, F: FnMut(B, I::Item) -> B>(self, init: B, f: F) -> B {
        self.iter.rfold(init, f)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        self.iter.__rsc_advance_back_by(n)
    }
}

impl<I: DoubleEndedIterator> DoubleEndedIterator for Rev<I> {
    fn next_back(&mut self) -> Option<I::Item> {
        self.iter.next()
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        self.iter.nth(n)
    }
    fn try_rfold<B, F: FnMut(B, I::Item) -> R, R: RscTry<B>>(&mut self, init: B, f: F) -> R {
        self.iter.try_fold(init, f)
    }
    fn rfold<B, F: FnMut(B, I::Item) -> B>(self, init: B, f: F) -> B {
        self.iter.fold(init, f)
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        self.iter.__rsc_advance_by(n)
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> ExactSizeIterator for Rev<I> {}

#[derive(Clone)]
pub struct Enumerate<I> {
    iter: I,
    count: usize,
}

impl<I: Iterator> Iterator for Enumerate<I> {
    type Item = (usize, I::Item);
    fn __rsc_in_place<U>() -> bool {
        I::__rsc_in_place::<U>()
    }
    fn __rsc_spec() -> u8 {
        I::__rsc_spec()
    }
    fn next(&mut self) -> Option<(usize, I::Item)> {
        match self.iter.next() {
            Some(a) => {
                let i = self.count;
                self.count += 1;
                Some((i, a))
            }
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
    fn nth(&mut self, n: usize) -> Option<(usize, I::Item)> {
        match self.iter.nth(n) {
            Some(a) => {
                let i = self.count + n;
                self.count = i + 1;
                Some((i, a))
            }
            None => None,
        }
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        let rem = self.iter.__rsc_advance_by(n);
        self.count += n - rem;
        rem
    }
    /// core's: the count goes up after each call, a stopping one too.
    fn try_fold<Acc, G: FnMut(Acc, (usize, I::Item)) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let c = &mut self.count;
        let mut g = g;
        self.iter.try_fold(init, |acc: Acc, x: I::Item| {
            let r = g(acc, (*c, x));
            *c += 1;
            r
        })
    }
    fn fold<Acc, G: FnMut(Acc, (usize, I::Item)) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut i = self.count;
        let mut g = g;
        self.iter.fold(init, |acc: Acc, x: I::Item| {
            let r = g(acc, (i, x));
            i += 1;
            r
        })
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Enumerate<I> {
    fn next_back(&mut self) -> Option<(usize, I::Item)> {
        match self.iter.next_back() {
            Some(a) => {
                let len = ExactSizeIterator::len(&self.iter);
                Some((self.count + len, a))
            }
            None => None,
        }
    }
    /// core's: the indices counted down from `count + len`.
    fn try_rfold<Acc, G: FnMut(Acc, (usize, I::Item)) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut c = self.count + ExactSizeIterator::len(&self.iter);
        let mut g = g;
        self.iter.try_rfold(init, |acc: Acc, x: I::Item| {
            c -= 1;
            g(acc, (c, x))
        })
    }
    fn rfold<Acc, G: FnMut(Acc, (usize, I::Item)) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut c = self.count + ExactSizeIterator::len(&self.iter);
        let mut g = g;
        self.iter.rfold(init, |acc: Acc, x: I::Item| {
            c -= 1;
            g(acc, (c, x))
        })
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        self.iter.__rsc_advance_back_by(n)
    }
    fn nth_back(&mut self, n: usize) -> Option<(usize, I::Item)> {
        match self.iter.nth_back(n) {
            Some(a) => {
                let len = ExactSizeIterator::len(&self.iter);
                Some((self.count + len, a))
            }
            None => None,
        }
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for Enumerate<I> {}

/// `a` is dropped (fused) once it ends; `b` isn't (core's Chain).
#[derive(Clone)]
pub struct Chain<A, B> {
    a: Option<A>,
    b: Option<B>,
}

/// G5: core's is `impl<A: Iterator, B: Iterator<Item = A::Item>>`.
impl<T, A: Iterator<Item = T>, B: Iterator<Item = T>> Iterator for Chain<A, B> {
    type Item = T;
    fn __rsc_spec() -> u8 {
        A::__rsc_spec() & B::__rsc_spec() & 1
    }
    fn next(&mut self) -> Option<T> {
        if let Some(a) = &mut self.a {
            match a.next() {
                Some(x) => return Some(x),
                None => self.a = None,
            }
        }
        match &mut self.b {
            Some(b) => b.next(),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        match (&self.a, &self.b) {
            (Some(a), Some(b)) => {
                let (al, ah) = a.size_hint();
                let (bl, bh) = b.size_hint();
                let hi = match (ah, bh) {
                    (Some(x), Some(y)) => {
                        if x > usize::MAX - y { None } else { Some(x + y) }
                    }
                    _ => None,
                };
                (sat_add(al, bl), hi)
            }
            (Some(a), None) => a.size_hint(),
            (None, Some(b)) => b.size_hint(),
            (None, None) => (0, Some(0)),
        }
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        let mut n = n;
        if let Some(a) = &mut self.a {
            n = a.__rsc_advance_by(n);
            if n == 0 {
                return 0;
            }
            self.a = None;
        }
        match &mut self.b {
            Some(b) => b.__rsc_advance_by(n),
            None => n,
        }
    }
    /// core's: `a` advanced by n, then its next.
    fn nth(&mut self, n: usize) -> Option<T> {
        let mut n = n;
        if let Some(a) = &mut self.a {
            n = a.__rsc_advance_by(n);
            if n == 0 {
                match a.next() {
                    None => {}
                    x => return x,
                }
            }
            self.a = None;
        }
        match &mut self.b {
            Some(b) => b.nth(n),
            None => None,
        }
    }
    /// core's: `a` is dropped once it ends, `b` is kept.
    fn try_fold<Acc, G: FnMut(Acc, T) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        let mut acc = init;
        if let Some(a) = &mut self.a {
            match a.try_fold(acc, |c: Acc, x: T| g(c, x)).__rsc_branch() {
                Result::Ok(c) => acc = c,
                Result::Err(r) => return r,
            }
            self.a = None;
        }
        if let Some(b) = &mut self.b {
            return b.try_fold(acc, g);
        }
        R::__rsc_output(acc)
    }
    fn fold<Acc, G: FnMut(Acc, T) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        let mut acc = init;
        if let Some(a) = self.a {
            acc = a.fold(acc, |c: Acc, x: T| g(c, x));
        }
        if let Some(b) = self.b {
            acc = b.fold(acc, g);
        }
        acc
    }
}

impl<T, A: DoubleEndedIterator<Item = T>, B: DoubleEndedIterator<Item = T>> DoubleEndedIterator for Chain<A, B> {
    fn next_back(&mut self) -> Option<T> {
        if let Some(b) = &mut self.b {
            match b.next_back() {
                Some(x) => return Some(x),
                None => self.b = None,
            }
        }
        match &mut self.a {
            Some(a) => a.next_back(),
            None => None,
        }
    }
    fn try_rfold<Acc, G: FnMut(Acc, T) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        let mut acc = init;
        if let Some(b) = &mut self.b {
            match b.try_rfold(acc, |c: Acc, x: T| g(c, x)).__rsc_branch() {
                Result::Ok(c) => acc = c,
                Result::Err(r) => return r,
            }
            self.b = None;
        }
        if let Some(a) = &mut self.a {
            return a.try_rfold(acc, g);
        }
        R::__rsc_output(acc)
    }
    fn rfold<Acc, G: FnMut(Acc, T) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        let mut acc = init;
        if let Some(b) = self.b {
            acc = b.rfold(acc, |c: Acc, x: T| g(c, x));
        }
        if let Some(a) = self.a {
            acc = a.rfold(acc, g);
        }
        acc
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        let mut n = n;
        if let Some(b) = &mut self.b {
            n = b.__rsc_advance_back_by(n);
            if n == 0 {
                return 0;
            }
            self.b = None;
        }
        match &mut self.a {
            Some(a) => a.__rsc_advance_back_by(n),
            None => n,
        }
    }
    fn nth_back(&mut self, n: usize) -> Option<T> {
        let mut n = n;
        if let Some(b) = &mut self.b {
            n = b.__rsc_advance_back_by(n);
            if n == 0 {
                match b.next_back() {
                    None => {}
                    x => return x,
                }
            }
            self.b = None;
        }
        match &mut self.a {
            Some(a) => a.nth_back(n),
            None => None,
        }
    }
}

/// Stops at the first of the two to end (`a` is asked first, and its item
/// dropped if `b` has none). core's specializations are mirrored through
/// `__rsc_spec`: when both are TrustedRandomAccess proper (TRAC), next and
/// next_back go by index up to the shorter's length, so the longer isn't
/// asked past it (here, by stopping there: its size_hint is exact); when
/// both are TrustedRandomAccessNoCoerce (TRA, G123: vec::IntoIter of
/// Copy items is that only), fold does; when both are TrustedLen, fold
/// takes exactly the shorter's length of pairs.
#[derive(Clone)]
pub struct Zip<A, B> {
    a: A,
    b: B,
}

impl<A: Iterator, B: Iterator> Zip<A, B> {
    /// Both TrustedRandomAccess proper: next by index (core's third
    /// ZipImpl; NoCoerce alone keeps the general next).
    fn tra(&self) -> bool {
        A::__rsc_spec() & B::__rsc_spec() & 4 != 0
    }

    /// The pairs left, for two TRA iterators.
    fn left(&self) -> usize {
        min_usize(self.a.size_hint().0, self.b.size_hint().0)
    }
}

impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> {
    type Item = (A::Item, B::Item);
    fn __rsc_spec() -> u8 {
        A::__rsc_spec() & B::__rsc_spec()
    }
    fn next(&mut self) -> Option<(A::Item, B::Item)> {
        if self.tra() && self.left() == 0 {
            return None;
        }
        let x = match self.a.next() {
            Some(x) => x,
            None => return None,
        };
        match self.b.next() {
            Some(y) => Some((x, y)),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let (al, ah) = self.a.size_hint();
        let (bl, bh) = self.b.size_hint();
        let hi = match (ah, bh) {
            (Some(x), Some(y)) => Some(min_usize(x, y)),
            (Some(x), None) => Some(x),
            (None, Some(y)) => Some(y),
            (None, None) => None,
        };
        (min_usize(al, bl), hi)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn fold<Acc, F: FnMut(Acc, (A::Item, B::Item)) -> Acc>(self, init: Acc, f: F) -> Acc {
        let mut z = self;
        let mut f = f;
        let mut acc = init;
        // core's NoCoerce ZipImpl: by index, the shorter's length of pairs
        if A::__rsc_spec() & B::__rsc_spec() & 2 != 0 {
            let n = min_usize(z.a.size_hint().0, z.b.size_hint().0);
            for _ in 0..n {
                match (z.a.next(), z.b.next()) {
                    (Some(x), Some(y)) => acc = f(acc, (x, y)),
                    _ => unreachable!(),
                }
            }
            return acc;
        }
        if A::__rsc_spec() & B::__rsc_spec() & 1 == 0 {
            while let Some(x) = z.next() {
                acc = f(acc, x);
            }
            return acc;
        }
        loop {
            let (n, more) = match z.size_hint().1 {
                Some(n) => (n, false),
                None => (usize::MAX, true),
            };
            for _ in 0..n {
                match (z.a.next(), z.b.next()) {
                    (Some(x), Some(y)) => acc = f(acc, (x, y)),
                    _ => unreachable!(),
                }
            }
            if !more {
                return acc;
            }
        }
    }
}

/// The longer one is trimmed from the back first (core's general Zip;
/// two TRA iterators trim nothing once the shorter is used up).
impl<A: DoubleEndedIterator + ExactSizeIterator, B: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Zip<A, B> {
    fn next_back(&mut self) -> Option<(A::Item, B::Item)> {
        // (inline, not `self.tra()`/`self.left()`: with two bounds that
        // share Iterator, rsc can't use the inherent impl's, G29)
        let tra = A::__rsc_spec() & B::__rsc_spec() & 4 != 0;
        if tra && min_usize(ExactSizeIterator::len(&self.a), ExactSizeIterator::len(&self.b)) == 0 {
            return None;
        }
        let a_sz = ExactSizeIterator::len(&self.a);
        let b_sz = ExactSizeIterator::len(&self.b);
        if a_sz > b_sz {
            let mut k = a_sz - b_sz;
            while k > 0 {
                self.a.next_back();
                k -= 1;
            }
        } else if b_sz > a_sz {
            let mut k = b_sz - a_sz;
            while k > 0 {
                self.b.next_back();
                k -= 1;
            }
        }
        // core's TRA Zip takes the last pair by index, at the front: from
        // there a Skip runs its skipped prefix (here, its `next`)
        if tra && ExactSizeIterator::len(&self.a) == 1 {
            return match (self.a.next(), self.b.next()) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
        }
        match (self.a.next_back(), self.b.next_back()) {
            (Some(x), Some(y)) => Some((x, y)),
            _ => None,
        }
    }
}

impl<A: ExactSizeIterator, B: ExactSizeIterator> ExactSizeIterator for Zip<A, B> {}

/// The first `n` items are skipped (by one `nth`) at the first `next`.
#[derive(Clone)]
pub struct Skip<I> {
    iter: I,
    n: usize,
}

impl<I: Iterator> Iterator for Skip<I> {
    type Item = I::Item;
    fn __rsc_in_place<U>() -> bool {
        I::__rsc_in_place::<U>()
    }
    fn __rsc_spec() -> u8 {
        // core's: TrustedLen over a TrustedRandomAccess; each TRA kind as
        // its inner's
        let s = I::__rsc_spec();
        (if s & 4 != 0 { 1 } else { 0 }) | (s & 6)
    }
    fn next(&mut self) -> Option<I::Item> {
        if self.n > 0 {
            let n = self.n;
            self.n = 0;
            self.iter.nth(n)
        } else {
            self.iter.next()
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let (lower, upper) = self.iter.size_hint();
        let hi = match upper {
            Some(x) => Some(sat_sub(x, self.n)),
            None => None,
        };
        (sat_sub(lower, self.n), hi)
    }
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        if self.n > 0 {
            let skip = self.n;
            self.n = 0;
            let k = if n > usize::MAX - skip {
                if self.iter.nth(skip - 1).is_none() {
                    return None;
                }
                n
            } else {
                skip + n
            };
            self.iter.nth(k)
        } else {
            self.iter.nth(n)
        }
    }
    fn fold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut it = self.iter;
        if self.n > 0 && it.nth(self.n - 1).is_none() {
            return init;
        }
        it.fold(init, g)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        let mut n = n;
        let skip_inner = self.n;
        let skip_and_advance = sat_add(skip_inner, n);
        let remainder = self.iter.__rsc_advance_by(skip_and_advance);
        let advanced_inner = skip_and_advance - remainder;
        n -= sat_sub(advanced_inner, skip_inner);
        self.n = sat_sub(self.n, advanced_inner);
        if remainder == 0 && n > 0 {
            n = self.iter.__rsc_advance_by(n);
        }
        n
    }
    fn try_fold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let n = self.n;
        self.n = 0;
        if n > 0 && self.iter.nth(n - 1).is_none() {
            return R::__rsc_output(init);
        }
        self.iter.try_fold(init, g)
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Skip<I> {
    fn next_back(&mut self) -> Option<I::Item> {
        if ExactSizeIterator::len(self) > 0 { self.iter.next_back() } else { None }
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        let len = ExactSizeIterator::len(self);
        if n < len {
            self.iter.nth_back(n)
        } else {
            if len > 0 {
                self.iter.nth_back(len - 1);
            }
            None
        }
    }
    /// core's: the inner try_rfold, stopped after `len` items.
    fn try_rfold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut n = ExactSizeIterator::len(self);
        if n == 0 {
            return R::__rsc_output(init);
        }
        let mut g = g;
        let r: Result<Acc, R> = self.iter.try_rfold(init, |acc: Acc, x: I::Item| {
            n -= 1;
            let r = g(acc, x);
            if n == 0 { Result::Err(r) } else { r.__rsc_branch() }
        });
        into_try(r)
    }
    fn rfold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        ok_rfold(&mut s, init, g)
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        let min = min_usize(ExactSizeIterator::len(self), n);
        self.iter.__rsc_advance_back_by(min);
        n - min
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for Skip<I> {}

/// G212: core's Fuse<I> for an I that isn't FusedIterator: `iter` goes
/// None at the first None from either end, and is never asked again.
#[derive(Clone)]
pub struct Fuse<I> {
    iter: Option<I>,
}

impl<I: Iterator> Iterator for Fuse<I> {
    type Item = I::Item;
    fn __rsc_spec() -> u8 {
        // core's: TrustedLen and TrustedRandomAccess as I's
        I::__rsc_spec()
    }
    fn next(&mut self) -> Option<I::Item> {
        let r = match self.iter {
            Some(ref mut it) => it.next(),
            None => return None,
        };
        if r.is_none() {
            self.iter = None;
        }
        r
    }
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        let r = match self.iter {
            Some(ref mut it) => it.nth(n),
            None => return None,
        };
        if r.is_none() {
            self.iter = None;
        }
        r
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self.iter {
            Some(ref it) => it.size_hint(),
            None => (0, Some(0)),
        }
    }
    fn count(self) -> usize {
        let iter = self.iter;
        match iter {
            Some(it) => it.count(),
            None => 0,
        }
    }
    fn last(self) -> Option<I::Item> {
        let iter = self.iter;
        match iter {
            Some(it) => it.last(),
            None => None,
        }
    }
    fn fold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let iter = self.iter;
        match iter {
            Some(it) => it.fold(init, g),
            None => init,
        }
    }
}

impl<I: DoubleEndedIterator> DoubleEndedIterator for Fuse<I> {
    fn next_back(&mut self) -> Option<I::Item> {
        let r = match self.iter {
            Some(ref mut it) => it.next_back(),
            None => return None,
        };
        if r.is_none() {
            self.iter = None;
        }
        r
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        let r = match self.iter {
            Some(ref mut it) => it.nth_back(n),
            None => return None,
        };
        if r.is_none() {
            self.iter = None;
        }
        r
    }
    fn rfold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let iter = self.iter;
        match iter {
            Some(it) => it.rfold(init, g),
            None => init,
        }
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for Fuse<I> {}

#[derive(Clone)]
pub struct Take<I> {
    iter: I,
    n: usize,
}

impl<I: Iterator> Iterator for Take<I> {
    type Item = I::Item;
    fn __rsc_spec() -> u8 {
        I::__rsc_spec() & 1
    }
    fn next(&mut self) -> Option<I::Item> {
        if self.n != 0 {
            self.n -= 1;
            self.iter.next()
        } else {
            None
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.n == 0 {
            return (0, Some(0));
        }
        let (lower, upper) = self.iter.size_hint();
        let hi = match upper {
            Some(x) => {
                if x < self.n { Some(x) } else { Some(self.n) }
            }
            None => Some(self.n),
        };
        (min_usize(lower, self.n), hi)
    }
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        if self.n > n {
            self.n -= n + 1;
            self.iter.nth(n)
        } else {
            if self.n > 0 {
                self.iter.nth(self.n - 1);
                self.n = 0;
            }
            None
        }
    }
    /// core's: the inner try_fold, stopped after the n-th item.
    fn try_fold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        if self.n == 0 {
            return R::__rsc_output(init);
        }
        let n = &mut self.n;
        let mut g = g;
        let r: Result<Acc, R> = self.iter.try_fold(init, |acc: Acc, x: I::Item| {
            *n -= 1;
            let r = g(acc, x);
            if *n == 0 { Result::Err(r) } else { r.__rsc_branch() }
        });
        into_try(r)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        let min = min_usize(self.n, n);
        let rem = self.iter.__rsc_advance_by(min);
        let advanced = min - rem;
        self.n -= advanced;
        n - advanced
    }
    /// core's SpecTake over a TrustedRandomAccess proper (G130): exactly
    /// min(n, size) items, by index there, so the inner is never asked
    /// past them (a Skip past its end runs no skipped prefix; a Zip's
    /// longer side makes no extra item).
    fn fold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        if I::__rsc_spec() & 4 != 0 {
            let mut g = g;
            let mut acc = init;
            for _ in 0..min_usize(s.n, s.iter.size_hint().0) {
                match s.iter.next() {
                    Some(x) => acc = g(acc, x),
                    None => unreachable!(),
                }
            }
            return acc;
        }
        ok_fold(&mut s, init, g)
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Take<I> {
    fn next_back(&mut self) -> Option<I::Item> {
        if self.n == 0 {
            None
        } else {
            let n = self.n;
            self.n -= 1;
            let len = ExactSizeIterator::len(&self.iter);
            self.iter.nth_back(sat_sub(len, n))
        }
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        let len = ExactSizeIterator::len(&self.iter);
        if self.n > n {
            let m = sat_sub(len, self.n) + n;
            self.n -= n + 1;
            self.iter.nth_back(m)
        } else {
            if len > 0 {
                self.iter.nth_back(len - 1);
            }
            None
        }
    }
    /// core's: the inner trimmed to `n` by one nth_back, then its try_rfold.
    fn try_rfold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        if self.n == 0 {
            return R::__rsc_output(init);
        }
        let len = ExactSizeIterator::len(&self.iter);
        if len > self.n && self.iter.nth_back(len - self.n - 1).is_none() {
            return R::__rsc_output(init);
        }
        self.iter.try_rfold(init, g)
    }
    fn rfold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        if s.n == 0 {
            return init;
        }
        let len = ExactSizeIterator::len(&s.iter);
        if len > s.n && s.iter.nth_back(len - s.n - 1).is_none() {
            return init;
        }
        s.iter.rfold(init, g)
    }
    /// core's: the inner is first trimmed to `n` from the back.
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        let trim_inner = sat_sub(ExactSizeIterator::len(&self.iter), self.n);
        let advance_by = sat_add(trim_inner, n);
        let remainder = self.iter.__rsc_advance_back_by(advance_by);
        let advanced_by = advance_by - remainder - trim_inner;
        self.n -= advanced_by;
        n - advanced_by
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for Take<I> {}

#[derive(Clone)]
pub struct StepBy<I> {
    iter: I,
    step_minus_one: usize,
    first_take: bool,
}

impl<I: Iterator> Iterator for StepBy<I> {
    type Item = I::Item;
    fn __rsc_spec() -> u8 {
        // core's: TrustedLen over a TrustedRandomAccess (proper)
        if I::__rsc_spec() & 4 != 0 { 1 } else { 0 }
    }
    fn next(&mut self) -> Option<I::Item> {
        let step = if self.first_take { 0 } else { self.step_minus_one };
        self.first_take = false;
        self.iter.nth(step)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let (low, high) = self.iter.size_hint();
        let first = self.first_take;
        let step = self.step_minus_one;
        let hi = match high {
            Some(h) => Some(step_size(h, step, first)),
            None => None,
        };
        (step_size(low, step, first), hi)
    }
    /// core's: the first item if not yet taken, then one `nth` over the
    /// `n` steps (more than one only when `n * step` overflows).
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        let mut n = n;
        if self.first_take {
            self.first_take = false;
            let first = self.iter.next();
            if n == 0 {
                return first;
            }
            n -= 1;
        }
        let mut step = self.step_minus_one + 1;
        if n == usize::MAX {
            self.iter.nth(step - 1);
        } else {
            n += 1;
        }
        loop {
            if n <= usize::MAX / step {
                return self.iter.nth(n * step - 1);
            }
            let div_n = usize::MAX / n;
            let div_step = usize::MAX / step;
            let nth_n = div_n * n;
            let nth_step = div_step * step;
            let nth = if nth_n > nth_step {
                step -= div_n;
                nth_n
            } else {
                n -= div_step;
                nth_step
            };
            self.iter.nth(nth - 1);
        }
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    /// G99: core 1.97's spec_try_fold: the first item by `next` (not
    /// `nth(0)`, which `next` uses), then `nth(step - 1)` each time.
    fn try_fold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        let mut acc = init;
        if self.first_take {
            self.first_take = false;
            match self.iter.next() {
                None => return R::__rsc_output(acc),
                Some(x) => match g(acc, x).__rsc_branch() {
                    Result::Ok(c) => acc = c,
                    Result::Err(r) => return r,
                },
            }
        }
        let step = self.step_minus_one;
        while let Some(x) = self.iter.nth(step) {
            match g(acc, x).__rsc_branch() {
                Result::Ok(c) => acc = c,
                Result::Err(r) => return r,
            }
        }
        R::__rsc_output(acc)
    }
    /// G99: core 1.97's spec_fold, as try_fold.
    fn fold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        let mut g = g;
        let mut acc = init;
        if s.first_take {
            s.first_take = false;
            match s.iter.next() {
                None => return acc,
                Some(x) => acc = g(acc, x),
            }
        }
        let step = s.step_minus_one;
        while let Some(x) = s.iter.nth(step) {
            acc = g(acc, x);
        }
        acc
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> StepBy<I> {
    /// core's: how far from the back the last item to yield is.
    fn next_back_index(&self) -> usize {
        let rem = ExactSizeIterator::len(&self.iter) % (self.step_minus_one + 1);
        if self.first_take {
            if rem == 0 { self.step_minus_one } else { rem - 1 }
        } else {
            rem
        }
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for StepBy<I> {
    fn next_back(&mut self) -> Option<I::Item> {
        let k = self.next_back_index();
        self.iter.nth_back(k)
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        // core's: n steps past the next back item, saturating
        let step = self.step_minus_one + 1;
        let k = self.next_back_index();
        let skip = if n > (usize::MAX - k) / step { usize::MAX } else { n * step + k };
        self.iter.nth_back(skip)
    }
    /// core's spec_try_rfold: next_back, then `nth_back(step - 1)` each time.
    fn try_rfold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        let mut acc = match self.next_back() {
            None => return R::__rsc_output(init),
            Some(x) => match g(init, x).__rsc_branch() {
                Result::Ok(c) => c,
                Result::Err(r) => return r,
            },
        };
        let step = self.step_minus_one;
        while let Some(x) = self.iter.nth_back(step) {
            match g(acc, x).__rsc_branch() {
                Result::Ok(c) => acc = c,
                Result::Err(r) => return r,
            }
        }
        R::__rsc_output(acc)
    }
    fn rfold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        let mut g = g;
        let mut acc = match s.next_back() {
            None => return init,
            Some(x) => g(init, x),
        };
        let step = s.step_minus_one;
        while let Some(x) = s.iter.nth_back(step) {
            acc = g(acc, x);
        }
        acc
    }
}

/// How many of `n` items a StepBy yields.
fn step_size(n: usize, step_minus_one: usize, first: bool) -> usize {
    if first {
        if n == 0 { 0 } else { 1 + (n - 1) / (step_minus_one + 1) }
    } else {
        n / (step_minus_one + 1)
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for StepBy<I> {}

/// G64: core's shape, now that rsc has G6 (a field's `I::Item`).
pub struct Peekable<I: Iterator> {
    iter: I,
    peeked: Option<Option<I::Item>>,
}

impl<I: Iterator + Clone> Clone for Peekable<I>
where
    I::Item: Clone,
{
    fn clone(&self) -> Peekable<I> {
        Peekable { iter: self.iter.clone(), peeked: self.peeked.clone() }
    }
}

impl<I: Iterator> Iterator for Peekable<I> {
    type Item = I::Item;
    fn __rsc_spec() -> u8 {
        I::__rsc_spec() & 1
    }
    fn next(&mut self) -> Option<I::Item> {
        match self.peeked.take() {
            Some(v) => v,
            None => self.iter.next(),
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let peek_len = match &self.peeked {
            Some(None) => return (0, Some(0)),
            Some(Some(_)) => 1,
            None => 0,
        };
        let (lo, hi) = self.iter.size_hint();
        let hi = match hi {
            Some(h) => {
                if h > usize::MAX - peek_len { None } else { Some(h + peek_len) }
            }
            None => None,
        };
        (sat_add(lo, peek_len), hi)
    }
    fn nth(&mut self, n: usize) -> Option<I::Item> {
        match self.peeked.take() {
            Some(None) => None,
            Some(Some(x)) => {
                if n == 0 { Some(x) } else { self.iter.nth(n - 1) }
            }
            None => self.iter.nth(n),
        }
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        let acc = match self.peeked.take() {
            Some(None) => return R::__rsc_output(init),
            Some(Some(v)) => match g(init, v).__rsc_branch() {
                Result::Ok(c) => c,
                Result::Err(r) => return r,
            },
            None => init,
        };
        self.iter.try_fold(acc, g)
    }
    fn fold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        let acc = match self.peeked {
            Some(None) => return init,
            Some(Some(v)) => g(init, v),
            None => init,
        };
        self.iter.fold(acc, g)
    }
}

impl<I: DoubleEndedIterator> DoubleEndedIterator for Peekable<I> {
    fn next_back(&mut self) -> Option<I::Item> {
        match &mut self.peeked {
            Some(None) => None,
            Some(v) => match self.iter.next_back() {
                Some(x) => Some(x),
                None => v.take(),
            },
            None => self.iter.next_back(),
        }
    }
    /// core's: the peeked item last; kept if the inner one stops.
    fn try_rfold<Acc, G: FnMut(Acc, I::Item) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        match self.peeked.take() {
            Some(None) => R::__rsc_output(init),
            Some(Some(v)) => match self.iter.try_rfold(init, |c: Acc, x: I::Item| g(c, x)).__rsc_branch() {
                Result::Ok(acc) => g(acc, v),
                Result::Err(r) => {
                    self.peeked = Some(Some(v));
                    r
                }
            },
            None => self.iter.try_rfold(init, g),
        }
    }
    fn rfold<Acc, G: FnMut(Acc, I::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        match self.peeked {
            Some(None) => init,
            Some(Some(v)) => {
                let acc = self.iter.rfold(init, |c: Acc, x: I::Item| g(c, x));
                g(acc, v)
            }
            None => self.iter.rfold(init, g),
        }
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for Peekable<I> {}

impl<I: Iterator> Peekable<I> {
    /// The next item, kept for the next `next`.
    pub fn peek(&mut self) -> Option<&I::Item> {
        if self.peeked.is_none() {
            self.peeked = Some(self.iter.next());
        }
        match &self.peeked {
            Some(Some(x)) => Some(x),
            _ => None,
        }
    }

    pub fn peek_mut(&mut self) -> Option<&mut I::Item> {
        if self.peeked.is_none() {
            self.peeked = Some(self.iter.next());
        }
        match &mut self.peeked {
            Some(Some(x)) => Some(x),
            _ => None,
        }
    }

    /// G64: the next item if `func` is true of it; else it stays peeked.
    pub fn next_if<F: FnOnce(&I::Item) -> bool>(&mut self, func: F) -> Option<I::Item> {
        let unpeek = match self.next() {
            Some(item) => {
                if func(&item) {
                    return Some(item);
                }
                Some(item)
            }
            None => None,
        };
        self.peeked = Some(unpeek);
        None
    }

    /// The next item if it equals `expected`.
    pub fn next_if_eq<T: ?Sized>(&mut self, expected: &T) -> Option<I::Item>
    where
        I::Item: PartialEq<T>,
    {
        self.next_if(|next: &I::Item| *next == *expected)
    }
}

/// G64: `iter::from_fn(f)`: `f()` each `next`.
pub fn from_fn<T, F: FnMut() -> Option<T>>(f: F) -> FromFn<F> {
    FromFn(f)
}

#[derive(Clone)]
pub struct FromFn<F>(F);

impl<T, F: FnMut() -> Option<T>> Iterator for FromFn<F> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        (self.0)()
    }
}

/// G138: `iter::successors(first, succ)`: first, then `succ` of each item
/// until it gives None (asked once per item, as it's yielded).
pub fn successors<T, F: FnMut(&T) -> Option<T>>(first: Option<T>, succ: F) -> Successors<T, F> {
    Successors { next: first, succ }
}

pub struct Successors<T, F> {
    next: Option<T>,
    succ: F,
}

impl<T, F: FnMut(&T) -> Option<T>> Iterator for Successors<T, F> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        let item = match self.next.take() {
            Some(x) => x,
            None => return None,
        };
        self.next = (self.succ)(&item);
        Some(item)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.next.is_some() { (1, None) } else { (0, Some(0)) }
    }
}

/// G138: `iter::repeat_with(f)`: `f()` each `next`, without end
/// (TrustedLen, as core's: `repeat_with(f).take(n)` collects to exactly n).
pub fn repeat_with<A, F: FnMut() -> A>(repeater: F) -> RepeatWith<F> {
    RepeatWith { repeater }
}

pub struct RepeatWith<F> {
    repeater: F,
}

impl<A, F: FnMut() -> A> Iterator for RepeatWith<F> {
    type Item = A;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<A> {
        Some((self.repeater)())
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }
}

#[derive(Clone)]
pub struct Copied<I> {
    it: I,
}

impl<'a, T: Copy + 'a, I: Iterator<Item = &'a T>> Iterator for Copied<I> {
    type Item = T;
    fn __rsc_in_place<U>() -> bool {
        I::__rsc_in_place::<U>()
    }
    fn __rsc_spec() -> u8 {
        I::__rsc_spec()
    }
    fn next(&mut self) -> Option<T> {
        match self.it.next() {
            Some(x) => Some(*x),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.it.size_hint()
    }
    fn nth(&mut self, n: usize) -> Option<T> {
        match self.it.nth(n) {
            Some(x) => Some(*x),
            None => None,
        }
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        self.it.__rsc_advance_by(n)
    }
    fn try_fold<Acc, G: FnMut(Acc, T) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        self.it.try_fold(init, |acc: Acc, x: &'a T| g(acc, *x))
    }
    fn fold<Acc, G: FnMut(Acc, T) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        self.it.fold(init, |acc: Acc, x: &'a T| g(acc, *x))
    }
}

// G10 (S's ab2ba8c): core's DoubleEndedIterator and ExactSizeIterator.
impl<'a, T: Copy + 'a, I: DoubleEndedIterator<Item = &'a T>> DoubleEndedIterator for Copied<I> {
    fn next_back(&mut self) -> Option<T> {
        match self.it.next_back() {
            Some(x) => Some(*x),
            None => None,
        }
    }
    fn try_rfold<Acc, G: FnMut(Acc, T) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        self.it.try_rfold(init, |acc: Acc, x: &'a T| g(acc, *x))
    }
    fn rfold<Acc, G: FnMut(Acc, T) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        self.it.rfold(init, |acc: Acc, x: &'a T| g(acc, *x))
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        self.it.__rsc_advance_back_by(n)
    }
}

impl<'a, T: Copy + 'a, I: ExactSizeIterator<Item = &'a T>> ExactSizeIterator for Copied<I> {}

#[derive(Clone)]
pub struct Cloned<I> {
    it: I,
}

impl<'a, T: Clone + 'a, I: Iterator<Item = &'a T>> Iterator for Cloned<I> {
    type Item = T;
    fn __rsc_in_place<U>() -> bool {
        I::__rsc_in_place::<U>()
    }
    fn __rsc_spec() -> u8 {
        I::__rsc_spec()
    }
    fn next(&mut self) -> Option<T> {
        match self.it.next() {
            Some(x) => Some(x.clone()),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.it.size_hint()
    }
    fn nth(&mut self, n: usize) -> Option<T> {
        match self.it.nth(n) {
            Some(x) => Some(x.clone()),
            None => None,
        }
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        self.it.__rsc_advance_by(n)
    }
    fn try_fold<Acc, G: FnMut(Acc, T) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        self.it.try_fold(init, |acc: Acc, x: &'a T| g(acc, x.clone()))
    }
    fn fold<Acc, G: FnMut(Acc, T) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        self.it.fold(init, |acc: Acc, x: &'a T| g(acc, x.clone()))
    }
}

// G10 (S's ab2ba8c): core's DoubleEndedIterator and ExactSizeIterator.
impl<'a, T: Clone + 'a, I: DoubleEndedIterator<Item = &'a T>> DoubleEndedIterator for Cloned<I> {
    fn next_back(&mut self) -> Option<T> {
        match self.it.next_back() {
            Some(x) => Some(x.clone()),
            None => None,
        }
    }
    fn try_rfold<Acc, G: FnMut(Acc, T) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        self.it.try_rfold(init, |acc: Acc, x: &'a T| g(acc, x.clone()))
    }
    fn rfold<Acc, G: FnMut(Acc, T) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        self.it.rfold(init, |acc: Acc, x: &'a T| g(acc, x.clone()))
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        self.it.__rsc_advance_back_by(n)
    }
}

impl<'a, T: Clone + 'a, I: ExactSizeIterator<Item = &'a T>> ExactSizeIterator for Cloned<I> {}

// ---- the closure adapters ----
//
// G5: each impl names the items as params of their own (`I: Iterator<Item
// = A>, F: FnMut(A) -> B`), not as `I::Item`. Each calls its closure only
// from its own `next`/`next_back`, once per item it's handed, as core's;
// `nth` is the default (so `map(f).nth(k)` calls `f` for the skipped
// items too, as in rustc).

/// `f` on each item; Clone as core's derive.
#[derive(Clone)]
pub struct Map<I, F> {
    iter: I,
    f: F,
}

impl<A, B, I: Iterator<Item = A>, F: FnMut(A) -> B> Iterator for Map<I, F> {
    type Item = B;
    fn __rsc_in_place<U>() -> bool {
        I::__rsc_in_place::<U>()
    }
    fn __rsc_spec() -> u8 {
        I::__rsc_spec()
    }
    fn next(&mut self) -> Option<B> {
        match self.iter.next() {
            Some(x) => Some((self.f)(x)),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
    fn fold<Acc, G: FnMut(Acc, B) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut f = self.f;
        let mut g = g;
        self.iter.fold(init, |acc: Acc, x: A| g(acc, f(x)))
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, B) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let f = &mut self.f;
        let mut g = g;
        self.iter.try_fold(init, |acc: Acc, x: A| g(acc, f(x)))
    }
}

impl<A, B, I: DoubleEndedIterator<Item = A>, F: FnMut(A) -> B> DoubleEndedIterator for Map<I, F> {
    fn next_back(&mut self) -> Option<B> {
        match self.iter.next_back() {
            Some(x) => Some((self.f)(x)),
            None => None,
        }
    }
    fn try_rfold<Acc, G: FnMut(Acc, B) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let f = &mut self.f;
        let mut g = g;
        self.iter.try_rfold(init, |acc: Acc, x: A| g(acc, f(x)))
    }
    fn rfold<Acc, G: FnMut(Acc, B) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut f = self.f;
        let mut g = g;
        self.iter.rfold(init, |acc: Acc, x: A| g(acc, f(x)))
    }
}

impl<A, B, I: ExactSizeIterator<Item = A>, F: FnMut(A) -> B> ExactSizeIterator for Map<I, F> {}

/// `f` on a reference to each item as it passes (not TrustedLen, as
/// core's).
pub struct Inspect<I, F> {
    iter: I,
    f: F,
}

impl<A, I: Iterator<Item = A>, F: FnMut(&A)> Iterator for Inspect<I, F> {
    type Item = A;
    fn next(&mut self) -> Option<A> {
        let x = self.iter.next();
        if let Some(a) = &x {
            (self.f)(a);
        }
        x
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
    fn fold<Acc, G: FnMut(Acc, A) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut f = self.f;
        let mut g = g;
        self.iter.fold(init, |acc: Acc, x: A| {
            f(&x);
            g(acc, x)
        })
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, A) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let f = &mut self.f;
        let mut g = g;
        self.iter.try_fold(init, |acc: Acc, x: A| {
            f(&x);
            g(acc, x)
        })
    }
}

impl<A, I: DoubleEndedIterator<Item = A>, F: FnMut(&A)> DoubleEndedIterator for Inspect<I, F> {
    fn next_back(&mut self) -> Option<A> {
        let x = self.iter.next_back();
        if let Some(a) = &x {
            (self.f)(a);
        }
        x
    }
    fn try_rfold<Acc, G: FnMut(Acc, A) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let f = &mut self.f;
        let mut g = g;
        self.iter.try_rfold(init, |acc: Acc, x: A| {
            f(&x);
            g(acc, x)
        })
    }
    fn rfold<Acc, G: FnMut(Acc, A) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut f = self.f;
        let mut g = g;
        self.iter.rfold(init, |acc: Acc, x: A| {
            f(&x);
            g(acc, x)
        })
    }
}

impl<A, I: ExactSizeIterator<Item = A>, F: FnMut(&A)> ExactSizeIterator for Inspect<I, F> {}

/// G138: `scan`. Core's next and size_hint (none of its other impls: it's
/// neither DoubleEnded nor ExactSize; its try_fold visits the same items).
pub struct Scan<I, St, F> {
    iter: I,
    f: F,
    state: St,
}

impl<B, I: Iterator, St, F: FnMut(&mut St, I::Item) -> Option<B>> Iterator for Scan<I, St, F> {
    type Item = B;
    fn next(&mut self) -> Option<B> {
        match self.iter.next() {
            Some(a) => (self.f)(&mut self.state, a),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.iter.size_hint().1)
    }
}

/// G138: `map_while`, as Scan.
pub struct MapWhile<I, P> {
    iter: I,
    predicate: P,
}

impl<B, I: Iterator, P: FnMut(I::Item) -> Option<B>> Iterator for MapWhile<I, P> {
    type Item = B;
    fn next(&mut self) -> Option<B> {
        match self.iter.next() {
            Some(x) => (self.predicate)(x),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.iter.size_hint().1)
    }
}

/// G138: `cycle`. Core's next and size_hint; its try_fold and advance_by
/// visit the same items (by next here). Not `Flatten<Repeat<I>>`: that
/// never ends on an empty start, where core's gives None.
pub struct Cycle<I> {
    orig: I,
    iter: I,
}

impl<I: Clone + Iterator> Iterator for Cycle<I> {
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        match self.iter.next() {
            None => {
                self.iter = self.orig.clone();
                self.iter.next()
            }
            y => y,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self.orig.size_hint() {
            (0, Some(0)) => (0, Some(0)),
            (0, _) => (0, None),
            _ => (usize::MAX, None),
        }
    }
}

/// The items the predicate is true of.
pub struct Filter<I, P> {
    iter: I,
    pred: P,
}

impl<A, I: Iterator<Item = A>, P: FnMut(&A) -> bool> Iterator for Filter<I, P> {
    type Item = A;
    /// core's: the inner `find` (so its try_fold).
    fn next(&mut self) -> Option<A> {
        let p = &mut self.pred;
        self.iter.find(|x: &A| p(x))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.iter.size_hint().1)
    }
    fn fold<Acc, G: FnMut(Acc, A) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut p = self.pred;
        let mut g = g;
        self.iter.fold(init, |acc: Acc, x: A| if p(&x) { g(acc, x) } else { acc })
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, A) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let p = &mut self.pred;
        let mut g = g;
        self.iter.try_fold(init, |acc: Acc, x: A| if p(&x) { g(acc, x) } else { R::__rsc_output(acc) })
    }
}

impl<A, I: DoubleEndedIterator<Item = A>, P: FnMut(&A) -> bool> DoubleEndedIterator for Filter<I, P> {
    /// core's: the inner `rfind` (so its try_rfold).
    fn next_back(&mut self) -> Option<A> {
        let p = &mut self.pred;
        self.iter.rfind(|x: &A| p(x))
    }
    fn try_rfold<Acc, G: FnMut(Acc, A) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let p = &mut self.pred;
        let mut g = g;
        self.iter.try_rfold(init, |acc: Acc, x: A| if p(&x) { g(acc, x) } else { R::__rsc_output(acc) })
    }
    fn rfold<Acc, G: FnMut(Acc, A) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut p = self.pred;
        let mut g = g;
        self.iter.rfold(init, |acc: Acc, x: A| if p(&x) { g(acc, x) } else { acc })
    }
}

/// The `Some`s of `f`.
pub struct FilterMap<I, F> {
    iter: I,
    f: F,
}

impl<A, B, I: Iterator<Item = A>, F: FnMut(A) -> Option<B>> Iterator for FilterMap<I, F> {
    type Item = B;
    /// core's: the inner `find_map` (so its try_fold).
    fn next(&mut self) -> Option<B> {
        let f = &mut self.f;
        self.iter.find_map(|x: A| f(x))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.iter.size_hint().1)
    }
    fn fold<Acc, G: FnMut(Acc, B) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut f = self.f;
        let mut g = g;
        self.iter.fold(init, |acc: Acc, x: A| match f(x) {
            Some(y) => g(acc, y),
            None => acc,
        })
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, B) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let f = &mut self.f;
        let mut g = g;
        self.iter.try_fold(init, |acc: Acc, x: A| match f(x) {
            Some(y) => g(acc, y),
            None => R::__rsc_output(acc),
        })
    }
}

impl<A, B, I: DoubleEndedIterator<Item = A>, F: FnMut(A) -> Option<B>> DoubleEndedIterator for FilterMap<I, F> {
    /// core's: by the inner try_rfold.
    fn next_back(&mut self) -> Option<B> {
        let f = &mut self.f;
        let r: Result<(), B> = self.iter.try_rfold((), |_: (), x: A| match f(x) {
            Some(y) => Result::Err(y),
            None => Result::Ok(()),
        });
        match r {
            Result::Err(y) => Some(y),
            Result::Ok(_) => None,
        }
    }
    fn try_rfold<Acc, G: FnMut(Acc, B) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let f = &mut self.f;
        let mut g = g;
        self.iter.try_rfold(init, |acc: Acc, x: A| match f(x) {
            Some(y) => g(acc, y),
            None => R::__rsc_output(acc),
        })
    }
    fn rfold<Acc, G: FnMut(Acc, B) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut f = self.f;
        let mut g = g;
        self.iter.rfold(init, |acc: Acc, x: A| match f(x) {
            Some(y) => g(acc, y),
            None => acc,
        })
    }
}

/// Up to the first item the predicate is false of (which is dropped);
/// then nothing more is asked of the inner iterator.
pub struct TakeWhile<I, P> {
    iter: I,
    done: bool,
    pred: P,
}

impl<A, I: Iterator<Item = A>, P: FnMut(&A) -> bool> Iterator for TakeWhile<I, P> {
    type Item = A;
    fn next(&mut self) -> Option<A> {
        if self.done {
            return None;
        }
        let x = match self.iter.next() {
            Some(x) => x,
            None => return None,
        };
        if (self.pred)(&x) {
            Some(x)
        } else {
            self.done = true;
            None
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.done { (0, Some(0)) } else { (0, self.iter.size_hint().1) }
    }
    /// core's: the inner try_fold, stopped at the first item `pred` is
    /// false of.
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, A) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        if self.done {
            return R::__rsc_output(init);
        }
        let done = &mut self.done;
        let p = &mut self.pred;
        let mut g = g;
        let r: Result<Acc, R> = self.iter.try_fold(init, |acc: Acc, x: A| {
            if p(&x) {
                g(acc, x).__rsc_branch()
            } else {
                *done = true;
                Result::Err(R::__rsc_output(acc))
            }
        });
        into_try(r)
    }
    fn fold<Acc, G: FnMut(Acc, A) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        ok_fold(&mut s, init, g)
    }
}

/// From the first item the predicate is false of; the predicate isn't
/// asked again.
pub struct SkipWhile<I, P> {
    iter: I,
    done: bool,
    pred: P,
}

impl<A, I: Iterator<Item = A>, P: FnMut(&A) -> bool> Iterator for SkipWhile<I, P> {
    type Item = A;
    /// core's: the inner `find` (so its try_fold).
    fn next(&mut self) -> Option<A> {
        let done = &mut self.done;
        let p = &mut self.pred;
        self.iter.find(|x: &A| {
            if *done || !p(x) {
                *done = true;
                true
            } else {
                false
            }
        })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.iter.size_hint().1)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    fn try_fold<Acc, G: FnMut(Acc, A) -> R, R: RscTry<Acc>>(&mut self, init: Acc, g: G) -> R {
        let mut g = g;
        let mut acc = init;
        if !self.done {
            match self.next() {
                Some(v) => match g(acc, v).__rsc_branch() {
                    Result::Ok(c) => acc = c,
                    Result::Err(r) => return r,
                },
                None => return R::__rsc_output(acc),
            }
        }
        self.iter.try_fold(acc, g)
    }
    fn fold<Acc, G: FnMut(Acc, A) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut s = self;
        let mut g = g;
        let mut acc = init;
        if !s.done {
            match s.next() {
                Some(v) => acc = g(acc, v),
                None => return acc,
            }
        }
        s.iter.fold(acc, g)
    }
}

/// core's FlattenCompat: the outer iterator (with `f`, as a Map) is fused,
/// dropped once it ends; `front` and `back` are the inner iterators in
/// progress at each end, each dropped as it ends (as core's `next` does;
/// core's `nth` and its try_fold-based methods, `any` and `find` among
/// them, keep an ended one until the next replaces it, so a user's inner
/// iterator with a Drop impl can see a different drop order). G56: `U` is
/// the closure's IntoIterator, as core's.
pub struct FlatMap<I, U: IntoIterator, F> {
    iter: Option<Map<I, F>>,
    front: Option<U::IntoIter>,
    back: Option<U::IntoIter>,
}

/// core's: Clone when the iterators and the closure are.
impl<I: Clone, U: IntoIterator, F: Clone> Clone for FlatMap<I, U, F>
where
    U::IntoIter: Clone,
{
    fn clone(&self) -> FlatMap<I, U, F> {
        FlatMap { iter: self.iter.clone(), front: self.front.clone(), back: self.back.clone() }
    }
}

/// The next of `u`'s items, `u` cleared when it has none.
fn next_or_clear<U: Iterator>(u: &mut Option<U>) -> Option<U::Item> {
    let r = match u {
        Some(it) => it.next(),
        None => return None,
    };
    if r.is_none() {
        *u = None;
    }
    r
}

fn back_or_clear<U: DoubleEndedIterator>(u: &mut Option<U>) -> Option<U::Item> {
    let r = match u {
        Some(it) => it.next_back(),
        None => return None,
    };
    if r.is_none() {
        *u = None;
    }
    r
}

/// FlattenCompat's size_hint: the two inner iterators' (None for none),
/// exact only when the outer one has nothing left.
fn flat_hint(front: Option<(usize, Option<usize>)>, back: Option<(usize, Option<usize>)>, rest: Option<(usize, Option<usize>)>) -> (usize, Option<usize>) {
    let (flo, fhi) = match front {
        Some(h) => h,
        None => (0, Some(0)),
    };
    let (blo, bhi) = match back {
        Some(h) => h,
        None => (0, Some(0)),
    };
    let rest = match rest {
        Some(h) => h,
        None => (0, Some(0)),
    };
    let hi = match (rest, fhi, bhi) {
        ((0, Some(0)), Some(a), Some(b)) => {
            if a > usize::MAX - b { None } else { Some(a + b) }
        }
        _ => None,
    };
    (sat_add(flo, blo), hi)
}

impl<I: Iterator, U: IntoIterator, F: FnMut(I::Item) -> U> Iterator for FlatMap<I, U, F> {
    type Item = U::Item;
    fn next(&mut self) -> Option<U::Item> {
        loop {
            let r = next_or_clear(&mut self.front);
            if r.is_some() {
                return r;
            }
            match next_or_clear(&mut self.iter) {
                Some(u) => self.front = Some(u.into_iter()),
                None => return next_or_clear(&mut self.back),
            }
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let f = match &self.front {
            Some(u) => Some(u.size_hint()),
            None => None,
        };
        let b = match &self.back {
            Some(u) => Some(u.size_hint()),
            None => None,
        };
        let r = match &self.iter {
            Some(m) => Some(m.size_hint()),
            None => None,
        };
        flat_hint(f, b, r)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    /// G233: core's FlattenCompat fold, count and last (its iter_fold):
    /// the front inner iterator, then the outer one's own fold (so a Zip
    /// in it takes its fold's exact length, never one more next), then
    /// the back.
    fn fold<Acc, G: FnMut(Acc, U::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        let mut acc = init;
        let front = self.front;
        let iter = self.iter;
        let back = self.back;
        if let Some(u) = front {
            acc = u.fold(acc, |c: Acc, x: U::Item| g(c, x));
        }
        if let Some(m) = iter {
            acc = m.fold(acc, |c: Acc, u: U| u.into_iter().fold(c, |d: Acc, x: U::Item| g(d, x)));
        }
        if let Some(u) = back {
            acc = u.fold(acc, |c: Acc, x: U::Item| g(c, x));
        }
        acc
    }
    fn count(self) -> usize {
        let front = self.front;
        let iter = self.iter;
        let back = self.back;
        let mut n = 0;
        if let Some(u) = front {
            n += u.count();
        }
        if let Some(m) = iter {
            n = m.fold(n, |c: usize, u: U| c + u.into_iter().count());
        }
        if let Some(u) = back {
            n += u.count();
        }
        n
    }
    fn last(self) -> Option<U::Item> {
        let front = self.front;
        let iter = self.iter;
        let back = self.back;
        let mut l = None;
        if let Some(u) = front {
            l = u.last();
        }
        if let Some(m) = iter {
            l = m.fold(l, |c: Option<U::Item>, u: U| match u.into_iter().last() {
                Some(x) => Some(x),
                None => c,
            });
        }
        if let Some(u) = back {
            if let Some(x) = u.last() {
                l = Some(x);
            }
        }
        l
    }
}

/// core's bound (G115: its Item still `U::Item`).
impl<I: DoubleEndedIterator, U: IntoIterator, F: FnMut(I::Item) -> U> DoubleEndedIterator for FlatMap<I, U, F>
where
    U::IntoIter: DoubleEndedIterator,
{
    fn next_back(&mut self) -> Option<U::Item> {
        loop {
            let r = back_or_clear(&mut self.back);
            if r.is_some() {
                return r;
            }
            match back_or_clear(&mut self.iter) {
                Some(u) => self.back = Some(u.into_iter()),
                None => return back_or_clear(&mut self.front),
            }
        }
    }
}

/// G56: `flatten`'s, FlatMap's without the closure (core's Flatten, a
/// FlattenCompat over the outer iterator itself, fused here by the Option).
pub struct Flatten<I: Iterator>
where
    I::Item: IntoIterator,
{
    iter: Option<I>,
    front: Option<<I::Item as IntoIterator>::IntoIter>,
    back: Option<<I::Item as IntoIterator>::IntoIter>,
}

impl<I: Iterator + Clone> Clone for Flatten<I>
where
    I::Item: IntoIterator,
    <I::Item as IntoIterator>::IntoIter: Clone,
{
    fn clone(&self) -> Flatten<I> {
        Flatten { iter: self.iter.clone(), front: self.front.clone(), back: self.back.clone() }
    }
}

impl<I: Iterator> Iterator for Flatten<I>
where
    I::Item: IntoIterator,
{
    type Item = <I::Item as IntoIterator>::Item;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let r = next_or_clear(&mut self.front);
            if r.is_some() {
                return r;
            }
            match next_or_clear(&mut self.iter) {
                Some(u) => self.front = Some(u.into_iter()),
                None => return next_or_clear(&mut self.back),
            }
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let f = match &self.front {
            Some(u) => Some(u.size_hint()),
            None => None,
        };
        let b = match &self.back {
            Some(u) => Some(u.size_hint()),
            None => None,
        };
        let r = match &self.iter {
            Some(m) => Some(m.size_hint()),
            None => None,
        };
        flat_hint(f, b, r)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        advance_by_try_fold(self, n)
    }
    /// G233: core's FlattenCompat fold, count and last (its iter_fold):
    /// the front inner iterator, then the outer one's own fold (so a Zip
    /// in it takes its fold's exact length, never one more next), then
    /// the back.
    fn fold<Acc, G: FnMut(Acc, <I::Item as IntoIterator>::Item) -> Acc>(self, init: Acc, g: G) -> Acc {
        let mut g = g;
        let mut acc = init;
        let front = self.front;
        let iter = self.iter;
        let back = self.back;
        if let Some(u) = front {
            acc = u.fold(acc, |c: Acc, x: <I::Item as IntoIterator>::Item| g(c, x));
        }
        if let Some(m) = iter {
            acc = m.fold(acc, |c: Acc, u: I::Item| u.into_iter().fold(c, |d: Acc, x: <I::Item as IntoIterator>::Item| g(d, x)));
        }
        if let Some(u) = back {
            acc = u.fold(acc, |c: Acc, x: <I::Item as IntoIterator>::Item| g(c, x));
        }
        acc
    }
    fn count(self) -> usize {
        let front = self.front;
        let iter = self.iter;
        let back = self.back;
        let mut n = 0;
        if let Some(u) = front {
            n += u.count();
        }
        if let Some(m) = iter {
            n = m.fold(n, |c: usize, u: I::Item| c + u.into_iter().count());
        }
        if let Some(u) = back {
            n += u.count();
        }
        n
    }
    fn last(self) -> Option<<I::Item as IntoIterator>::Item> {
        let front = self.front;
        let iter = self.iter;
        let back = self.back;
        let mut l = None;
        if let Some(u) = front {
            l = u.last();
        }
        if let Some(m) = iter {
            l = m.fold(l, |c: Option<<I::Item as IntoIterator>::Item>, u: I::Item| match u.into_iter().last() {
                Some(x) => Some(x),
                None => c,
            });
        }
        if let Some(u) = back {
            if let Some(x) = u.last() {
                l = Some(x);
            }
        }
        l
    }
}

/// As FlatMap's.
impl<I: DoubleEndedIterator> DoubleEndedIterator for Flatten<I>
where
    I::Item: IntoIterator,
    <I::Item as IntoIterator>::IntoIter: DoubleEndedIterator,
{
    fn next_back(&mut self) -> Option<Self::Item> {
        loop {
            let r = back_or_clear(&mut self.back);
            if r.is_some() {
                return r;
            }
            match back_or_clear(&mut self.iter) {
                Some(u) => self.back = Some(u.into_iter()),
                None => return back_or_clear(&mut self.front),
            }
        }
    }
}

/// max_by_key and min_by_key (core's `map(|x| (f(&x), x)).max_by(..)`):
/// each item's key once, in order; an equal key replaces the best for
/// `max`, keeps it for `min`. A loser drops key first, then item; the
/// iterator drops before the best's key.
fn by_key<T, B: Ord, I: Iterator<Item = T>, F: FnMut(&T) -> B>(iter: I, f: F, max: bool) -> Option<T> {
    let mut it = iter;
    let mut f = f;
    let best = match it.next() {
        Some(x) => x,
        None => return None,
    };
    let bk = f(&best);
    // core's reduce: the first by `next`, the rest by fold
    let (_, best) = it.fold((bk, best), |m: (B, T), x: T| {
        let k = f(&x);
        if (Ord::cmp(&m.0, &k) == Ordering::Greater) != max { (k, x) } else { m }
    });
    Some(best)
}

// ---- try_fold's Try ----

/// What `try_fold`'s closure may return: core's Try, for Option and
/// Result. `__rsc_branch` is Ok(value) to go on, Err(self) to stop.
#[doc(hidden)]
pub trait RscTry<B>: Sized {
    fn __rsc_branch(self) -> Result<B, Self>;
    fn __rsc_output(b: B) -> Self;
}

impl<B> RscTry<B> for Option<B> {
    fn __rsc_branch(self) -> Result<B, Option<B>> {
        match self {
            Some(b) => Result::Ok(b),
            None => Result::Err(None),
        }
    }
    fn __rsc_output(b: B) -> Option<B> {
        Some(b)
    }
}

impl<B, E> RscTry<B> for Result<B, E> {
    fn __rsc_branch(self) -> Result<B, Result<B, E>> {
        match self {
            Result::Ok(b) => Result::Ok(b),
            Result::Err(e) => Result::Err(Result::Err(e)),
        }
    }
    fn __rsc_output(b: B) -> Result<B, E> {
        Result::Ok(b)
    }
}

/// core's `ControlFlow::into_try`, with Err as Break.
fn into_try<B, R: RscTry<B>>(c: Result<B, R>) -> R {
    match c {
        Result::Ok(b) => R::__rsc_output(b),
        Result::Err(r) => r,
    }
}

/// core 1.97's advance_by for a Sized iterator: a try_fold counting down.
fn advance_by_try_fold<I: Iterator>(it: &mut I, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let r: Option<usize> = it.try_fold(n, |k: usize, _: I::Item| if k == 1 { None } else { Some(k - 1) });
    match r {
        Some(k) => k,
        None => 0,
    }
}

/// core's fold by try_fold (NeverShortCircuit): Take's, TakeWhile's and
/// `&mut I`'s.
fn ok_fold<B, I: Iterator, G: FnMut(B, I::Item) -> B>(it: &mut I, init: B, g: G) -> B {
    let mut g = g;
    let r: Result<B, ()> = it.try_fold(init, |acc: B, x: I::Item| Result::Ok(g(acc, x)));
    match r {
        Result::Ok(b) => b,
        Result::Err(_) => panic!(),
    }
}

/// core's rfold by try_rfold (NeverShortCircuit): Skip's and `&mut I`'s.
fn ok_rfold<B, I: DoubleEndedIterator, G: FnMut(B, I::Item) -> B>(it: &mut I, init: B, g: G) -> B {
    let mut g = g;
    let r: Result<B, ()> = it.try_rfold(init, |acc: B, x: I::Item| Result::Ok(g(acc, x)));
    match r {
        Result::Ok(b) => b,
        Result::Err(_) => panic!(),
    }
}

// ---- Sum and Product ----

/// `iter.sum()`'s target. The ints add with overflow checks (a panic in
/// std-lite; rustc's is in core); the floats start from -0.0, as core's.
pub trait Sum<A = Self>: Sized {
    fn sum<I: Iterator<Item = A>>(iter: I) -> Self;
}

pub trait Product<A = Self>: Sized {
    fn product<I: Iterator<Item = A>>(iter: I) -> Self;
}

/// The fold every Sum impl forwards to (`Add::add`: overflow-checked
/// for the ints, as `+`).
fn sum_of<T: Add<Output = T>, I: Iterator<Item = T>>(iter: I, zero: T) -> T {
    iter.fold(zero, |s: T, x: T| Add::add(s, x))
}

fn product_of<T: Mul<Output = T>, I: Iterator<Item = T>>(iter: I, one: T) -> T {
    iter.fold(one, |p: T, x: T| Mul::mul(p, x))
}

// Each type's Sum and Product, by value and by reference, forward to
// those (a reference's items copied).

impl Sum for i8 { fn sum<I: Iterator<Item = i8>>(iter: I) -> i8 { sum_of(iter, 0) } }
impl<'a> Sum<&'a i8> for i8 { fn sum<I: Iterator<Item = &'a i8>>(iter: I) -> i8 { sum_of(Copied { it: iter }, 0) } }
impl Product for i8 { fn product<I: Iterator<Item = i8>>(iter: I) -> i8 { product_of(iter, 1) } }
impl<'a> Product<&'a i8> for i8 { fn product<I: Iterator<Item = &'a i8>>(iter: I) -> i8 { product_of(Copied { it: iter }, 1) } }
impl Sum for i16 { fn sum<I: Iterator<Item = i16>>(iter: I) -> i16 { sum_of(iter, 0) } }
impl<'a> Sum<&'a i16> for i16 { fn sum<I: Iterator<Item = &'a i16>>(iter: I) -> i16 { sum_of(Copied { it: iter }, 0) } }
impl Product for i16 { fn product<I: Iterator<Item = i16>>(iter: I) -> i16 { product_of(iter, 1) } }
impl<'a> Product<&'a i16> for i16 { fn product<I: Iterator<Item = &'a i16>>(iter: I) -> i16 { product_of(Copied { it: iter }, 1) } }
impl Sum for i32 { fn sum<I: Iterator<Item = i32>>(iter: I) -> i32 { sum_of(iter, 0) } }
impl<'a> Sum<&'a i32> for i32 { fn sum<I: Iterator<Item = &'a i32>>(iter: I) -> i32 { sum_of(Copied { it: iter }, 0) } }
impl Product for i32 { fn product<I: Iterator<Item = i32>>(iter: I) -> i32 { product_of(iter, 1) } }
impl<'a> Product<&'a i32> for i32 { fn product<I: Iterator<Item = &'a i32>>(iter: I) -> i32 { product_of(Copied { it: iter }, 1) } }
impl Sum for i64 { fn sum<I: Iterator<Item = i64>>(iter: I) -> i64 { sum_of(iter, 0) } }
impl<'a> Sum<&'a i64> for i64 { fn sum<I: Iterator<Item = &'a i64>>(iter: I) -> i64 { sum_of(Copied { it: iter }, 0) } }
impl Product for i64 { fn product<I: Iterator<Item = i64>>(iter: I) -> i64 { product_of(iter, 1) } }
impl<'a> Product<&'a i64> for i64 { fn product<I: Iterator<Item = &'a i64>>(iter: I) -> i64 { product_of(Copied { it: iter }, 1) } }
impl Sum for isize { fn sum<I: Iterator<Item = isize>>(iter: I) -> isize { sum_of(iter, 0) } }
impl<'a> Sum<&'a isize> for isize { fn sum<I: Iterator<Item = &'a isize>>(iter: I) -> isize { sum_of(Copied { it: iter }, 0) } }
impl Product for isize { fn product<I: Iterator<Item = isize>>(iter: I) -> isize { product_of(iter, 1) } }
impl<'a> Product<&'a isize> for isize { fn product<I: Iterator<Item = &'a isize>>(iter: I) -> isize { product_of(Copied { it: iter }, 1) } }
impl Sum for u8 { fn sum<I: Iterator<Item = u8>>(iter: I) -> u8 { sum_of(iter, 0) } }
impl<'a> Sum<&'a u8> for u8 { fn sum<I: Iterator<Item = &'a u8>>(iter: I) -> u8 { sum_of(Copied { it: iter }, 0) } }
impl Product for u8 { fn product<I: Iterator<Item = u8>>(iter: I) -> u8 { product_of(iter, 1) } }
impl<'a> Product<&'a u8> for u8 { fn product<I: Iterator<Item = &'a u8>>(iter: I) -> u8 { product_of(Copied { it: iter }, 1) } }
impl Sum for u16 { fn sum<I: Iterator<Item = u16>>(iter: I) -> u16 { sum_of(iter, 0) } }
impl<'a> Sum<&'a u16> for u16 { fn sum<I: Iterator<Item = &'a u16>>(iter: I) -> u16 { sum_of(Copied { it: iter }, 0) } }
impl Product for u16 { fn product<I: Iterator<Item = u16>>(iter: I) -> u16 { product_of(iter, 1) } }
impl<'a> Product<&'a u16> for u16 { fn product<I: Iterator<Item = &'a u16>>(iter: I) -> u16 { product_of(Copied { it: iter }, 1) } }
impl Sum for u32 { fn sum<I: Iterator<Item = u32>>(iter: I) -> u32 { sum_of(iter, 0) } }
impl<'a> Sum<&'a u32> for u32 { fn sum<I: Iterator<Item = &'a u32>>(iter: I) -> u32 { sum_of(Copied { it: iter }, 0) } }
impl Product for u32 { fn product<I: Iterator<Item = u32>>(iter: I) -> u32 { product_of(iter, 1) } }
impl<'a> Product<&'a u32> for u32 { fn product<I: Iterator<Item = &'a u32>>(iter: I) -> u32 { product_of(Copied { it: iter }, 1) } }
impl Sum for u64 { fn sum<I: Iterator<Item = u64>>(iter: I) -> u64 { sum_of(iter, 0) } }
impl<'a> Sum<&'a u64> for u64 { fn sum<I: Iterator<Item = &'a u64>>(iter: I) -> u64 { sum_of(Copied { it: iter }, 0) } }
impl Product for u64 { fn product<I: Iterator<Item = u64>>(iter: I) -> u64 { product_of(iter, 1) } }
impl<'a> Product<&'a u64> for u64 { fn product<I: Iterator<Item = &'a u64>>(iter: I) -> u64 { product_of(Copied { it: iter }, 1) } }
impl Sum for usize { fn sum<I: Iterator<Item = usize>>(iter: I) -> usize { sum_of(iter, 0) } }
impl<'a> Sum<&'a usize> for usize { fn sum<I: Iterator<Item = &'a usize>>(iter: I) -> usize { sum_of(Copied { it: iter }, 0) } }
impl Product for usize { fn product<I: Iterator<Item = usize>>(iter: I) -> usize { product_of(iter, 1) } }
impl<'a> Product<&'a usize> for usize { fn product<I: Iterator<Item = &'a usize>>(iter: I) -> usize { product_of(Copied { it: iter }, 1) } }
impl Sum for f32 { fn sum<I: Iterator<Item = f32>>(iter: I) -> f32 { sum_of(iter, -0.0) } }
impl<'a> Sum<&'a f32> for f32 { fn sum<I: Iterator<Item = &'a f32>>(iter: I) -> f32 { sum_of(Copied { it: iter }, -0.0) } }
impl Product for f32 { fn product<I: Iterator<Item = f32>>(iter: I) -> f32 { product_of(iter, 1.0) } }
impl<'a> Product<&'a f32> for f32 { fn product<I: Iterator<Item = &'a f32>>(iter: I) -> f32 { product_of(Copied { it: iter }, 1.0) } }
impl Sum for f64 { fn sum<I: Iterator<Item = f64>>(iter: I) -> f64 { sum_of(iter, -0.0) } }
impl<'a> Sum<&'a f64> for f64 { fn sum<I: Iterator<Item = &'a f64>>(iter: I) -> f64 { sum_of(Copied { it: iter }, -0.0) } }
impl Product for f64 { fn product<I: Iterator<Item = f64>>(iter: I) -> f64 { product_of(iter, 1.0) } }
impl<'a> Product<&'a f64> for f64 { fn product<I: Iterator<Item = &'a f64>>(iter: I) -> f64 { product_of(Copied { it: iter }, 1.0) } }

// ---- G43: once, repeat, empty ----

/// `iter::once(x)`: x, once (TrustedLen, DE and ExactSize, as core's).
pub fn once<T>(value: T) -> Once<T> {
    Once { inner: Option::Some(value) }
}

pub struct Once<T> {
    inner: Option<T>,
}

impl<T> Iterator for Once<T> {
    type Item = T;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<T> {
        self.inner.take()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

impl<T> DoubleEndedIterator for Once<T> {
    fn next_back(&mut self) -> Option<T> {
        self.inner.take()
    }
}

impl<T> ExactSizeIterator for Once<T> {}

/// `iter::repeat(x)`: clones of x, without end (TrustedLen with no upper
/// bound, as core's: so `repeat(x).take(n)` collects to exactly n).
pub fn repeat<T: Clone>(elt: T) -> Repeat<T> {
    Repeat { element: elt }
}

pub struct Repeat<A> {
    element: A,
}

impl<A: Clone> Iterator for Repeat<A> {
    type Item = A;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<A> {
        Some(self.element.clone())
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }
    /// core's: one clone, whatever n is.
    fn nth(&mut self, n: usize) -> Option<A> {
        let _ = n;
        Some(self.element.clone())
    }
}

impl<A: Clone> DoubleEndedIterator for Repeat<A> {
    fn next_back(&mut self) -> Option<A> {
        Some(self.element.clone())
    }
}

/// `iter::empty()`: nothing. (rsc has no PhantomData: an always-None
/// Option holds T.)
pub fn empty<T>() -> Empty<T> {
    Empty { _t: None }
}

pub struct Empty<T> {
    _t: Option<T>,
}

impl<T> Iterator for Empty<T> {
    type Item = T;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<T> {
        None
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(0))
    }
}

impl<T> DoubleEndedIterator for Empty<T> {
    fn next_back(&mut self) -> Option<T> {
        None
    }
}

impl<T> ExactSizeIterator for Empty<T> {}

// ---- Range and Step ----

/// `a..b`. rsc's `for` over a range expression is compiler-lowered (no
/// std calls); a range anywhere else is this struct.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Range<Idx> {
    pub start: Idx,
    pub end: Idx,
}

impl<Idx: PartialOrd> Range<Idx> {
    pub fn contains(&self, item: &Idx) -> bool {
        self.start <= *item && *item < self.end
    }

    pub fn is_empty(&self) -> bool {
        !(self.start < self.end)
    }
}

/// `start..end`, each as Debug.
impl<Idx: fmt::Debug> fmt::Debug for Range<Idx> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.start, f)?;
        f.write_str("..")?;
        fmt::Debug::fmt(&self.end, f)
    }
}

mod private {
    pub trait Sealed {}
    impl Sealed for i8 {}
    impl Sealed for i16 {}
    impl Sealed for i32 {}
    impl Sealed for i64 {}
    impl Sealed for isize {}
    impl Sealed for u8 {}
    impl Sealed for u16 {}
    impl Sealed for u32 {}
    impl Sealed for u64 {}
    impl Sealed for usize {}
}


/// The integer types a Range iterates (sealed). Each maps, in order, onto
/// a span of u64 (`bits`: signed ones offset by 2^63), where the steps are
/// counted and the ends compared.
pub trait Step: Clone + PartialOrd + Sized + private::Sealed {
    fn bits(&self) -> u64;
    fn from_bits(b: u64) -> Self;

    /// core's TrustedRandomAccess ranges: of the types no wider than usize.
    fn __rsc_tra() -> bool {
        size_of::<Self>() <= size_of::<usize>()
    }

    /// core's: the steps from `start` to `end`, `(usize::MAX, None)` when
    /// more than a usize.
    fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>) {
        if start.bits() < end.bits() {
            let d = end.bits() - start.bits();
            if d > usize::MAX as u64 { (usize::MAX, None) } else { (d as usize, Some(d as usize)) }
        } else {
            (0, Some(0))
        }
    }
}

impl Step for i8 {
    fn bits(&self) -> u64 {
        (*self as i64 as u64) ^ 0x8000_0000_0000_0000
    }
    fn from_bits(b: u64) -> i8 {
        (b ^ 0x8000_0000_0000_0000) as i64 as i8
    }
}

impl Step for i16 {
    fn bits(&self) -> u64 {
        (*self as i64 as u64) ^ 0x8000_0000_0000_0000
    }
    fn from_bits(b: u64) -> i16 {
        (b ^ 0x8000_0000_0000_0000) as i64 as i16
    }
}

impl Step for i32 {
    fn bits(&self) -> u64 {
        (*self as i64 as u64) ^ 0x8000_0000_0000_0000
    }
    fn from_bits(b: u64) -> i32 {
        (b ^ 0x8000_0000_0000_0000) as i64 as i32
    }
}

impl Step for i64 {
    fn bits(&self) -> u64 {
        (*self as i64 as u64) ^ 0x8000_0000_0000_0000
    }
    fn from_bits(b: u64) -> i64 {
        (b ^ 0x8000_0000_0000_0000) as i64 as i64
    }
}

impl Step for isize {
    fn bits(&self) -> u64 {
        (*self as i64 as u64) ^ 0x8000_0000_0000_0000
    }
    fn from_bits(b: u64) -> isize {
        (b ^ 0x8000_0000_0000_0000) as i64 as isize
    }
}

impl Step for u8 {
    fn bits(&self) -> u64 {
        *self as u64
    }
    fn from_bits(b: u64) -> u8 {
        b as u8
    }
}

impl Step for u16 {
    fn bits(&self) -> u64 {
        *self as u64
    }
    fn from_bits(b: u64) -> u16 {
        b as u16
    }
}

impl Step for u32 {
    fn bits(&self) -> u64 {
        *self as u64
    }
    fn from_bits(b: u64) -> u32 {
        b as u32
    }
}

impl Step for u64 {
    fn bits(&self) -> u64 {
        *self as u64
    }
    fn from_bits(b: u64) -> u64 {
        b as u64
    }
}

impl Step for usize {
    fn bits(&self) -> u64 {
        *self as u64
    }
    fn from_bits(b: u64) -> usize {
        b as usize
    }
}

/// Each new value is made from its bits, so no item is copied.
impl<A: Step> Iterator for Range<A> {
    type Item = A;
    fn __rsc_spec() -> u8 {
        if A::__rsc_tra() { 7 } else { 1 }
    }
    fn next(&mut self) -> Option<A> {
        let b = self.start.bits();
        if b < self.end.bits() {
            self.start = A::from_bits(b + 1);
            Some(A::from_bits(b))
        } else {
            None
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        A::steps_between(&self.start, &self.end)
    }
    fn nth(&mut self, n: usize) -> Option<A> {
        let b = self.start.bits();
        let e = self.end.bits();
        // core's: start + n, if it is below end
        if b < e && (n as u64) < e - b {
            let at = b + n as u64;
            self.start = A::from_bits(at + 1);
            return Some(A::from_bits(at));
        }
        self.start = A::from_bits(e);
        None
    }
    /// G106: count, last, min, max and advance_by are core's, in O(1).
    fn count(self) -> usize {
        match A::steps_between(&self.start, &self.end).1 {
            Some(n) => n,
            None => panic!("count overflowed usize"),
        }
    }
    fn last(self) -> Option<A> {
        let mut s = self;
        s.next_back()
    }
    fn min(self) -> Option<A>
    where
        A: Ord,
    {
        let mut s = self;
        s.next()
    }
    fn max(self) -> Option<A>
    where
        A: Ord,
    {
        let mut s = self;
        s.next_back()
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        let steps = A::steps_between(&self.start, &self.end);
        let available = match steps.1 {
            Some(k) => k,
            None => steps.0,
        };
        let taken = min_usize(available, n);
        self.start = A::from_bits(self.start.bits() + taken as u64);
        n - taken
    }
}

impl<A: Step> DoubleEndedIterator for Range<A> {
    fn next_back(&mut self) -> Option<A> {
        let e = self.end.bits();
        if self.start.bits() < e {
            self.end = A::from_bits(e - 1);
            Some(A::from_bits(e - 1))
        } else {
            None
        }
    }
    fn nth_back(&mut self, n: usize) -> Option<A> {
        let b = self.start.bits();
        let e = self.end.bits();
        // core's: end - n, if it is above start
        if b < e && (n as u64) < e - b {
            let at = e - n as u64 - 1;
            self.end = A::from_bits(at);
            return Some(A::from_bits(at));
        }
        self.end = A::from_bits(b);
        None
    }
    fn __rsc_advance_back_by(&mut self, n: usize) -> usize {
        let steps = A::steps_between(&self.start, &self.end);
        let available = match steps.1 {
            Some(k) => k,
            None => steps.0,
        };
        let taken = min_usize(available, n);
        self.end = A::from_bits(self.end.bits() - taken as u64);
        n - taken
    }
}

// G30: core's are one impl per type (not i64 or u64), but with several
// rsc doesn't fall back to i32 for `(0..3).len()`; until it does, one impl
// for every Step type (so Range<u64> and Range<i64> are ExactSize here).
impl<A: Step> ExactSizeIterator for Range<A> {}

/// `a..=b` (rsc builds one with `RangeInclusive::new`). `exhausted` as
/// core 1.97's: set by the item at `end`, after which the range is empty
/// and `contains` leaves `end` out.
#[derive(Clone, PartialEq, Eq)]
pub struct RangeInclusive<Idx> {
    pub(crate) start: Idx,
    pub(crate) end: Idx,
    pub(crate) exhausted: bool,
}

impl<Idx> RangeInclusive<Idx> {
    pub fn new(start: Idx, end: Idx) -> Self {
        RangeInclusive { start, end, exhausted: false }
    }

    pub fn start(&self) -> &Idx {
        &self.start
    }

    pub fn end(&self) -> &Idx {
        &self.end
    }

    pub fn into_inner(self) -> (Idx, Idx) {
        (self.start, self.end)
    }
}

impl<Idx: PartialOrd> RangeInclusive<Idx> {
    pub fn contains(&self, item: &Idx) -> bool {
        self.start <= *item && if self.exhausted { *item < self.end } else { *item <= self.end }
    }

    pub fn is_empty(&self) -> bool {
        self.exhausted || !(self.start <= self.end)
    }
}

/// `start..=end`, and ` (exhausted)` once it is, as core's.
impl<Idx: fmt::Debug> fmt::Debug for RangeInclusive<Idx> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.start, f)?;
        f.write_str("..=")?;
        fmt::Debug::fmt(&self.end, f)?;
        if self.exhausted {
            f.write_str(" (exhausted)")?;
        }
        fmt::Result::Ok(())
    }
}

/// TrustedLen (not TrustedRandomAccess), as core's.
impl<A: Step> Iterator for RangeInclusive<A> {
    type Item = A;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<A> {
        let (b, e) = (self.start.bits(), self.end.bits());
        if self.exhausted || b > e {
            return None;
        }
        if b < e {
            self.start = A::from_bits(b + 1);
        } else {
            self.exhausted = true;
        }
        Some(A::from_bits(b))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.exhausted || self.start.bits() > self.end.bits() {
            return (0, Some(0));
        }
        let (lo, hi) = A::steps_between(&self.start, &self.end);
        let hi = match hi {
            Some(h) if h < usize::MAX => Some(h + 1),
            _ => None,
        };
        (sat_add(lo, 1), hi)
    }
    fn nth(&mut self, n: usize) -> Option<A> {
        let (b, e) = (self.start.bits(), self.end.bits());
        if self.exhausted || b > e {
            return None;
        }
        // core's: start + n, below end or at it
        if (n as u64) < e - b {
            self.start = A::from_bits(b + n as u64 + 1);
            return Some(A::from_bits(b + n as u64));
        }
        self.start = A::from_bits(e);
        self.exhausted = true;
        if n as u64 == e - b { Some(A::from_bits(e)) } else { None }
    }
    /// G106: count, last, min and max are core's, in O(1).
    fn count(self) -> usize {
        if self.exhausted || self.start.bits() > self.end.bits() {
            return 0;
        }
        match A::steps_between(&self.start, &self.end).1 {
            Some(n) if n < usize::MAX => n + 1,
            _ => panic!("count overflowed usize"),
        }
    }
    fn last(self) -> Option<A> {
        let mut s = self;
        s.next_back()
    }
    fn min(self) -> Option<A>
    where
        A: Ord,
    {
        let mut s = self;
        s.next()
    }
    fn max(self) -> Option<A>
    where
        A: Ord,
    {
        let mut s = self;
        s.next_back()
    }
}

impl<A: Step> DoubleEndedIterator for RangeInclusive<A> {
    fn next_back(&mut self) -> Option<A> {
        let (b, e) = (self.start.bits(), self.end.bits());
        if self.exhausted || b > e {
            return None;
        }
        if b < e {
            self.end = A::from_bits(e - 1);
        } else {
            self.exhausted = true;
        }
        Some(A::from_bits(e))
    }
    fn nth_back(&mut self, n: usize) -> Option<A> {
        let (b, e) = (self.start.bits(), self.end.bits());
        if self.exhausted || b > e {
            return None;
        }
        if (n as u64) < e - b {
            self.end = A::from_bits(e - n as u64 - 1);
            return Some(A::from_bits(e - n as u64));
        }
        self.end = A::from_bits(b);
        self.exhausted = true;
        if n as u64 == e - b { Some(A::from_bits(b)) } else { None }
    }
}

// core's: the types whose every range has a usize length.
impl ExactSizeIterator for RangeInclusive<u8> {}
impl ExactSizeIterator for RangeInclusive<i8> {}
impl ExactSizeIterator for RangeInclusive<u16> {}
impl ExactSizeIterator for RangeInclusive<i16> {}

// ---- G63: RangeFrom, RangeTo, RangeFull, RangeToInclusive (S's ops
// loop names them in std::ops, and rsc builds `a..`, `..b`, `..` and
// `..=b` as them); G71: Bound and RangeBounds ----

/// `a..`. Its iterator is core's: each item is `Step::forward`'s, which
/// panics past the type's end (rustc's debug add check, at std-lite's
/// location).
#[derive(Clone, PartialEq, Eq)]
pub struct RangeFrom<Idx> {
    pub start: Idx,
}

/// `..b`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RangeTo<Idx> {
    pub end: Idx,
}

/// `..`.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct RangeFull;

/// `..=b`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RangeToInclusive<Idx> {
    pub end: Idx,
}

impl<Idx: PartialOrd> RangeFrom<Idx> {
    pub fn contains(&self, item: &Idx) -> bool {
        RangeBounds::contains(self, item)
    }
}

impl<Idx: PartialOrd> RangeTo<Idx> {
    pub fn contains(&self, item: &Idx) -> bool {
        RangeBounds::contains(self, item)
    }
}

impl<Idx: PartialOrd> RangeToInclusive<Idx> {
    pub fn contains(&self, item: &Idx) -> bool {
        RangeBounds::contains(self, item)
    }
}

/// `start..`, as Debug.
impl<Idx: fmt::Debug> fmt::Debug for RangeFrom<Idx> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.start, f)?;
        f.write_str("..")
    }
}

impl<Idx: fmt::Debug> fmt::Debug for RangeTo<Idx> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")?;
        fmt::Debug::fmt(&self.end, f)
    }
}

impl fmt::Debug for RangeFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}

impl<Idx: fmt::Debug> fmt::Debug for RangeToInclusive<Idx> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..=")?;
        fmt::Debug::fmt(&self.end, f)
    }
}

/// core's Step::forward: `n` steps on from `a`, panicking past the end
/// of the type.
fn step_forward<A: Step>(a: &A, n: usize) -> A {
    let b = a.bits();
    let n = n as u64;
    if n > !b || A::from_bits(b + n).bits() != b + n {
        panic!("attempt to add with overflow")
    }
    A::from_bits(b + n)
}

impl<A: Step> Iterator for RangeFrom<A> {
    type Item = A;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<A> {
        let n = step_forward(&self.start, 1);
        Some(super::mem::replace(&mut self.start, n))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }
    fn nth(&mut self, n: usize) -> Option<A> {
        let plus_n = step_forward(&self.start, n);
        self.start = step_forward(&plus_n, 1);
        Some(plus_n)
    }
}

/// An end of a range (`std::ops::Bound`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound<T> {
    Included(T),
    Excluded(T),
    Unbounded,
}

impl<T> Bound<T> {
    pub fn as_ref(&self) -> Bound<&T> {
        match self {
            Bound::Included(x) => Bound::Included(x),
            Bound::Excluded(x) => Bound::Excluded(x),
            Bound::Unbounded => Bound::Unbounded,
        }
    }

    pub fn as_mut(&mut self) -> Bound<&mut T> {
        match self {
            Bound::Included(x) => Bound::Included(x),
            Bound::Excluded(x) => Bound::Excluded(x),
            Bound::Unbounded => Bound::Unbounded,
        }
    }

    pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Bound<U> {
        match self {
            Bound::Included(x) => Bound::Included(f(x)),
            Bound::Excluded(x) => Bound::Excluded(f(x)),
            Bound::Unbounded => Bound::Unbounded,
        }
    }
}

impl<T: Clone> Bound<&T> {
    pub fn cloned(self) -> Bound<T> {
        match self {
            Bound::Included(x) => Bound::Included(x.clone()),
            Bound::Excluded(x) => Bound::Excluded(x.clone()),
            Bound::Unbounded => Bound::Unbounded,
        }
    }
}

/// What `Vec::drain` and the like take: a range's two ends. (core's
/// `contains` takes any `U` comparable with T; std-lite's takes a `&T`.)
pub trait RangeBounds<T> {
    fn start_bound(&self) -> Bound<&T>;
    fn end_bound(&self) -> Bound<&T>;

    /// core's: the start's comparison, then the end's.
    fn contains(&self, item: &T) -> bool
    where
        T: PartialOrd,
    {
        (match self.start_bound() {
            Bound::Included(start) => start <= item,
            Bound::Excluded(start) => start < item,
            Bound::Unbounded => true,
        }) && (match self.end_bound() {
            Bound::Included(end) => item <= end,
            Bound::Excluded(end) => item < end,
            Bound::Unbounded => true,
        })
    }
}

impl<T> RangeBounds<T> for RangeFull {
    fn start_bound(&self) -> Bound<&T> {
        Bound::Unbounded
    }
    fn end_bound(&self) -> Bound<&T> {
        Bound::Unbounded
    }
}

impl<T> RangeBounds<T> for RangeFrom<T> {
    fn start_bound(&self) -> Bound<&T> {
        Bound::Included(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Bound::Unbounded
    }
}

impl<T> RangeBounds<T> for RangeTo<T> {
    fn start_bound(&self) -> Bound<&T> {
        Bound::Unbounded
    }
    fn end_bound(&self) -> Bound<&T> {
        Bound::Excluded(&self.end)
    }
}

impl<T> RangeBounds<T> for Range<T> {
    fn start_bound(&self) -> Bound<&T> {
        Bound::Included(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Bound::Excluded(&self.end)
    }
}

/// core's: an exhausted range's end is excluded.
impl<T> RangeBounds<T> for RangeInclusive<T> {
    fn start_bound(&self) -> Bound<&T> {
        Bound::Included(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        if self.exhausted { Bound::Excluded(&self.end) } else { Bound::Included(&self.end) }
    }
}

impl<T> RangeBounds<T> for RangeToInclusive<T> {
    fn start_bound(&self) -> Bound<&T> {
        Bound::Unbounded
    }
    fn end_bound(&self) -> Bound<&T> {
        Bound::Included(&self.end)
    }
}

impl<T> RangeBounds<T> for (Bound<T>, Bound<T>) {
    fn start_bound(&self) -> Bound<&T> {
        self.0.as_ref()
    }
    fn end_bound(&self) -> Bound<&T> {
        self.1.as_ref()
    }
}

/// core's `slice::range` (`into_slice_range`): the exclusive range
/// `r` names in `..len`, with core's panics, at the caller's location.
#[track_caller]
pub(crate) fn slice_range<R: RangeBounds<usize>>(r: &R, len: usize) -> Range<usize> {
    let end = match r.end_bound() {
        Bound::Included(&e) => {
            if e >= len {
                slice_index_fail(0, e, len)
            }
            e + 1
        }
        Bound::Excluded(&e) => {
            if e > len {
                slice_index_fail(0, e, len)
            }
            e
        }
        Bound::Unbounded => len,
    };
    let start = match r.start_bound() {
        Bound::Excluded(&s) => {
            if s >= end {
                slice_index_fail(s, end, len)
            }
            s + 1
        }
        Bound::Included(&s) => {
            if s > end {
                slice_index_fail(s, end, len)
            }
            s
        }
        Bound::Unbounded => 0,
    };
    Range { start, end }
}

/// core's slice_index_fail: its message for the first check that fails.
#[track_caller]
fn slice_index_fail(start: usize, end: usize, len: usize) -> ! {
    if start > len {
        panic!("range start index {} out of range for slice of length {}", start, len)
    }
    if end > len {
        panic!("range end index {} out of range for slice of length {}", end, len)
    }
    if start > end {
        panic!("slice index starts at {} but ends at {}", start, end)
    }
    panic!("range end index {} out of range for slice of length {}", end, len)
}
