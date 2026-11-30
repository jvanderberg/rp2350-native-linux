//! `std::collections`: HashMap and HashSet (docs/rsc-m6-plan.md 3.3).
//!
//! HashMap is open addressing with linear probing over a power-of-two
//! table of `Option<(K, V)>`, hashed with std::hash's DefaultHasher
//! (FNV-1a). A removal shifts the entries after it back, so there are no
//! tombstones. The table sizes follow hashbrown's: 4 or 8 buckets, then
//! the next power of two of 8/7 of the items, full at 7/8 (3 of 4, 7 of
//! 8). There is no `capacity()`: rustc's depends on the target's SIMD
//! group width and its tombstones. Iteration order is the table's, not rustc's: a program whose
//! output depends on it differs (plan section 7).
//!
//! The paths are std's: `std::collections::hash_map::{Entry, Iter, ..}`
//! and `std::collections::hash_set::{Iter, IntoIter, Drain, Union, ..}`.

use super::borrow::Borrow;
use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::default::Default;
use super::fmt;
use super::hash::{hash_of, Hash};
use super::iter::{ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator};
use super::mem::replace;
use super::ops::{Drop, Index};
use super::option::Option::{self, None, Some};
use super::slice::{self, SliceExt};
use super::vec::{self, Vec};

pub use self::binary_heap::BinaryHeap;
pub use self::hash_set::HashSet;
pub use self::vec_deque::VecDeque;

pub mod hash_map {
    pub use super::super::hash::DefaultHasher;
    pub use super::{Drain, Entry, HashMap, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, OccupiedEntry, VacantEntry, Values, ValuesMut};
}

pub struct HashMap<K, V> {
    /// Empty (no allocation) or a power of two long.
    slots: Vec<Option<(K, V)>>,
    len: usize,
}

/// hashbrown's: the buckets for `cap` items.
fn capacity_to_buckets(cap: usize) -> usize {
    if cap < 8 {
        return if cap < 4 { 4 } else { 8 };
    }
    if cap > usize::MAX / 8 {
        panic!("capacity overflow");
    }
    let adjusted = cap * 8 / 7;
    let mut b = 1;
    while b < adjusted {
        b *= 2;
    }
    b
}

/// hashbrown's: the items `buckets` can hold.
fn buckets_to_capacity(buckets: usize) -> usize {
    if buckets == 0 {
        0
    } else if buckets <= 8 {
        buckets - 1
    } else {
        buckets / 8 * 7
    }
}

/// The home bucket of hash `h` (the halves folded: the board's usize is
/// 32 bits).
fn home(h: u64, mask: usize) -> usize {
    ((h ^ (h >> 32)) as usize) & mask
}

fn none_slots<K, V>(n: usize) -> Vec<Option<(K, V)>> {
    let mut v = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        v.push(None);
        i += 1;
    }
    v
}

impl<K, V> HashMap<K, V> {
    pub fn new() -> HashMap<K, V> {
        HashMap { slots: Vec::new(), len: 0 }
    }

    pub fn with_capacity(capacity: usize) -> HashMap<K, V> {
        if capacity == 0 {
            return HashMap::new();
        }
        HashMap { slots: none_slots(capacity_to_buckets(capacity)), len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Every entry dropped, in table order; the table is kept.
    pub fn clear(&mut self) {
        let mut i = 0;
        while i < self.slots.len() {
            self.slots[i] = None;
            i += 1;
        }
        self.len = 0;
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter { slots: SliceExt::iter(self.slots.as_slice()), left: self.len }
    }

    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        let left = self.len;
        IterMut { slots: SliceExt::iter_mut(self.slots.as_mut_slice()), left }
    }

    pub fn keys(&self) -> Keys<'_, K, V> {
        Keys { inner: self.iter() }
    }

    pub fn values(&self) -> Values<'_, K, V> {
        Values { inner: self.iter() }
    }

    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        ValuesMut { inner: self.iter_mut() }
    }

    pub fn into_keys(self) -> IntoKeys<K, V> {
        IntoKeys { inner: IntoIterator::into_iter(self) }
    }

    pub fn into_values(self) -> IntoValues<K, V> {
        IntoValues { inner: IntoIterator::into_iter(self) }
    }

    /// G78: every entry out, in table order. The map is empty from here
    /// on; the Drain drops what it didn't yield and gives the table back
    /// (hashbrown's RawDrain: a forgotten Drain leaves the map empty
    /// without one).
    pub fn drain(&mut self) -> Drain<'_, K, V> {
        let slots = replace(&mut self.slots, Vec::new());
        let left = replace(&mut self.len, 0);
        Drain { map: self, slots, i: 0, left }
    }
}

impl<K: Eq + Hash, V> HashMap<K, V> {
    /// The bucket of the entry whose key is `k`.
    fn find<Q: ?Sized + Hash + Eq>(&self, k: &Q) -> Option<usize>
    where
        K: Borrow<Q>,
    {
        let n = self.slots.len();
        if self.len == 0 {
            return None;
        }
        let mask = n - 1;
        let mut i = home(hash_of(k), mask);
        loop {
            match &self.slots[i] {
                None => return None,
                Some(e) => {
                    if *e.0.borrow() == *k {
                        return Some(i);
                    }
                }
            }
            i = (i + 1) & mask;
        }
    }

    /// The empty bucket where an entry hashed `h` goes (the table has one).
    fn free_slot(&self, h: u64) -> usize {
        let mask = self.slots.len() - 1;
        let mut i = home(h, mask);
        while self.slots[i].is_some() {
            i = (i + 1) & mask;
        }
        i
    }

    /// A table of `buckets`, every entry moved to it (in the old table's
    /// order).
    fn resize(&mut self, buckets: usize) {
        let old = replace(&mut self.slots, none_slots(buckets));
        // (the type written out: G2)
        let mut it: vec::IntoIter<Option<(K, V)>> = old.into_iter();
        while let Some(slot) = it.next() {
            if let Some(e) = slot {
                let i = self.free_slot(hash_of(&e.0));
                self.slots[i] = Some(e);
            }
        }
    }

    /// Room for `additional` more items without growing (hashbrown's
    /// sizes: at least one more than the table holds now).
    pub fn reserve(&mut self, additional: usize) {
        let cap = buckets_to_capacity(self.slots.len());
        if additional <= cap - self.len {
            return;
        }
        if additional > usize::MAX - self.len {
            panic!("capacity overflow");
        }
        let need = self.len + additional;
        let want = if need > cap + 1 { need } else { cap + 1 };
        self.resize(capacity_to_buckets(want));
    }

    /// The old value when `k` was there (the old key is kept, `k`
    /// dropped, as rustc's).
    pub fn insert(&mut self, k: K, v: V) -> Option<V> {
        match self.find(&k) {
            Some(i) => match &mut self.slots[i] {
                Some(e) => Some(replace(&mut e.1, v)),
                None => None,
            },
            None => {
                self.reserve(1);
                let i = self.free_slot(hash_of(&k));
                self.slots[i] = Some((k, v));
                self.len += 1;
                None
            }
        }
    }

    pub fn get<Q: ?Sized + Hash + Eq>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        match self.find(k) {
            Some(i) => match &self.slots[i] {
                Some(e) => Some(&e.1),
                None => None,
            },
            None => None,
        }
    }

    pub fn get_key_value<Q: ?Sized + Hash + Eq>(&self, k: &Q) -> Option<(&K, &V)>
    where
        K: Borrow<Q>,
    {
        match self.find(k) {
            Some(i) => match &self.slots[i] {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            },
            None => None,
        }
    }

    pub fn get_mut<Q: ?Sized + Hash + Eq>(&mut self, k: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        match self.find(k) {
            Some(i) => match &mut self.slots[i] {
                Some(e) => Some(&mut e.1),
                None => None,
            },
            None => None,
        }
    }

    pub fn contains_key<Q: ?Sized + Hash + Eq>(&self, k: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.find(k).is_some()
    }

    pub fn remove<Q: ?Sized + Hash + Eq>(&mut self, k: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        match self.remove_entry(k) {
            Some(e) => Some(e.1),
            None => None,
        }
    }

    pub fn remove_entry<Q: ?Sized + Hash + Eq>(&mut self, k: &Q) -> Option<(K, V)>
    where
        K: Borrow<Q>,
    {
        match self.find(k) {
            Some(i) => Some(self.take_at(i)),
            None => None,
        }
    }

    /// The entry at bucket `i` (full), out; the ones after it in its
    /// probe run shift back to close the gap.
    fn take_at(&mut self, i: usize) -> (K, V) {
        let e = match self.slots[i].take() {
            Some(e) => e,
            None => unreachable!(),
        };
        self.len -= 1;
        let mask = self.slots.len() - 1;
        let mut gap = i;
        let mut j = i;
        loop {
            j = (j + 1) & mask;
            let h = match &self.slots[j] {
                None => break,
                Some(f) => home(hash_of(&f.0), mask),
            };
            // the entry at j may move to the gap unless its home is
            // cyclically in (gap, j]
            let stays = if gap <= j { gap < h && h <= j } else { gap < h || h <= j };
            if !stays {
                let f = self.slots[j].take();
                self.slots[gap] = f;
                gap = j;
            }
        }
        e
    }

    /// G78: `f` on each entry in table order; one it rejects is dropped
    /// as `f` returns (hashbrown's order). The holes left are closed once
    /// at the end by moving the entries to a table of the same size.
    pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
        let mut removed = false;
        let mut i = 0;
        while i < self.slots.len() {
            let keep = match &mut self.slots[i] {
                Some(e) => f(&e.0, &mut e.1),
                None => true,
            };
            if !keep {
                self.slots[i] = None;
                self.len -= 1;
                removed = true;
            }
            i += 1;
        }
        if removed {
            let n = self.slots.len();
            self.resize(n);
        }
    }

    /// As hashbrown's: room for one more is made here when `key` isn't
    /// there, before the entry is used.
    pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
        match self.find(&key) {
            Some(idx) => Entry::Occupied(OccupiedEntry { map: self, idx }),
            None => {
                self.reserve(1);
                let idx = self.free_slot(hash_of(&key));
                Entry::Vacant(VacantEntry { map: self, idx, key })
            }
        }
    }
}

/// `map[&k]`: panics at the caller's index when `k` isn't there (rustc's
/// message; #[track_caller] as std's).
impl<K: Eq + Hash + Borrow<Q>, Q: ?Sized + Eq + Hash, V> Index<&Q> for HashMap<K, V> {
    type Output = V;
    #[track_caller]
    fn index(&self, key: &Q) -> &V {
        match self.get(key) {
            Some(v) => v,
            None => panic!("no entry found for key"),
        }
    }
}

impl<K, V> Default for HashMap<K, V> {
    fn default() -> HashMap<K, V> {
        HashMap::new()
    }
}

/// The same table, each entry cloned in table order.
impl<K: Clone, V: Clone> Clone for HashMap<K, V> {
    fn clone(&self) -> HashMap<K, V> {
        let n = self.slots.len();
        let mut slots = Vec::with_capacity(n);
        let mut i = 0;
        while i < n {
            slots.push(match &self.slots[i] {
                Some(e) => Some((e.0.clone(), e.1.clone())),
                None => None,
            });
            i += 1;
        }
        HashMap { slots, len: self.len }
    }
}

/// The same keys, each with an equal value.
impl<K: Eq + Hash, V: PartialEq> PartialEq for HashMap<K, V> {
    fn eq(&self, other: &HashMap<K, V>) -> bool {
        if self.len != other.len {
            return false;
        }
        let mut it = self.iter();
        while let Some((k, v)) = it.next() {
            match other.get(k) {
                Some(w) => {
                    if !(*v == *w) {
                        return false;
                    }
                }
                None => return false,
            }
        }
        true
    }
}

impl<K: Eq + Hash, V: Eq> Eq for HashMap<K, V> {}

/// `{k: v, k: v}` (rustc's debug_map, without `{:#?}`'s layout).
impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for HashMap<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        let mut first = true;
        let mut it = self.iter();
        while let Some((k, v)) = it.next() {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            write!(f, "{:?}: {:?}", k, v)?;
        }
        f.write_str("}")
    }
}

/// Each `(k, v)` inserted in turn (a later value for a key replaces an
/// earlier one); room for size_hint's lower bound first (hashbrown's
/// halves it when the map isn't empty).
impl<K: Eq + Hash, V> Extend<(K, V)> for HashMap<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
        let it = iter.into_iter();
        self.extend_reserve(it.size_hint().0);
        it.for_each(|kv: (K, V)| {
            self.insert(kv.0, kv.1);
        });
    }
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(if self.is_empty() { additional } else { (additional + 1) / 2 });
    }
}

impl<K: Eq + Hash, V> FromIterator<(K, V)> for HashMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> HashMap<K, V> {
        let mut m = HashMap::new();
        m.extend(iter);
        m
    }
}

// ---- the entry API ----

pub enum Entry<'a, K, V> {
    Occupied(OccupiedEntry<'a, K, V>),
    Vacant(VacantEntry<'a, K, V>),
}

/// The map and the bucket of the entry. (The key `entry` was given is
/// dropped there, as rustc's.)
pub struct OccupiedEntry<'a, K, V> {
    map: &'a mut HashMap<K, V>,
    idx: usize,
}

/// The map, with room made, the empty bucket `key` goes in.
pub struct VacantEntry<'a, K, V> {
    map: &'a mut HashMap<K, V>,
    idx: usize,
    key: K,
}

impl<'a, K: Eq + Hash, V> Entry<'a, K, V> {
    pub fn or_insert(self, default: V) -> &'a mut V {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(default),
        }
    }

    /// `default` called only for a vacant entry.
    pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(default()),
        }
    }

    /// `f` on an occupied entry's value.
    pub fn and_modify<F: FnOnce(&mut V)>(self, f: F) -> Entry<'a, K, V> {
        match self {
            Entry::Occupied(mut e) => {
                f(e.get_mut());
                Entry::Occupied(e)
            }
            Entry::Vacant(e) => Entry::Vacant(e),
        }
    }

    pub fn key(&self) -> &K {
        match self {
            Entry::Occupied(e) => e.key(),
            Entry::Vacant(e) => &e.key,
        }
    }
}

impl<'a, K: Eq + Hash, V: Default> Entry<'a, K, V> {
    pub fn or_default(self) -> &'a mut V {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(V::default()),
        }
    }
}

impl<'a, K: Eq + Hash, V> OccupiedEntry<'a, K, V> {
    /// The key in the map.
    pub fn key(&self) -> &K {
        match &self.map.slots[self.idx] {
            Some(e) => &e.0,
            None => unreachable!(),
        }
    }

    pub fn get(&self) -> &V {
        match &self.map.slots[self.idx] {
            Some(e) => &e.1,
            None => unreachable!(),
        }
    }

    pub fn get_mut(&mut self) -> &mut V {
        match &mut self.map.slots[self.idx] {
            Some(e) => &mut e.1,
            None => unreachable!(),
        }
    }

    pub fn into_mut(self) -> &'a mut V {
        let idx = self.idx;
        let map = self.map;
        match &mut map.slots[idx] {
            Some(e) => &mut e.1,
            None => unreachable!(),
        }
    }

    /// The old value.
    pub fn insert(&mut self, value: V) -> V {
        replace(self.get_mut(), value)
    }

    pub fn remove(self) -> V {
        self.remove_entry().1
    }

    pub fn remove_entry(self) -> (K, V) {
        self.map.take_at(self.idx)
    }
}

impl<'a, K: Eq + Hash, V> VacantEntry<'a, K, V> {
    pub fn key(&self) -> &K {
        &self.key
    }

    pub fn into_key(self) -> K {
        self.key
    }

    pub fn insert(self, value: V) -> &'a mut V {
        let idx = self.idx;
        let map = self.map;
        map.slots[idx] = Some((self.key, value));
        map.len += 1;
        match &mut map.slots[idx] {
            Some(e) => &mut e.1,
            None => unreachable!(),
        }
    }
}

// ---- the iterators ----

/// `(&K, &V)` in table order.
pub struct Iter<'a, K, V> {
    slots: slice::Iter<'a, Option<(K, V)>>,
    left: usize,
}

impl<'a, K, V> Clone for Iter<'a, K, V> {
    fn clone(&self) -> Iter<'a, K, V> {
        Iter { slots: self.slots.clone(), left: self.left }
    }
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<(&'a K, &'a V)> {
        loop {
            match self.slots.next() {
                Some(slot) => {
                    if let Some(e) = slot {
                        self.left -= 1;
                        return Some((&e.0, &e.1));
                    }
                }
                None => return None,
            }
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<'a, K, V> ExactSizeIterator for Iter<'a, K, V> {}

/// `(&K, &mut V)` in table order.
pub struct IterMut<'a, K, V> {
    slots: slice::IterMut<'a, Option<(K, V)>>,
    left: usize,
}

impl<'a, K, V> Iterator for IterMut<'a, K, V> {
    type Item = (&'a K, &'a mut V);
    fn next(&mut self) -> Option<(&'a K, &'a mut V)> {
        loop {
            match self.slots.next() {
                Some(slot) => {
                    if let Some(e) = slot {
                        self.left -= 1;
                        return Some((&e.0, &mut e.1));
                    }
                }
                None => return None,
            }
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<'a, K, V> ExactSizeIterator for IterMut<'a, K, V> {}

/// `(K, V)` in table order; the rest are dropped with it.
pub struct IntoIter<K, V> {
    slots: vec::IntoIter<Option<(K, V)>>,
    left: usize,
}

impl<K, V> Iterator for IntoIter<K, V> {
    type Item = (K, V);
    fn next(&mut self) -> Option<(K, V)> {
        loop {
            match self.slots.next() {
                Some(slot) => {
                    if let Some(e) = slot {
                        self.left -= 1;
                        return Some(e);
                    }
                }
                None => return None,
            }
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<K, V> ExactSizeIterator for IntoIter<K, V> {}

/// G78: `HashMap::drain`'s `(K, V)`, in table order.
pub struct Drain<'a, K, V> {
    map: &'a mut HashMap<K, V>,
    /// The map's table, emptied as it's yielded.
    slots: Vec<Option<(K, V)>>,
    i: usize,
    left: usize,
}

impl<'a, K, V> Iterator for Drain<'a, K, V> {
    type Item = (K, V);
    fn next(&mut self) -> Option<(K, V)> {
        while self.i < self.slots.len() {
            let slot = self.slots[self.i].take();
            self.i += 1;
            if let Some(e) = slot {
                self.left -= 1;
                return Some(e);
            }
        }
        None
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<'a, K, V> ExactSizeIterator for Drain<'a, K, V> {}

/// The rest dropped in table order, then the empty table back in the map.
impl<'a, K, V> Drop for Drain<'a, K, V> {
    fn drop(&mut self) {
        while self.i < self.slots.len() {
            self.slots[self.i] = None;
            self.i += 1;
        }
        self.map.slots = replace(&mut self.slots, Vec::new());
    }
}

pub struct Keys<'a, K, V> {
    inner: Iter<'a, K, V>,
}

impl<'a, K, V> Clone for Keys<'a, K, V> {
    fn clone(&self) -> Keys<'a, K, V> {
        Keys { inner: self.inner.clone() }
    }
}

impl<'a, K, V> Iterator for Keys<'a, K, V> {
    type Item = &'a K;
    fn next(&mut self) -> Option<&'a K> {
        match self.inner.next() {
            Some(e) => Some(e.0),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'a, K, V> ExactSizeIterator for Keys<'a, K, V> {}

pub struct Values<'a, K, V> {
    inner: Iter<'a, K, V>,
}

impl<'a, K, V> Clone for Values<'a, K, V> {
    fn clone(&self) -> Values<'a, K, V> {
        Values { inner: self.inner.clone() }
    }
}

impl<'a, K, V> Iterator for Values<'a, K, V> {
    type Item = &'a V;
    fn next(&mut self) -> Option<&'a V> {
        match self.inner.next() {
            Some(e) => Some(e.1),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'a, K, V> ExactSizeIterator for Values<'a, K, V> {}

pub struct ValuesMut<'a, K, V> {
    inner: IterMut<'a, K, V>,
}

impl<'a, K, V> Iterator for ValuesMut<'a, K, V> {
    type Item = &'a mut V;
    fn next(&mut self) -> Option<&'a mut V> {
        match self.inner.next() {
            Some(e) => Some(e.1),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'a, K, V> ExactSizeIterator for ValuesMut<'a, K, V> {}

pub struct IntoKeys<K, V> {
    inner: IntoIter<K, V>,
}

impl<K, V> Iterator for IntoKeys<K, V> {
    type Item = K;
    fn next(&mut self) -> Option<K> {
        match self.inner.next() {
            Some(e) => Some(e.0),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<K, V> ExactSizeIterator for IntoKeys<K, V> {}

pub struct IntoValues<K, V> {
    inner: IntoIter<K, V>,
}

impl<K, V> Iterator for IntoValues<K, V> {
    type Item = V;
    fn next(&mut self) -> Option<V> {
        match self.inner.next() {
            Some(e) => Some(e.1),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<K, V> ExactSizeIterator for IntoValues<K, V> {}

impl<'a, K, V> IntoIterator for &'a HashMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;
    fn into_iter(self) -> Iter<'a, K, V> {
        self.iter()
    }
}

impl<'a, K, V> IntoIterator for &'a mut HashMap<K, V> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = IterMut<'a, K, V>;
    fn into_iter(self) -> IterMut<'a, K, V> {
        self.iter_mut()
    }
}

impl<K, V> IntoIterator for HashMap<K, V> {
    type Item = (K, V);
    type IntoIter = IntoIter<K, V>;
    fn into_iter(self) -> IntoIter<K, V> {
        let left = self.len;
        IntoIter { slots: IntoIterator::into_iter(self.slots), left }
    }
}

// ---- HashSet ----

pub mod hash_set {
    use super::super::borrow::Borrow;
    use super::super::clone::Clone;
    use super::super::cmp::{Eq, PartialEq};
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::hash::Hash;
    use super::super::iter::{ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator};
    use super::super::num::IntExt;
    use super::super::ops::{BitAnd, BitOr, BitXor, Sub};
    use super::super::option::Option::{self, None, Some};
    use super::HashMap;

    /// A `HashMap<T, ()>`.
    pub struct HashSet<T> {
        map: HashMap<T, ()>,
    }

    impl<T> HashSet<T> {
        pub fn new() -> HashSet<T> {
            HashSet { map: HashMap::new() }
        }

        pub fn with_capacity(capacity: usize) -> HashSet<T> {
            HashSet { map: HashMap::with_capacity(capacity) }
        }

        pub fn len(&self) -> usize {
            self.map.len()
        }

        pub fn is_empty(&self) -> bool {
            self.map.is_empty()
        }

        pub fn clear(&mut self) {
            self.map.clear()
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { inner: self.map.keys() }
        }

        /// G78: every element out (HashMap::drain's).
        pub fn drain(&mut self) -> Drain<'_, T> {
            Drain { inner: self.map.drain() }
        }
    }

    impl<T: Eq + Hash> HashSet<T> {
        pub fn reserve(&mut self, additional: usize) {
            self.map.reserve(additional)
        }

        /// false when it was there (the set keeps the old one, `value` is
        /// dropped).
        pub fn insert(&mut self, value: T) -> bool {
            if self.map.contains_key(&value) {
                return false;
            }
            self.map.insert(value, ());
            true
        }

        /// `value` in place of an equal one, which is returned.
        pub fn replace(&mut self, value: T) -> Option<T> {
            let old = self.map.remove_entry(&value);
            self.map.insert(value, ());
            match old {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn contains<Q: ?Sized + Hash + Eq>(&self, value: &Q) -> bool
        where
            T: Borrow<Q>,
        {
            self.map.contains_key(value)
        }

        pub fn get<Q: ?Sized + Hash + Eq>(&self, value: &Q) -> Option<&T>
        where
            T: Borrow<Q>,
        {
            match self.map.get_key_value(value) {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn remove<Q: ?Sized + Hash + Eq>(&mut self, value: &Q) -> bool
        where
            T: Borrow<Q>,
        {
            self.map.remove(value).is_some()
        }

        pub fn take<Q: ?Sized + Hash + Eq>(&mut self, value: &Q) -> Option<T>
        where
            T: Borrow<Q>,
        {
            match self.map.remove_entry(value) {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        /// Every element of `self` is in `other`.
        pub fn is_subset(&self, other: &HashSet<T>) -> bool {
            if self.len() > other.len() {
                return false;
            }
            let mut it = self.iter();
            while let Some(x) = it.next() {
                if !other.contains(x) {
                    return false;
                }
            }
            true
        }

        pub fn is_superset(&self, other: &HashSet<T>) -> bool {
            other.is_subset(self)
        }

        /// G78: std's: the elements of `self` not in `other`, in `self`'s
        /// order.
        pub fn difference<'a>(&'a self, other: &'a HashSet<T>) -> Difference<'a, T> {
            Difference { iter: self.iter(), other }
        }

        /// std's: `self.difference(other)`, then `other.difference(self)`.
        pub fn symmetric_difference<'a>(&'a self, other: &'a HashSet<T>) -> SymmetricDifference<'a, T> {
            SymmetricDifference { a: self.difference(other), b: other.difference(self) }
        }

        /// std's: the smaller set's elements (`self`'s when the sizes are
        /// equal) that the other has.
        pub fn intersection<'a>(&'a self, other: &'a HashSet<T>) -> Intersection<'a, T> {
            if self.len() <= other.len() {
                Intersection { iter: self.iter(), other }
            } else {
                Intersection { iter: other.iter(), other: self }
            }
        }

        /// std's: the larger set (`self` when the sizes are equal), then
        /// the other's elements it lacks.
        pub fn union<'a>(&'a self, other: &'a HashSet<T>) -> Union<'a, T> {
            if self.len() >= other.len() {
                Union { a: self.iter(), b: other.difference(self) }
            } else {
                Union { a: other.iter(), b: self.difference(other) }
            }
        }

        /// G78: HashMap::retain's.
        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
            self.map.retain(|k: &T, _v: &mut ()| f(k))
        }

        pub fn is_disjoint(&self, other: &HashSet<T>) -> bool {
            let (small, big) = if self.len() <= other.len() { (self, other) } else { (other, self) };
            let mut it = small.iter();
            while let Some(x) = it.next() {
                if big.contains(x) {
                    return false;
                }
            }
            true
        }
    }

    impl<T> Default for HashSet<T> {
        fn default() -> HashSet<T> {
            HashSet::new()
        }
    }

    impl<T: Clone> Clone for HashSet<T> {
        fn clone(&self) -> HashSet<T> {
            HashSet { map: self.map.clone() }
        }
    }

    impl<T: Eq + Hash> PartialEq for HashSet<T> {
        fn eq(&self, other: &HashSet<T>) -> bool {
            self.len() == other.len() && self.is_subset(other)
        }
    }

    impl<T: Eq + Hash> Eq for HashSet<T> {}

    /// `{a, b}` (rustc's debug_set, without `{:#?}`'s layout).
    impl<T: fmt::Debug> fmt::Debug for HashSet<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("{")?;
            let mut first = true;
            let mut it = self.iter();
            while let Some(x) = it.next() {
                if !first {
                    f.write_str(", ")?;
                }
                first = false;
                write!(f, "{:?}", x)?;
            }
            f.write_str("}")
        }
    }

    impl<T: Eq + Hash> Extend<T> for HashSet<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let it = iter.into_iter();
            self.extend_reserve(it.size_hint().0);
            it.for_each(|x: T| {
                self.insert(x);
            });
        }
        fn extend_reserve(&mut self, additional: usize) {
            self.map.extend_reserve(additional);
        }
    }

    impl<T: Eq + Hash> FromIterator<T> for HashSet<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> HashSet<T> {
            let mut s = HashSet::new();
            s.extend(iter);
            s
        }
    }

    pub struct Iter<'a, T> {
        inner: super::Keys<'a, T, ()>,
    }

    impl<'a, T> Clone for Iter<'a, T> {
        fn clone(&self) -> Iter<'a, T> {
            Iter { inner: self.inner.clone() }
        }
    }

    impl<'a, T> Iterator for Iter<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }

    impl<'a, T> ExactSizeIterator for Iter<'a, T> {}

    pub struct IntoIter<T> {
        inner: super::IntoKeys<T, ()>,
    }

    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }

    impl<T> ExactSizeIterator for IntoIter<T> {}

    /// G78: HashSet::drain's.
    pub struct Drain<'a, T> {
        inner: super::Drain<'a, T, ()>,
    }

    impl<'a, T> Iterator for Drain<'a, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.inner.next() {
                Some(e) => Some(e.0),
                None => None,
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }

    impl<'a, T> ExactSizeIterator for Drain<'a, T> {}

    /// G78: the set operations' iterators, as std's (Clone, and Debug as
    /// a list; size_hint's bounds std's).
    pub struct Difference<'a, T> {
        iter: Iter<'a, T>,
        other: &'a HashSet<T>,
    }

    impl<'a, T> Clone for Difference<'a, T> {
        fn clone(&self) -> Difference<'a, T> {
            Difference { iter: self.iter.clone(), other: self.other }
        }
    }

    impl<'a, T: Eq + Hash> Iterator for Difference<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            loop {
                match self.iter.next() {
                    Some(x) => {
                        if !self.other.contains(x) {
                            return Some(x);
                        }
                    }
                    None => return None,
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, self.iter.size_hint().1)
        }
    }

    impl<'a, T: fmt::Debug + Eq + Hash> fmt::Debug for Difference<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.clone();
            while let Some(x) = it.next() {
                l.entry(&x);
            }
            l.finish()
        }
    }

    pub struct Intersection<'a, T> {
        iter: Iter<'a, T>,
        other: &'a HashSet<T>,
    }

    impl<'a, T> Clone for Intersection<'a, T> {
        fn clone(&self) -> Intersection<'a, T> {
            Intersection { iter: self.iter.clone(), other: self.other }
        }
    }

    impl<'a, T: Eq + Hash> Iterator for Intersection<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            loop {
                match self.iter.next() {
                    Some(x) => {
                        if self.other.contains(x) {
                            return Some(x);
                        }
                    }
                    None => return None,
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, self.iter.size_hint().1)
        }
    }

    impl<'a, T: fmt::Debug + Eq + Hash> fmt::Debug for Intersection<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.clone();
            while let Some(x) = it.next() {
                l.entry(&x);
            }
            l.finish()
        }
    }

    pub struct SymmetricDifference<'a, T> {
        a: Difference<'a, T>,
        b: Difference<'a, T>,
    }

    impl<'a, T> Clone for SymmetricDifference<'a, T> {
        fn clone(&self) -> SymmetricDifference<'a, T> {
            SymmetricDifference { a: self.a.clone(), b: self.b.clone() }
        }
    }

    impl<'a, T: Eq + Hash> Iterator for SymmetricDifference<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match self.a.next() {
                Some(x) => Some(x),
                None => self.b.next(),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, add_upper(self.a.size_hint().1, self.b.size_hint().1))
        }
    }

    impl<'a, T: fmt::Debug + Eq + Hash> fmt::Debug for SymmetricDifference<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.clone();
            while let Some(x) = it.next() {
                l.entry(&x);
            }
            l.finish()
        }
    }

    pub struct Union<'a, T> {
        a: Iter<'a, T>,
        b: Difference<'a, T>,
    }

    impl<'a, T> Clone for Union<'a, T> {
        fn clone(&self) -> Union<'a, T> {
            Union { a: self.a.clone(), b: self.b.clone() }
        }
    }

    impl<'a, T: Eq + Hash> Iterator for Union<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match self.a.next() {
                Some(x) => Some(x),
                None => self.b.next(),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = self.a.size_hint().0;
            (n, add_upper(Some(n), self.b.size_hint().1))
        }
    }

    impl<'a, T: fmt::Debug + Eq + Hash> fmt::Debug for Union<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.clone();
            while let Some(x) = it.next() {
                l.entry(&x);
            }
            l.finish()
        }
    }

    /// Chain's upper bound: the sum, None on overflow.
    fn add_upper(a: Option<usize>, b: Option<usize>) -> Option<usize> {
        match (a, b) {
            (Some(x), Some(y)) => IntExt::checked_add(x, y),
            _ => None,
        }
    }

    /// G78: `&a | &b`, `&a & &b`, `&a ^ &b`, `&a - &b`: std's, the
    /// operations' elements cloned into a new set.
    impl<'a, 'b, T: Eq + Hash + Clone> BitOr<&'b HashSet<T>> for &'a HashSet<T> {
        type Output = HashSet<T>;
        fn bitor(self, rhs: &'b HashSet<T>) -> HashSet<T> {
            self.union(rhs).cloned().collect()
        }
    }

    impl<'a, 'b, T: Eq + Hash + Clone> BitAnd<&'b HashSet<T>> for &'a HashSet<T> {
        type Output = HashSet<T>;
        fn bitand(self, rhs: &'b HashSet<T>) -> HashSet<T> {
            self.intersection(rhs).cloned().collect()
        }
    }

    impl<'a, 'b, T: Eq + Hash + Clone> BitXor<&'b HashSet<T>> for &'a HashSet<T> {
        type Output = HashSet<T>;
        fn bitxor(self, rhs: &'b HashSet<T>) -> HashSet<T> {
            self.symmetric_difference(rhs).cloned().collect()
        }
    }

    impl<'a, 'b, T: Eq + Hash + Clone> Sub<&'b HashSet<T>> for &'a HashSet<T> {
        type Output = HashSet<T>;
        fn sub(self, rhs: &'b HashSet<T>) -> HashSet<T> {
            self.difference(rhs).cloned().collect()
        }
    }

    impl<'a, T> IntoIterator for &'a HashSet<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    impl<T> IntoIterator for HashSet<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { inner: self.map.into_keys() }
        }
    }
}

/// G36: `VecDeque<T>`, alloc's ring buffer: `head` is the first item's
/// slot, the items run on from it, wrapping at the capacity. The buffer
/// is a Vec kept at length 0 (so it only allocates and frees), grown as
/// alloc's `grow_one`, then laid out as alloc's `handle_capacity_increase`.
pub mod vec_deque {
    use super::super::convert::From;
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::intrinsics::{ptr_add, ptr_read, ptr_write};
    use super::super::iter::{DoubleEndedIterator, ExactSizeIterator, FromIterator, IntoIterator, Iterator};
    use super::super::ops::{Drop, Index, IndexMut};
    use super::super::option::Option::{self, None, Some};
    use super::super::cmp::PartialEq;
    use super::super::vec::Vec;

    pub struct VecDeque<T> {
        buf: Vec<T>,
        head: usize,
        len: usize,
    }

    /// Slot `head + i`, wrapped (`i` <= cap, `head` < cap).
    fn wrap(head: usize, i: usize, cap: usize) -> usize {
        if head >= cap - i { i - (cap - head) } else { head + i }
    }

    impl<T> VecDeque<T> {
        pub fn new() -> VecDeque<T> {
            VecDeque { buf: Vec::new(), head: 0, len: 0 }
        }

        pub fn with_capacity(capacity: usize) -> VecDeque<T> {
            VecDeque { buf: Vec::with_capacity(capacity), head: 0, len: 0 }
        }

        pub fn capacity(&self) -> usize {
            self.buf.cap
        }

        pub fn len(&self) -> usize {
            self.len
        }

        pub fn is_empty(&self) -> bool {
            self.len == 0
        }

        fn slot(&self, i: usize) -> *mut T {
            unsafe { ptr_add(self.buf.ptr, wrap(self.head, i, self.buf.cap)) }
        }

        /// alloc's grow: one more slot, amortized, then the wrapped part
        /// moved so the items stay in order.
        fn grow(&mut self) {
            let old = self.buf.cap;
            self.buf.reserve(old + 1);
            let new = self.buf.cap;
            if self.head <= old - self.len {
                return;
            }
            let head_len = old - self.head;
            let tail_len = self.len - head_len;
            let p = self.buf.ptr;
            unsafe {
                if head_len > tail_len && new - old >= tail_len {
                    // the wrapped tail after the old end
                    for k in 0..tail_len {
                        ptr_write(ptr_add(p, old + k), ptr_read(ptr_add(p, k) as *const T));
                    }
                } else {
                    // the head part to the new end (from its last item:
                    // the ranges may overlap)
                    let new_head = new - head_len;
                    let mut k = head_len;
                    while k > 0 {
                        k -= 1;
                        ptr_write(ptr_add(p, new_head + k), ptr_read(ptr_add(p, self.head + k) as *const T));
                    }
                    self.head = new_head;
                }
            }
        }

        pub fn push_back(&mut self, value: T) {
            if self.len == self.buf.cap {
                self.grow();
            }
            unsafe { ptr_write(self.slot(self.len), value) }
            self.len += 1;
        }

        pub fn push_front(&mut self, value: T) {
            if self.len == self.buf.cap {
                self.grow();
            }
            self.head = if self.head == 0 { self.buf.cap - 1 } else { self.head - 1 };
            self.len += 1;
            unsafe { ptr_write(self.slot(0), value) }
        }

        pub fn pop_front(&mut self) -> Option<T> {
            if self.len == 0 {
                return None;
            }
            let p = self.slot(0);
            self.head = wrap(self.head, 1, self.buf.cap);
            self.len -= 1;
            Some(unsafe { ptr_read(p as *const T) })
        }

        pub fn pop_back(&mut self) -> Option<T> {
            if self.len == 0 {
                return None;
            }
            self.len -= 1;
            Some(unsafe { ptr_read(self.slot(self.len) as *const T) })
        }

        pub fn get(&self, index: usize) -> Option<&T> {
            if index < self.len { Some(unsafe { &*self.slot(index) }) } else { None }
        }

        pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
            if index < self.len { Some(unsafe { &mut *self.slot(index) }) } else { None }
        }

        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            IterMut { ptr: self.buf.ptr, cap: self.buf.cap, head: self.head, i: 0, j: self.len, _life: None }
        }

        pub fn front(&self) -> Option<&T> {
            self.get(0)
        }

        pub fn back(&self) -> Option<&T> {
            if self.len == 0 { None } else { self.get(self.len - 1) }
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { ptr: self.buf.ptr, cap: self.buf.cap, head: self.head, i: 0, j: self.len, _life: None }
        }

        /// Each item dropped, front to back (alloc's order), and the head
        /// back at slot 0.
        pub fn clear(&mut self) {
            let n = self.len;
            self.len = 0;
            for i in 0..n {
                unsafe { ptr_read(self.slot(i) as *const T) };
            }
            self.head = 0;
        }
    }

    impl<T: PartialEq> VecDeque<T> {
        pub fn contains(&self, x: &T) -> bool {
            let mut it = self.iter();
            while let Some(e) = it.next() {
                if *e == *x {
                    return true;
                }
            }
            false
        }
    }

    impl<T> Drop for VecDeque<T> {
        fn drop(&mut self) {
            self.clear();
        }
    }

    impl<T> Default for VecDeque<T> {
        fn default() -> VecDeque<T> {
            VecDeque::new()
        }
    }

    impl<T> Index<usize> for VecDeque<T> {
        type Output = T;
        #[track_caller]
        fn index(&self, index: usize) -> &T {
            match self.get(index) {
                Some(x) => x,
                None => panic!("Out of bounds access"),
            }
        }
    }

    impl<T> IndexMut<usize> for VecDeque<T> {
        #[track_caller]
        fn index_mut(&mut self, index: usize) -> &mut T {
            match self.get_mut(index) {
                Some(x) => x,
                None => panic!("Out of bounds access"),
            }
        }
    }

    /// The Vec's buffer, its items from slot 0 (alloc's: no copy).
    impl<T> From<Vec<T>> for VecDeque<T> {
        fn from(v: Vec<T>) -> VecDeque<T> {
            let mut v = v;
            let len = v.len;
            v.len = 0;
            VecDeque { buf: v, head: 0, len }
        }
    }

    /// Through a Vec, as alloc's (so its capacity is Vec's).
    impl<T> FromIterator<T> for VecDeque<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> VecDeque<T> {
            VecDeque::from(Vec::from_iter(iter))
        }
    }

    /// `[a, b]`, as rustc's debug_list (without `{:#?}`'s layout).
    impl<T: fmt::Debug> fmt::Debug for VecDeque<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("[")?;
            let mut it = self.iter();
            let mut first = true;
            while let Some(x) = it.next() {
                if !first {
                    f.write_str(", ")?;
                }
                first = false;
                write!(f, "{:?}", x)?;
            }
            f.write_str("]")
        }
    }

    /// `VecDeque::iter`'s: logical positions `i..j` (TrustedLen and
    /// TrustedRandomAccess, as alloc's).
    pub struct Iter<'a, T> {
        ptr: *mut T,
        cap: usize,
        head: usize,
        i: usize,
        j: usize,
        _life: Option<&'a T>,
    }

    impl<'a, T> Iterator for Iter<'a, T> {
        type Item = &'a T;
        fn __rsc_spec() -> u8 {
            3
        }
        fn next(&mut self) -> Option<&'a T> {
            if self.i == self.j {
                return None;
            }
            let p = unsafe { ptr_add(self.ptr, wrap(self.head, self.i, self.cap)) };
            self.i += 1;
            Some(unsafe { &*p })
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.j - self.i, Some(self.j - self.i))
        }
    }

    impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
        fn next_back(&mut self) -> Option<&'a T> {
            if self.i == self.j {
                return None;
            }
            self.j -= 1;
            Some(unsafe { &*ptr_add(self.ptr, wrap(self.head, self.j, self.cap)) })
        }
    }

    impl<'a, T> ExactSizeIterator for Iter<'a, T> {}

    impl<'a, T> IntoIterator for &'a VecDeque<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    /// `VecDeque::iter_mut`'s: as Iter, each item handed out once.
    pub struct IterMut<'a, T> {
        ptr: *mut T,
        cap: usize,
        head: usize,
        i: usize,
        j: usize,
        _life: Option<&'a mut T>,
    }

    impl<'a, T> Iterator for IterMut<'a, T> {
        type Item = &'a mut T;
        fn __rsc_spec() -> u8 {
            3
        }
        fn next(&mut self) -> Option<&'a mut T> {
            if self.i == self.j {
                return None;
            }
            let p = unsafe { ptr_add(self.ptr, wrap(self.head, self.i, self.cap)) };
            self.i += 1;
            Some(unsafe { &mut *p })
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.j - self.i, Some(self.j - self.i))
        }
    }

    impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
        fn next_back(&mut self) -> Option<&'a mut T> {
            if self.i == self.j {
                return None;
            }
            self.j -= 1;
            Some(unsafe { &mut *ptr_add(self.ptr, wrap(self.head, self.j, self.cap)) })
        }
    }

    impl<'a, T> ExactSizeIterator for IterMut<'a, T> {}

    impl<'a, T> IntoIterator for &'a mut VecDeque<T> {
        type Item = &'a mut T;
        type IntoIter = IterMut<'a, T>;
        fn into_iter(self) -> IterMut<'a, T> {
            self.iter_mut()
        }
    }

    /// G111: `VecDeque<T>`'s by-value iterator (core's: the deque itself,
    /// popped from either end; what is left drops with it, as the deque
    /// does).
    pub struct IntoIter<T> {
        inner: VecDeque<T>,
    }

    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn __rsc_spec() -> u8 {
            1
        }
        fn next(&mut self) -> Option<T> {
            self.inner.pop_front()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = self.inner.len();
            (n, Some(n))
        }
        fn count(self) -> usize {
            self.inner.len()
        }
    }

    impl<T> DoubleEndedIterator for IntoIter<T> {
        fn next_back(&mut self) -> Option<T> {
            self.inner.pop_back()
        }
    }

    impl<T> ExactSizeIterator for IntoIter<T> {}

    /// `IntoIter([a, b])`, as core's.
    impl<T: fmt::Debug> fmt::Debug for IntoIter<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("IntoIter(")?;
            fmt::Debug::fmt(&self.inner, f)?;
            f.write_str(")")
        }
    }

    impl<T> IntoIterator for VecDeque<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { inner: self }
        }
    }
}

/// G79: `BinaryHeap<T>`, alloc's max-heap over a Vec: the same sift_up,
/// sift_down_range, sift_down_to_bottom, rebuild and rebuild_tail, so the
/// Vec's order (`iter`, `into_vec`, Debug) and the comparisons made are
/// alloc's. alloc moves a hole; here the moving element is swapped along,
/// which makes the same comparisons and leaves the same order.
pub mod binary_heap {
    use super::super::clone::Clone;
    use super::super::cmp::Ord;
    use super::super::convert::From;
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator, RangeFull};
    use super::super::mem::swap;
    use super::super::num::IntExt;
    use super::super::ops::{Deref, DerefMut, Drop};
    use super::super::option::Option::{self, None, Some};
    use super::super::slice::{self, SliceExt};
    use super::super::vec::{self, Vec};

    pub struct BinaryHeap<T> {
        data: Vec<T>,
    }

    impl<T> BinaryHeap<T> {
        pub fn new() -> BinaryHeap<T> {
            BinaryHeap { data: Vec::new() }
        }

        pub fn with_capacity(capacity: usize) -> BinaryHeap<T> {
            BinaryHeap { data: Vec::with_capacity(capacity) }
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { iter: SliceExt::iter(self.data.as_slice()) }
        }

        /// The greatest.
        pub fn peek(&self) -> Option<&T> {
            SliceExt::get(self.data.as_slice(), 0)
        }

        pub fn capacity(&self) -> usize {
            self.data.capacity()
        }

        pub fn reserve(&mut self, additional: usize) {
            self.data.reserve(additional)
        }

        pub fn reserve_exact(&mut self, additional: usize) {
            self.data.reserve_exact(additional)
        }

        /// The Vec in heap order.
        pub fn as_slice(&self) -> &[T] {
            self.data.as_slice()
        }

        pub fn into_vec(self) -> Vec<T> {
            self.data
        }

        pub fn len(&self) -> usize {
            self.data.len()
        }

        pub fn is_empty(&self) -> bool {
            self.data.len() == 0
        }

        /// Every element, in heap order (Vec::drain's).
        pub fn drain(&mut self) -> Drain<'_, T> {
            Drain { iter: self.data.drain(RangeFull) }
        }

        pub fn clear(&mut self) {
            self.drain();
        }
    }

    impl<T: Ord> BinaryHeap<T> {
        /// The greatest, for changing in place: the heap is sifted again
        /// when the PeekMut goes, if it was borrowed mutably.
        pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T>> {
            if self.is_empty() {
                None
            } else {
                Some(PeekMut { heap: self, changed: false })
            }
        }

        pub fn pop(&mut self) -> Option<T> {
            match self.data.pop() {
                Some(mut item) => {
                    if !self.is_empty() {
                        swap(&mut item, &mut self.data[0]);
                        self.sift_down_to_bottom(0);
                    }
                    Some(item)
                }
                None => None,
            }
        }

        pub fn push(&mut self, item: T) {
            let old_len = self.len();
            self.data.push(item);
            self.sift_up(0, old_len);
        }

        /// Ascending (alloc's: the greatest swapped to the end in turn).
        pub fn into_sorted_vec(mut self) -> Vec<T> {
            let mut end = self.len();
            while end > 1 {
                end -= 1;
                SliceExt::swap(self.data.as_mut_slice(), 0, end);
                self.sift_down_range(0, end);
            }
            self.into_vec()
        }

        /// `other`'s elements moved in (the larger heap's Vec kept).
        pub fn append(&mut self, other: &mut BinaryHeap<T>) {
            if self.len() < other.len() {
                swap(self, other);
            }
            let start = self.data.len();
            self.data.append(&mut other.data);
            self.rebuild_tail(start);
        }

        /// Vec::retain's, then the heap rebuilt from the first removal.
        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
            let mut rebuild_from = self.len();
            let mut i = 0;
            self.data.retain(|e: &T| {
                let keep = f(e);
                if !keep && i < rebuild_from {
                    rebuild_from = i;
                }
                i += 1;
                keep
            });
            self.rebuild_tail(rebuild_from);
        }

        fn sift_up(&mut self, start: usize, pos: usize) -> usize {
            let mut pos = pos;
            while pos > start {
                let parent = (pos - 1) / 2;
                if self.data[pos] <= self.data[parent] {
                    break;
                }
                SliceExt::swap(self.data.as_mut_slice(), pos, parent);
                pos = parent;
            }
            pos
        }

        fn sift_down_range(&mut self, pos: usize, end: usize) -> usize {
            let mut pos = pos;
            let mut child = 2 * pos + 1;
            while child <= end.saturating_sub(2) {
                if self.data[child] <= self.data[child + 1] {
                    child += 1;
                }
                if self.data[pos] >= self.data[child] {
                    return pos;
                }
                SliceExt::swap(self.data.as_mut_slice(), pos, child);
                pos = child;
                child = 2 * pos + 1;
            }
            if child == end - 1 && self.data[pos] < self.data[child] {
                SliceExt::swap(self.data.as_mut_slice(), pos, child);
                pos = child;
            }
            pos
        }

        fn sift_down(&mut self, pos: usize) -> usize {
            let len = self.len();
            self.sift_down_range(pos, len)
        }

        /// Down to a leaf by the greater child, no comparison with the
        /// element, then up.
        fn sift_down_to_bottom(&mut self, pos: usize) {
            let end = self.len();
            let start = pos;
            let mut pos = pos;
            let mut child = 2 * pos + 1;
            while child <= end.saturating_sub(2) {
                if self.data[child] <= self.data[child + 1] {
                    child += 1;
                }
                SliceExt::swap(self.data.as_mut_slice(), pos, child);
                pos = child;
                child = 2 * pos + 1;
            }
            if child == end - 1 {
                SliceExt::swap(self.data.as_mut_slice(), pos, child);
                pos = child;
            }
            self.sift_up(start, pos);
        }

        /// alloc's choice between rebuilding and sifting the tail up.
        fn rebuild_tail(&mut self, start: usize) {
            if start == self.len() {
                return;
            }
            let tail_len = self.len() - start;
            let better_to_rebuild = if start < tail_len {
                true
            } else if self.len() <= 2048 {
                // log2(start): start >= tail_len >= 1
                let log2 = IntExt::ilog2(start) as usize;
                2 * self.len() < tail_len * log2
            } else {
                2 * self.len() < tail_len * 11
            };
            if better_to_rebuild {
                self.rebuild();
            } else {
                let mut i = start;
                while i < self.len() {
                    self.sift_up(0, i);
                    i += 1;
                }
            }
        }

        fn rebuild(&mut self) {
            let mut n = self.len() / 2;
            while n > 0 {
                n -= 1;
                self.sift_down(n);
            }
        }
    }

    /// `peek_mut`'s: derefs to the greatest; sifted down on drop after a
    /// mutable borrow.
    pub struct PeekMut<'a, T: Ord> {
        heap: &'a mut BinaryHeap<T>,
        changed: bool,
    }

    impl<'a, T: Ord> PeekMut<'a, T> {
        /// Out of the heap (no sift for the change first: pop doesn't
        /// depend on it).
        pub fn pop(mut this: PeekMut<'a, T>) -> T {
            this.changed = false;
            match this.heap.pop() {
                Some(x) => x,
                None => unreachable!(),
            }
        }
    }

    impl<'a, T: Ord> Deref for PeekMut<'a, T> {
        type Target = T;
        fn deref(&self) -> &T {
            &self.heap.data[0]
        }
    }

    impl<'a, T: Ord> DerefMut for PeekMut<'a, T> {
        fn deref_mut(&mut self) -> &mut T {
            // alloc's only notes a change when the heap has more than one
            if self.heap.len() > 1 {
                self.changed = true;
            }
            &mut self.heap.data[0]
        }
    }

    impl<'a, T: Ord> Drop for PeekMut<'a, T> {
        fn drop(&mut self) {
            if self.changed {
                self.heap.sift_down(0);
            }
        }
    }

    impl<'a, T: Ord + fmt::Debug> fmt::Debug for PeekMut<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("PeekMut").field(&self.heap.data[0]).finish()
        }
    }

    impl<T: Clone> Clone for BinaryHeap<T> {
        fn clone(&self) -> BinaryHeap<T> {
            BinaryHeap { data: self.data.clone() }
        }
    }

    impl<T> Default for BinaryHeap<T> {
        fn default() -> BinaryHeap<T> {
            BinaryHeap::new()
        }
    }

    /// The Vec as a list, in heap order.
    impl<T: fmt::Debug> fmt::Debug for BinaryHeap<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.iter();
            while let Some(x) = it.next() {
                l.entry(x);
            }
            l.finish()
        }
    }

    /// The Vec, then rebuilt.
    impl<T: Ord> From<Vec<T>> for BinaryHeap<T> {
        fn from(vec: Vec<T>) -> BinaryHeap<T> {
            let mut heap = BinaryHeap { data: vec };
            heap.rebuild();
            heap
        }
    }

    impl<T> From<BinaryHeap<T>> for Vec<T> {
        fn from(heap: BinaryHeap<T>) -> Vec<T> {
            heap.data
        }
    }

    impl<T: Ord> FromIterator<T> for BinaryHeap<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> BinaryHeap<T> {
            let v: Vec<T> = FromIterator::from_iter(iter);
            BinaryHeap::from(v)
        }
    }

    /// Onto the Vec, then alloc's rebuild_tail.
    impl<T: Ord> Extend<T> for BinaryHeap<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let start = self.len();
            self.data.extend(iter);
            self.rebuild_tail(start);
        }
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
    }

    pub struct Iter<'a, T> {
        iter: slice::Iter<'a, T>,
    }

    impl<'a, T> Clone for Iter<'a, T> {
        fn clone(&self) -> Iter<'a, T> {
            Iter { iter: self.iter.clone() }
        }
    }

    impl<'a, T> Iterator for Iter<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            self.iter.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
        fn next_back(&mut self) -> Option<&'a T> {
            self.iter.next_back()
        }
    }

    impl<'a, T> ExactSizeIterator for Iter<'a, T> {}

    impl<'a, T: fmt::Debug> fmt::Debug for Iter<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Iter").field(&self.iter.as_slice()).finish()
        }
    }

    pub struct IntoIter<T> {
        iter: vec::IntoIter<T>,
    }

    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.iter.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<T> DoubleEndedIterator for IntoIter<T> {
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back()
        }
    }

    impl<T> ExactSizeIterator for IntoIter<T> {}

    impl<T: fmt::Debug> fmt::Debug for IntoIter<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.iter.as_slice()).finish()
        }
    }

    pub struct Drain<'a, T> {
        iter: vec::Drain<'a, T>,
    }

    impl<'a, T> Iterator for Drain<'a, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.iter.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<'a, T> DoubleEndedIterator for Drain<'a, T> {
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back()
        }
    }

    impl<'a, T> ExactSizeIterator for Drain<'a, T> {}

    impl<T> IntoIterator for BinaryHeap<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { iter: IntoIterator::into_iter(self.data) }
        }
    }

    impl<'a, T> IntoIterator for &'a BinaryHeap<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }
}
