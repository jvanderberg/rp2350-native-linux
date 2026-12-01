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
pub use self::btree_map::BTreeMap;
pub use self::btree_set::BTreeSet;
pub use self::hash_set::HashSet;
pub use self::linked_list::LinkedList;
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
        fn __rsc_spec() -> u32 {
            7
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
        fn __rsc_spec() -> u32 {
            7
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
        fn __rsc_spec() -> u32 {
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

/// G51: `BTreeMap<K, V>`, over a Vec of entries sorted by key (binary
/// search; an insert or removal moves the entries after it). What a
/// program sees is alloc's: the order, which key and value an operation
/// keeps, the drops' order, the range panics, size_hint. The comparisons
/// made are not (a B-tree's walk differs).
pub mod btree_map {
    use super::super::borrow::Borrow;
    use super::super::clone::Clone;
    use super::super::cmp::{Eq, Ord, Ordering, PartialEq};
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::hash::{Hash, Hasher};
    use super::super::iter::{Bound, DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator, RangeBounds};
    use super::super::mem::{replace, swap};
    use super::super::ops::Index;
    use super::super::option::Option::{self, None, Some};
    use super::super::slice::{self, SliceExt};
    use super::super::vec::{self, Vec};

    pub struct BTreeMap<K, V> {
        /// Sorted by key, no two equal.
        data: Vec<(K, V)>,
        /// alloc's tree has a root (made by the first insert or a bulk
        /// build, kept when emptied, gone after `clear`): only then does
        /// `range` check its bounds.
        rooted: bool,
    }

    /// Where `key` is (true) or would go (false).
    fn search<K: Borrow<Q>, V, Q: ?Sized + Ord>(data: &[(K, V)], key: &Q) -> (usize, bool) {
        let mut lo = 0;
        let mut hi = data.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match key.cmp(data[mid].0.borrow()) {
                Ordering::Less => hi = mid,
                Ordering::Equal => return (mid, true),
                Ordering::Greater => lo = mid + 1,
            }
        }
        (lo, false)
    }

    fn bound_value<T>(b: Bound<&T>) -> Option<&T> {
        match b {
            Bound::Included(x) => Some(x),
            Bound::Excluded(x) => Some(x),
            Bound::Unbounded => None,
        }
    }

    /// The entries `range` covers, as `lo..hi`, after alloc's checks
    /// (`set`: BTreeSet's messages; a map without a root isn't checked).
    pub(crate) fn range_span<K: Borrow<T>, V, T: Ord, R: RangeBounds<T>>(data: &[(K, V)], rooted: bool, range: &R, set: bool) -> (usize, usize) {
        range_span_of(data, rooted, range.start_bound(), range.end_bound(), set)
    }

    /// range_span's body, by bounds: one instance per (K, V, T), not one
    /// per range type as well (btree-mono).
    fn range_span_of<K: Borrow<T>, V, T: Ord>(data: &[(K, V)], rooted: bool, start: Bound<&T>, end: Bound<&T>, set: bool) -> (usize, usize) {
        if !rooted {
            return (0, 0);
        }
        if let (Bound::Excluded(s), Bound::Excluded(e)) = (start, end) {
            if s == e {
                if set {
                    panic!("range start and end are equal and excluded in BTreeSet")
                } else {
                    panic!("range start and end are equal and excluded in BTreeMap")
                }
            }
        }
        if let (Some(s), Some(e)) = (bound_value(start), bound_value(end)) {
            if s > e {
                if set {
                    panic!("range start is greater than range end in BTreeSet")
                } else {
                    panic!("range start is greater than range end in BTreeMap")
                }
            }
        }
        span_of(data, start, end)
    }

    /// The entries `range` covers, unchecked (extract_if's: none when
    /// the start is past the end).
    pub(crate) fn span<K: Borrow<T>, V, T: Ord, R: RangeBounds<T>>(data: &[(K, V)], range: &R) -> (usize, usize) {
        span_of(data, range.start_bound(), range.end_bound())
    }

    /// span's body, by bounds (one instance per (K, V, T)).
    fn span_of<K: Borrow<T>, V, T: Ord>(data: &[(K, V)], start: Bound<&T>, end: Bound<&T>) -> (usize, usize) {
        let lo = match start {
            Bound::Included(s) => below(data, s, false),
            Bound::Excluded(s) => below(data, s, true),
            Bound::Unbounded => 0,
        };
        let hi = match end {
            Bound::Included(e) => below(data, e, true),
            Bound::Excluded(e) => below(data, e, false),
            Bound::Unbounded => data.len(),
        };
        (lo, if hi < lo { lo } else { hi })
    }

    /// How many leading keys are `< b` (`<= b` with `or_eq`): the same
    /// `lt`/`le` calls as a closure per case, but one partition_point
    /// instance per (K, V, T) instead of four (btree-mono).
    fn below<K: Borrow<T>, V, T: ?Sized + Ord>(data: &[(K, V)], b: &T, or_eq: bool) -> usize {
        SliceExt::partition_point(data, |x: &(K, V)| if or_eq { x.0.borrow() <= b } else { x.0.borrow() < b })
    }

    impl<K, V> BTreeMap<K, V> {
        pub fn new() -> BTreeMap<K, V> {
            BTreeMap { data: Vec::new(), rooted: false }
        }

        /// Every entry dropped, in key order.
        pub fn clear(&mut self) {
            self.data.clear();
            self.rooted = false;
        }

        pub fn len(&self) -> usize {
            self.data.len()
        }

        pub fn is_empty(&self) -> bool {
            self.data.len() == 0
        }

        pub fn iter(&self) -> Iter<'_, K, V> {
            Iter { iter: SliceExt::iter(self.data.as_slice()) }
        }

        pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
            IterMut { iter: SliceExt::iter_mut(self.data.as_mut_slice()) }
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

        pub fn first_key_value(&self) -> Option<(&K, &V)> {
            match SliceExt::first(self.data.as_slice()) {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            }
        }

        pub fn last_key_value(&self) -> Option<(&K, &V)> {
            match SliceExt::last(self.data.as_slice()) {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            }
        }

        /// (Moves every other entry down: the sorted Vec's cost.)
        pub fn pop_first(&mut self) -> Option<(K, V)> {
            if self.data.len() == 0 {
                None
            } else {
                Some(self.data.remove(0))
            }
        }

        pub fn pop_last(&mut self) -> Option<(K, V)> {
            self.data.pop()
        }

        /// The sorted entries (for BTreeSet).
        pub(crate) fn entries(&self) -> &[(K, V)] {
            self.data.as_slice()
        }

        pub(crate) fn remove_at(&mut self, i: usize) -> (K, V) {
            self.data.remove(i)
        }

        /// `data` sorted by key, no two equal.
        /// (alloc's bulk build: rooted however few.)
        pub(crate) fn from_sorted_vec(data: Vec<(K, V)>) -> BTreeMap<K, V> {
            BTreeMap { data, rooted: true }
        }

        pub(crate) fn rooted(&self) -> bool {
            self.rooted
        }

        pub fn first_entry(&mut self) -> Option<OccupiedEntry<'_, K, V>> {
            if self.data.len() == 0 {
                None
            } else {
                Some(OccupiedEntry { map: self, idx: 0 })
            }
        }

        pub fn last_entry(&mut self) -> Option<OccupiedEntry<'_, K, V>> {
            let n = self.data.len();
            if n == 0 {
                None
            } else {
                Some(OccupiedEntry { map: self, idx: n - 1 })
            }
        }
    }

    impl<K: Ord, V> BTreeMap<K, V> {
        pub fn get<Q: ?Sized + Ord>(&self, key: &Q) -> Option<&V>
        where
            K: Borrow<Q>,
        {
            match search(self.data.as_slice(), key) {
                (i, true) => Some(&self.data[i].1),
                _ => None,
            }
        }

        pub fn get_key_value<Q: ?Sized + Ord>(&self, key: &Q) -> Option<(&K, &V)>
        where
            K: Borrow<Q>,
        {
            match search(self.data.as_slice(), key) {
                (i, true) => Some((&self.data[i].0, &self.data[i].1)),
                _ => None,
            }
        }

        pub fn get_mut<Q: ?Sized + Ord>(&mut self, key: &Q) -> Option<&mut V>
        where
            K: Borrow<Q>,
        {
            match search(self.data.as_slice(), key) {
                (i, true) => Some(&mut self.data[i].1),
                _ => None,
            }
        }

        pub fn contains_key<Q: ?Sized + Ord>(&self, key: &Q) -> bool
        where
            K: Borrow<Q>,
        {
            search(self.data.as_slice(), key).1
        }

        /// alloc's: through `entry`, so a key already there is kept (the
        /// new one dropped first) and the old value returned.
        pub fn insert(&mut self, key: K, value: V) -> Option<V> {
            match self.entry(key) {
                Entry::Occupied(mut e) => Some(e.insert(value)),
                Entry::Vacant(e) => {
                    e.insert(value);
                    None
                }
            }
        }

        pub fn remove<Q: ?Sized + Ord>(&mut self, key: &Q) -> Option<V>
        where
            K: Borrow<Q>,
        {
            match self.remove_entry(key) {
                Some(e) => Some(e.1),
                None => None,
            }
        }

        pub fn remove_entry<Q: ?Sized + Ord>(&mut self, key: &Q) -> Option<(K, V)>
        where
            K: Borrow<Q>,
        {
            match search(self.data.as_slice(), key) {
                (i, true) => Some(self.data.remove(i)),
                _ => None,
            }
        }

        /// `f` on each entry in key order; one it rejects is dropped as
        /// `f` returns (alloc's extract_if).
        pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
            self.data.retain_mut(|e: &mut (K, V)| f(&e.0, &mut e.1))
        }

        /// alloc's merge: `other`'s entries moved in; for a key in both,
        /// self's key stays with other's value (self's value dropped,
        /// then other's key; other's first key, held apart by alloc, is
        /// dropped at the end).
        pub fn append(&mut self, other: &mut BTreeMap<K, V>) {
            let mut other = replace(other, BTreeMap::new());
            if other.is_empty() {
                return;
            }
            if self.is_empty() {
                swap(self, &mut other);
                return;
            }
            let mine = replace(&mut self.data, Vec::new());
            let mut out: Vec<(K, V)> = Vec::with_capacity(mine.len() + other.data.len());
            let mut a: vec::IntoIter<(K, V)> = IntoIterator::into_iter(mine);
            let mut b: vec::IntoIter<(K, V)> = IntoIterator::into_iter(replace(&mut other.data, Vec::new()));
            let mut x = a.next();
            let mut y = b.next();
            let mut b_first = true;
            let mut first_key: Option<K> = None;
            loop {
                match (x, y) {
                    (Some(p), Some(q)) => match p.0.cmp(&q.0) {
                        Ordering::Less => {
                            out.push(p);
                            x = a.next();
                            y = Some(q);
                        }
                        Ordering::Greater => {
                            out.push(q);
                            x = Some(p);
                            y = b.next();
                            b_first = false;
                        }
                        Ordering::Equal => {
                            let (k, v) = p;
                            drop(v);
                            let (k2, v2) = q;
                            out.push((k, v2));
                            if b_first {
                                first_key = Some(k2);
                            } else {
                                drop(k2);
                            }
                            x = a.next();
                            y = b.next();
                            b_first = false;
                        }
                    },
                    (Some(p), None) => {
                        out.push(p);
                        x = a.next();
                        y = None;
                    }
                    (None, Some(q)) => {
                        out.push(q);
                        x = None;
                        y = b.next();
                        b_first = false;
                    }
                    (None, None) => break,
                }
            }
            drop(first_key);
            self.data = out;
        }

        /// BTreeSet::replace's: `key` in place of an equal one, which is
        /// returned.
        pub(crate) fn replace_key(&mut self, key: K) -> Option<K>
        where
            V: Default,
        {
            match search(self.data.as_slice(), &key) {
                (i, true) => Some(replace(&mut self.data[i].0, key)),
                (i, false) => {
                    self.data.insert(i, (key, Default::default()));
                    self.rooted = true;
                    None
                }
            }
        }

        /// The entries from `key` on, moved to a new map.
        pub fn split_off<Q: ?Sized + Ord>(&mut self, key: &Q) -> BTreeMap<K, V>
        where
            K: Borrow<Q>,
        {
            if self.is_empty() {
                return BTreeMap::new();
            }
            let at = below(self.data.as_slice(), key, false);
            BTreeMap { data: self.data.split_off(at), rooted: true }
        }

        pub fn range<T: Ord, R: RangeBounds<T>>(&self, range: R) -> Range<'_, K, V>
        where
            K: Borrow<T>,
        {
            let (lo, hi) = range_span(self.data.as_slice(), self.rooted, &range, false);
            Range { iter: SliceExt::iter(&self.data.as_slice()[lo..hi]) }
        }

        pub fn range_mut<T: Ord, R: RangeBounds<T>>(&mut self, range: R) -> RangeMut<'_, K, V>
        where
            K: Borrow<T>,
        {
            let (lo, hi) = range_span(self.data.as_slice(), self.rooted, &range, false);
            RangeMut { iter: SliceExt::iter_mut(&mut self.data.as_mut_slice()[lo..hi]) }
        }

        /// The entry for `key` (a key already there is kept: `key` is
        /// dropped here).
        pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
            match search(self.data.as_slice(), &key) {
                (idx, true) => Entry::Occupied(OccupiedEntry { map: self, idx }),
                (idx, false) => Entry::Vacant(VacantEntry { key, map: self, idx }),
            }
        }

        /// alloc's (1.91): the entries in `range` that `pred` picks, out
        /// as they're reached; those not reached when it's dropped stay.
        pub fn extract_if<R: RangeBounds<K>, F: FnMut(&K, &mut V) -> bool>(&mut self, range: R, pred: F) -> ExtractIf<'_, K, V, R, F> {
            let (lo, hi) = span(self.data.as_slice(), &range);
            ExtractIf { map: self, idx: lo, end: hi, pred, range }
        }
    }

    // ---- the entry API ----

    pub enum Entry<'a, K: 'a, V: 'a> {
        Vacant(VacantEntry<'a, K, V>),
        Occupied(OccupiedEntry<'a, K, V>),
    }

    pub struct VacantEntry<'a, K, V> {
        key: K,
        map: &'a mut BTreeMap<K, V>,
        idx: usize,
    }

    pub struct OccupiedEntry<'a, K, V> {
        map: &'a mut BTreeMap<K, V>,
        idx: usize,
    }

    impl<'a, K: Ord, V> Entry<'a, K, V> {
        pub fn or_insert(self, default: V) -> &'a mut V {
            match self {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(default),
            }
        }

        pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
            match self {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(default()),
            }
        }

        pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &'a mut V {
            match self {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    let v = default(&e.key);
                    e.insert(v)
                }
            }
        }

        pub fn key(&self) -> &K {
            match self {
                Entry::Occupied(e) => e.key(),
                Entry::Vacant(e) => e.key(),
            }
        }

        pub fn and_modify<F: FnOnce(&mut V)>(self, f: F) -> Entry<'a, K, V> {
            match self {
                Entry::Occupied(mut e) => {
                    f(e.get_mut());
                    Entry::Occupied(e)
                }
                Entry::Vacant(e) => Entry::Vacant(e),
            }
        }
    }

    impl<'a, K: Ord, V: Default> Entry<'a, K, V> {
        pub fn or_default(self) -> &'a mut V {
            match self {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(Default::default()),
            }
        }
    }

    impl<'a, K: Ord, V> VacantEntry<'a, K, V> {
        pub fn key(&self) -> &K {
            &self.key
        }

        pub fn into_key(self) -> K {
            self.key
        }

        pub fn insert(self, value: V) -> &'a mut V {
            let idx = self.idx;
            let map = self.map;
            map.data.insert(idx, (self.key, value));
            map.rooted = true;
            &mut map.data[idx].1
        }
    }

    impl<'a, K: Ord, V> OccupiedEntry<'a, K, V> {
        pub fn key(&self) -> &K {
            &self.map.data[self.idx].0
        }

        pub fn get(&self) -> &V {
            &self.map.data[self.idx].1
        }

        pub fn get_mut(&mut self) -> &mut V {
            &mut self.map.data[self.idx].1
        }

        pub fn into_mut(self) -> &'a mut V {
            let idx = self.idx;
            &mut self.map.data[idx].1
        }

        /// The old value out, `value` in.
        pub fn insert(&mut self, value: V) -> V {
            replace(self.get_mut(), value)
        }

        pub fn remove(self) -> V {
            self.remove_entry().1
        }

        pub fn remove_entry(self) -> (K, V) {
            let idx = self.idx;
            self.map.data.remove(idx)
        }
    }

    impl<'a, K: fmt::Debug + Ord, V: fmt::Debug> fmt::Debug for Entry<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Entry::Vacant(v) => f.debug_tuple("Entry").field(v).finish(),
                Entry::Occupied(o) => f.debug_tuple("Entry").field(o).finish(),
            }
        }
    }

    impl<'a, K: fmt::Debug + Ord, V> fmt::Debug for VacantEntry<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("VacantEntry").field(self.key()).finish()
        }
    }

    impl<'a, K: fmt::Debug + Ord, V: fmt::Debug> fmt::Debug for OccupiedEntry<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("OccupiedEntry").field("key", self.key()).field("value", self.get()).finish()
        }
    }

    // ---- the traits ----

    impl<K: Clone, V: Clone> Clone for BTreeMap<K, V> {
        /// (an empty one's clone has no root, as alloc's)
        fn clone(&self) -> BTreeMap<K, V> {
            BTreeMap { data: self.data.clone(), rooted: self.data.len() > 0 }
        }
    }

    impl<K, V> Default for BTreeMap<K, V> {
        fn default() -> BTreeMap<K, V> {
            BTreeMap::new()
        }
    }

    /// `{k: v, ..}` in key order.
    impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for BTreeMap<K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut m = f.debug_map();
            let mut it = self.iter();
            while let Some((k, v)) = it.next() {
                m.entry(k, v);
            }
            m.finish()
        }
    }

    /// The lengths, then each pair in order.
    impl<K: PartialEq, V: PartialEq> PartialEq for BTreeMap<K, V> {
        fn eq(&self, other: &BTreeMap<K, V>) -> bool {
            if self.len() != other.len() {
                return false;
            }
            let mut i = 0;
            while i < self.data.len() {
                if !(self.data[i].0 == other.data[i].0 && self.data[i].1 == other.data[i].1) {
                    return false;
                }
                i += 1;
            }
            true
        }
    }

    impl<K: Eq, V: Eq> Eq for BTreeMap<K, V> {}

    /// The pairs compared in order, then the lengths (Iterator's). In a
    /// module of its own: `Option` here is the prelude's, the one
    /// PartialOrd names (core's in the host build).
    mod ord {
        use super::super::super::cmp::{Ord, Ordering, PartialOrd};
        use super::BTreeMap;

        impl<K: PartialOrd, V: PartialOrd> PartialOrd for BTreeMap<K, V> {
            fn partial_cmp(&self, other: &BTreeMap<K, V>) -> Option<Ordering> {
                let (a, b) = (self.data.as_slice(), other.data.as_slice());
                let mut i = 0;
                loop {
                    if i == a.len() {
                        return Some(if i == b.len() { Ordering::Equal } else { Ordering::Less });
                    }
                    if i == b.len() {
                        return Some(Ordering::Greater);
                    }
                    match PartialOrd::partial_cmp(&(&a[i].0, &a[i].1), &(&b[i].0, &b[i].1)) {
                        Some(Ordering::Equal) => {}
                        non_eq => return non_eq,
                    }
                    i += 1;
                }
            }
        }

        impl<K: Ord, V: Ord> Ord for BTreeMap<K, V> {
            fn cmp(&self, other: &BTreeMap<K, V>) -> Ordering {
                let (a, b) = (self.data.as_slice(), other.data.as_slice());
                let mut i = 0;
                loop {
                    if i == a.len() {
                        return if i == b.len() { Ordering::Equal } else { Ordering::Less };
                    }
                    if i == b.len() {
                        return Ordering::Greater;
                    }
                    match Ord::cmp(&(&a[i].0, &a[i].1), &(&b[i].0, &b[i].1)) {
                        Ordering::Equal => {}
                        non_eq => return non_eq,
                    }
                    i += 1;
                }
            }
        }
    }

    /// The length, then each pair (alloc's).
    impl<K: Hash, V: Hash> Hash for BTreeMap<K, V> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            let mut it = self.iter();
            while let Some(e) = it.next() {
                e.hash(state);
            }
        }
    }

    impl<K: Ord + Borrow<Q>, Q: ?Sized + Ord, V> Index<&Q> for BTreeMap<K, V> {
        type Output = V;
        fn index(&self, key: &Q) -> &V {
            match self.get(key) {
                Some(v) => v,
                None => panic!("no entry found for key"),
            }
        }
    }

    /// alloc's: collected, stable-sorted by key, and of equal keys the
    /// last kept (the earlier dropped).
    impl<K: Ord, V> FromIterator<(K, V)> for BTreeMap<K, V> {
        fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> BTreeMap<K, V> {
            let mut v: Vec<(K, V)> = FromIterator::from_iter(iter);
            if v.len() == 0 {
                return BTreeMap::new();
            }
            SliceExt::sort_by(v.as_mut_slice(), |a: &(K, V), b: &(K, V)| a.0.cmp(&b.0));
            BTreeMap { data: dedup_last(v), rooted: true }
        }
    }

    /// Of each run of equal keys, the last (the others dropped in order).
    pub(crate) fn dedup_last<K: Ord, V>(v: Vec<(K, V)>) -> Vec<(K, V)> {
        let mut out: Vec<(K, V)> = Vec::with_capacity(v.len());
        let mut it: vec::IntoIter<(K, V)> = IntoIterator::into_iter(v);
        let mut cur = it.next();
        while let Some(e) = cur {
            let next = it.next();
            let keep = match &next {
                Some(n) => e.0 != n.0,
                None => true,
            };
            if keep {
                out.push(e);
            } else {
                drop(e);
            }
            cur = next;
        }
        out
    }

    /// Each pair inserted in turn.
    impl<K: Ord, V> Extend<(K, V)> for BTreeMap<K, V> {
        fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Some(kv) = it.next() {
                self.insert(kv.0, kv.1);
            }
        }
    }

    // ---- the iterators ----

    pub struct Iter<'a, K, V> {
        iter: slice::Iter<'a, (K, V)>,
    }

    impl<'a, K, V> Clone for Iter<'a, K, V> {
        fn clone(&self) -> Iter<'a, K, V> {
            Iter { iter: self.iter.clone() }
        }
    }

    impl<'a, K, V> Iterator for Iter<'a, K, V> {
        type Item = (&'a K, &'a V);
        fn next(&mut self) -> Option<(&'a K, &'a V)> {
            match self.iter.next() {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<'a, K, V> DoubleEndedIterator for Iter<'a, K, V> {
        fn next_back(&mut self) -> Option<(&'a K, &'a V)> {
            match self.iter.next_back() {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            }
        }
    }

    impl<'a, K, V> ExactSizeIterator for Iter<'a, K, V> {}

    impl<'a, K: fmt::Debug, V: fmt::Debug> fmt::Debug for Iter<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            pairs_list(f, self.iter.as_slice())
        }
    }

    /// `[(k, v), ..]`.
    fn pairs_list<K: fmt::Debug, V: fmt::Debug>(f: &mut fmt::Formatter<'_>, s: &[(K, V)]) -> fmt::Result {
        let mut l = f.debug_list();
        let mut i = 0;
        while i < s.len() {
            l.entry(&(&s[i].0, &s[i].1));
            i += 1;
        }
        l.finish()
    }

    pub struct IterMut<'a, K, V> {
        iter: slice::IterMut<'a, (K, V)>,
    }

    impl<'a, K, V> Iterator for IterMut<'a, K, V> {
        type Item = (&'a K, &'a mut V);
        fn next(&mut self) -> Option<(&'a K, &'a mut V)> {
            match self.iter.next() {
                Some(e) => Some((&e.0, &mut e.1)),
                None => None,
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<'a, K, V> DoubleEndedIterator for IterMut<'a, K, V> {
        fn next_back(&mut self) -> Option<(&'a K, &'a mut V)> {
            match self.iter.next_back() {
                Some(e) => Some((&e.0, &mut e.1)),
                None => None,
            }
        }
    }

    impl<'a, K, V> ExactSizeIterator for IterMut<'a, K, V> {}

    /// The rest dropped with it, in key order.
    pub struct IntoIter<K, V> {
        iter: vec::IntoIter<(K, V)>,
    }

    impl<K, V> Iterator for IntoIter<K, V> {
        type Item = (K, V);
        fn next(&mut self) -> Option<(K, V)> {
            self.iter.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<K, V> DoubleEndedIterator for IntoIter<K, V> {
        fn next_back(&mut self) -> Option<(K, V)> {
            self.iter.next_back()
        }
    }

    impl<K, V> ExactSizeIterator for IntoIter<K, V> {}

    impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IntoIter<K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            pairs_list(f, self.iter.as_slice())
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

    impl<'a, K, V> DoubleEndedIterator for Keys<'a, K, V> {
        fn next_back(&mut self) -> Option<&'a K> {
            match self.inner.next_back() {
                Some(e) => Some(e.0),
                None => None,
            }
        }
    }

    impl<'a, K, V> ExactSizeIterator for Keys<'a, K, V> {}

    impl<'a, K: fmt::Debug, V> fmt::Debug for Keys<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.clone();
            while let Some(k) = it.next() {
                l.entry(k);
            }
            l.finish()
        }
    }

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

    impl<'a, K, V> DoubleEndedIterator for Values<'a, K, V> {
        fn next_back(&mut self) -> Option<&'a V> {
            match self.inner.next_back() {
                Some(e) => Some(e.1),
                None => None,
            }
        }
    }

    impl<'a, K, V> ExactSizeIterator for Values<'a, K, V> {}

    impl<'a, K, V: fmt::Debug> fmt::Debug for Values<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.clone();
            while let Some(v) = it.next() {
                l.entry(v);
            }
            l.finish()
        }
    }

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

    impl<'a, K, V> DoubleEndedIterator for ValuesMut<'a, K, V> {
        fn next_back(&mut self) -> Option<&'a mut V> {
            match self.inner.next_back() {
                Some(e) => Some(e.1),
                None => None,
            }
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

    impl<K, V> DoubleEndedIterator for IntoKeys<K, V> {
        fn next_back(&mut self) -> Option<K> {
            match self.inner.next_back() {
                Some(e) => Some(e.0),
                None => None,
            }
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

    impl<K, V> DoubleEndedIterator for IntoValues<K, V> {
        fn next_back(&mut self) -> Option<V> {
            match self.inner.next_back() {
                Some(e) => Some(e.1),
                None => None,
            }
        }
    }

    impl<K, V> ExactSizeIterator for IntoValues<K, V> {}

    /// `range`'s (alloc's has no size_hint of its own: (0, None)).
    pub struct Range<'a, K, V> {
        iter: slice::Iter<'a, (K, V)>,
    }

    impl<'a, K, V> Clone for Range<'a, K, V> {
        fn clone(&self) -> Range<'a, K, V> {
            Range { iter: self.iter.clone() }
        }
    }

    impl<'a, K, V> Iterator for Range<'a, K, V> {
        type Item = (&'a K, &'a V);
        fn next(&mut self) -> Option<(&'a K, &'a V)> {
            match self.iter.next() {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            }
        }
    }

    impl<'a, K, V> DoubleEndedIterator for Range<'a, K, V> {
        fn next_back(&mut self) -> Option<(&'a K, &'a V)> {
            match self.iter.next_back() {
                Some(e) => Some((&e.0, &e.1)),
                None => None,
            }
        }
    }

    impl<'a, K: fmt::Debug, V: fmt::Debug> fmt::Debug for Range<'a, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            pairs_list(f, self.iter.as_slice())
        }
    }

    pub struct RangeMut<'a, K, V> {
        iter: slice::IterMut<'a, (K, V)>,
    }

    impl<'a, K, V> Iterator for RangeMut<'a, K, V> {
        type Item = (&'a K, &'a mut V);
        fn next(&mut self) -> Option<(&'a K, &'a mut V)> {
            match self.iter.next() {
                Some(e) => Some((&e.0, &mut e.1)),
                None => None,
            }
        }
    }

    impl<'a, K, V> DoubleEndedIterator for RangeMut<'a, K, V> {
        fn next_back(&mut self) -> Option<(&'a K, &'a mut V)> {
            match self.iter.next_back() {
                Some(e) => Some((&e.0, &mut e.1)),
                None => None,
            }
        }
    }

    /// `extract_if`'s. (size_hint alloc's: up to the map's length.)
    pub struct ExtractIf<'a, K, V, R, F> {
        map: &'a mut BTreeMap<K, V>,
        idx: usize,
        end: usize,
        pred: F,
        #[allow(dead_code)]
        range: R,
    }

    impl<'a, K, V, R, F: FnMut(&K, &mut V) -> bool> Iterator for ExtractIf<'a, K, V, R, F> {
        type Item = (K, V);
        fn next(&mut self) -> Option<(K, V)> {
            while self.idx < self.end {
                let i = self.idx;
                let e = &mut self.map.data[i];
                if (self.pred)(&e.0, &mut e.1) {
                    self.end -= 1;
                    return Some(self.map.data.remove(i));
                }
                self.idx += 1;
            }
            None
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.map.data.len()))
        }
    }

    impl<'a, K, V> IntoIterator for &'a BTreeMap<K, V> {
        type Item = (&'a K, &'a V);
        type IntoIter = Iter<'a, K, V>;
        fn into_iter(self) -> Iter<'a, K, V> {
            self.iter()
        }
    }

    impl<'a, K, V> IntoIterator for &'a mut BTreeMap<K, V> {
        type Item = (&'a K, &'a mut V);
        type IntoIter = IterMut<'a, K, V>;
        fn into_iter(self) -> IterMut<'a, K, V> {
            self.iter_mut()
        }
    }

    impl<K, V> IntoIterator for BTreeMap<K, V> {
        type Item = (K, V);
        type IntoIter = IntoIter<K, V>;
        fn into_iter(self) -> IntoIter<K, V> {
            IntoIter { iter: IntoIterator::into_iter(self.data) }
        }
    }
}

/// G51: `BTreeSet<T>`, a `BTreeMap<T, ()>`. The set operations are
/// alloc's: the same choice between stitching and searching (so the same
/// set's element comes out, and the same size_hint). Their iterators and
/// Range and IntoIter have no Debug (alloc's prints its internals).
pub mod btree_set {
    use super::super::borrow::Borrow;
    use super::super::clone::Clone;
    use super::super::cmp::{Eq, Ord, Ordering, PartialEq};
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::hash::{Hash, Hasher};
    use super::super::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator, RangeBounds};
    use super::super::mem::replace;
    use super::super::ops::{BitAnd, BitOr, BitXor, Sub};
    use super::super::option::Option::{self, None, Some};
    use super::super::slice::SliceExt;
    use super::super::vec::Vec;
    use super::btree_map::{self, BTreeMap};

    pub struct BTreeSet<T> {
        map: BTreeMap<T, ()>,
    }

    /// alloc's: a set this many times smaller is searched in the other.
    const ITER_PERFORMANCE_TIPPING_SIZE_DIFF: usize = 16;

    impl<T> BTreeSet<T> {
        pub fn new() -> BTreeSet<T> {
            BTreeSet { map: BTreeMap::new() }
        }

        pub fn clear(&mut self) {
            self.map.clear()
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { iter: self.map.keys() }
        }

        pub fn len(&self) -> usize {
            self.map.len()
        }

        pub fn is_empty(&self) -> bool {
            self.map.is_empty()
        }

        pub fn first(&self) -> Option<&T> {
            match self.map.first_key_value() {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn last(&self) -> Option<&T> {
            match self.map.last_key_value() {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn pop_first(&mut self) -> Option<T> {
            match self.map.pop_first() {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn pop_last(&mut self) -> Option<T> {
            match self.map.pop_last() {
                Some(e) => Some(e.0),
                None => None,
            }
        }
    }

    impl<T: Ord> BTreeSet<T> {
        /// false when it was there (the set keeps the old one, `value` is
        /// dropped).
        pub fn insert(&mut self, value: T) -> bool {
            self.map.insert(value, ()).is_none()
        }

        /// `value` in place of an equal one, which is returned.
        pub fn replace(&mut self, value: T) -> Option<T> {
            self.map.replace_key(value)
        }

        pub fn contains<Q: ?Sized + Ord>(&self, value: &Q) -> bool
        where
            T: Borrow<Q>,
        {
            self.map.contains_key(value)
        }

        pub fn get<Q: ?Sized + Ord>(&self, value: &Q) -> Option<&T>
        where
            T: Borrow<Q>,
        {
            match self.map.get_key_value(value) {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn remove<Q: ?Sized + Ord>(&mut self, value: &Q) -> bool
        where
            T: Borrow<Q>,
        {
            self.map.remove(value).is_some()
        }

        pub fn take<Q: ?Sized + Ord>(&mut self, value: &Q) -> Option<T>
        where
            T: Borrow<Q>,
        {
            match self.map.remove_entry(value) {
                Some(e) => Some(e.0),
                None => None,
            }
        }

        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
            self.map.retain(|k: &T, _v: &mut ()| f(k))
        }

        /// `other`'s elements moved in (for one in both, self's kept).
        pub fn append(&mut self, other: &mut BTreeSet<T>) {
            self.map.append(&mut other.map)
        }

        pub fn split_off<Q: ?Sized + Ord>(&mut self, value: &Q) -> BTreeSet<T>
        where
            T: Borrow<Q>,
        {
            BTreeSet { map: self.map.split_off(value) }
        }

        pub fn range<K: Ord, R: RangeBounds<K>>(&self, range: R) -> Range<'_, T>
        where
            T: Borrow<K>,
        {
            let (lo, hi) = btree_map::range_span(self.map.entries(), self.map.rooted(), &range, true);
            Range { iter: SliceExt::iter(&self.map.entries()[lo..hi]) }
        }

        pub fn extract_if<R: RangeBounds<T>, F: FnMut(&T) -> bool>(&mut self, range: R, pred: F) -> ExtractIf<'_, T, R, F> {
            let (lo, hi) = btree_map::span(self.map.entries(), &range);
            ExtractIf { set: self, idx: lo, end: hi, pred, range }
        }

        /// alloc's: an end that rules everything in or out is answered
        /// at once; a set 16 times smaller searches the other; otherwise
        /// both are walked together.
        pub fn difference<'a>(&'a self, other: &'a BTreeSet<T>) -> Difference<'a, T> {
            let inner = match (self.first(), self.last(), other.first(), other.last()) {
                (Some(self_min), Some(self_max), Some(other_min), Some(other_max)) => match (self_min.cmp(other_max), self_max.cmp(other_min)) {
                    (Ordering::Greater, _) | (_, Ordering::Less) => DifferenceInner::Iterate(self.iter()),
                    (Ordering::Equal, _) => {
                        let mut it = self.iter();
                        it.next();
                        DifferenceInner::Iterate(it)
                    }
                    (_, Ordering::Equal) => {
                        let mut it = self.iter();
                        it.next_back();
                        DifferenceInner::Iterate(it)
                    }
                    _ => {
                        if self.len() <= other.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF {
                            DifferenceInner::Search { self_iter: self.iter(), other_set: other }
                        } else {
                            DifferenceInner::Stitch { self_iter: self.iter(), other_iter: other.iter(), peeked: None }
                        }
                    }
                },
                _ => DifferenceInner::Iterate(self.iter()),
            };
            Difference { inner }
        }

        pub fn symmetric_difference<'a>(&'a self, other: &'a BTreeSet<T>) -> SymmetricDifference<'a, T> {
            SymmetricDifference(MergeIter { a: self.iter(), b: other.iter(), peeked: Peeked::Neither })
        }

        /// alloc's (as difference's); a search walks the smaller set, so
        /// its elements are the ones that come out.
        pub fn intersection<'a>(&'a self, other: &'a BTreeSet<T>) -> Intersection<'a, T> {
            let inner = match (self.first(), self.last(), other.first(), other.last()) {
                (Some(self_min), Some(self_max), Some(other_min), Some(other_max)) => match (self_min.cmp(other_max), self_max.cmp(other_min)) {
                    (Ordering::Greater, _) | (_, Ordering::Less) => IntersectionInner::Answer(None),
                    (Ordering::Equal, _) => IntersectionInner::Answer(Some(self_min)),
                    (_, Ordering::Equal) => IntersectionInner::Answer(Some(self_max)),
                    _ => {
                        if self.len() <= other.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF {
                            IntersectionInner::Search { small_iter: self.iter(), large_set: other }
                        } else if other.len() <= self.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF {
                            IntersectionInner::Search { small_iter: other.iter(), large_set: self }
                        } else {
                            IntersectionInner::Stitch { a: self.iter(), b: other.iter() }
                        }
                    }
                },
                _ => IntersectionInner::Answer(None),
            };
            Intersection { inner }
        }

        /// Both in order; of equal ones, self's.
        pub fn union<'a>(&'a self, other: &'a BTreeSet<T>) -> Union<'a, T> {
            Union(MergeIter { a: self.iter(), b: other.iter(), peeked: Peeked::Neither })
        }

        pub fn is_disjoint(&self, other: &BTreeSet<T>) -> bool {
            self.intersection(other).next().is_none()
        }

        pub fn is_subset(&self, other: &BTreeSet<T>) -> bool {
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

        pub fn is_superset(&self, other: &BTreeSet<T>) -> bool {
            other.is_subset(self)
        }
    }

    impl<T: Clone> Clone for BTreeSet<T> {
        fn clone(&self) -> BTreeSet<T> {
            BTreeSet { map: self.map.clone() }
        }
    }

    impl<T> Default for BTreeSet<T> {
        fn default() -> BTreeSet<T> {
            BTreeSet::new()
        }
    }

    /// `{a, b}` in order.
    impl<T: fmt::Debug> fmt::Debug for BTreeSet<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut s = f.debug_set();
            let mut it = self.iter();
            while let Some(x) = it.next() {
                s.entry(x);
            }
            s.finish()
        }
    }

    impl<T: PartialEq> PartialEq for BTreeSet<T> {
        fn eq(&self, other: &BTreeSet<T>) -> bool {
            self.map == other.map
        }
    }

    impl<T: Eq> Eq for BTreeSet<T> {}

    mod ord {
        use super::super::super::cmp::{Ord, Ordering, PartialOrd};
        use super::BTreeSet;

        impl<T: PartialOrd> PartialOrd for BTreeSet<T> {
            fn partial_cmp(&self, other: &BTreeSet<T>) -> Option<Ordering> {
                PartialOrd::partial_cmp(&self.map, &other.map)
            }
        }

        impl<T: Ord> Ord for BTreeSet<T> {
            fn cmp(&self, other: &BTreeSet<T>) -> Ordering {
                Ord::cmp(&self.map, &other.map)
            }
        }
    }

    /// The map's: the length, then each element.
    impl<T: Hash> Hash for BTreeSet<T> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.map.hash(state)
        }
    }

    /// alloc's: collected, sorted, and of equal ones the last kept.
    impl<T: Ord> FromIterator<T> for BTreeSet<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> BTreeSet<T> {
            let mut v: Vec<(T, ())> = Vec::new();
            let mut it = iter.into_iter();
            while let Some(x) = it.next() {
                v.push((x, ()));
            }
            if v.len() == 0 {
                return BTreeSet::new();
            }
            SliceExt::sort_by(v.as_mut_slice(), |a: &(T, ()), b: &(T, ())| a.0.cmp(&b.0));
            BTreeSet { map: BTreeMap::from_sorted_vec(btree_map::dedup_last(v)) }
        }
    }

    impl<T: Ord> Extend<T> for BTreeSet<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Some(x) = it.next() {
                self.insert(x);
            }
        }
    }

    /// `&a | &b`, `&a & &b`, `&a ^ &b`, `&a - &b`: alloc's, each
    /// operation's elements cloned into a new set (in order).
    impl<'a, 'b, T: Ord + Clone> BitOr<&'b BTreeSet<T>> for &'a BTreeSet<T> {
        type Output = BTreeSet<T>;
        fn bitor(self, rhs: &'b BTreeSet<T>) -> BTreeSet<T> {
            from_sorted(self.union(rhs))
        }
    }

    impl<'a, 'b, T: Ord + Clone> BitAnd<&'b BTreeSet<T>> for &'a BTreeSet<T> {
        type Output = BTreeSet<T>;
        fn bitand(self, rhs: &'b BTreeSet<T>) -> BTreeSet<T> {
            from_sorted(self.intersection(rhs))
        }
    }

    impl<'a, 'b, T: Ord + Clone> BitXor<&'b BTreeSet<T>> for &'a BTreeSet<T> {
        type Output = BTreeSet<T>;
        fn bitxor(self, rhs: &'b BTreeSet<T>) -> BTreeSet<T> {
            from_sorted(self.symmetric_difference(rhs))
        }
    }

    impl<'a, 'b, T: Ord + Clone> Sub<&'b BTreeSet<T>> for &'a BTreeSet<T> {
        type Output = BTreeSet<T>;
        fn sub(self, rhs: &'b BTreeSet<T>) -> BTreeSet<T> {
            from_sorted(self.difference(rhs))
        }
    }

    /// An ascending iterator's elements, cloned (alloc's from_sorted_iter).
    fn from_sorted<'a, T: Ord + Clone + 'a, I: Iterator<Item = &'a T>>(mut it: I) -> BTreeSet<T> {
        let mut v: Vec<(T, ())> = Vec::new();
        while let Some(x) = it.next() {
            v.push((x.clone(), ()));
        }
        BTreeSet { map: BTreeMap::from_sorted_vec(v) }
    }

    // ---- the iterators ----

    pub struct Iter<'a, T> {
        iter: btree_map::Keys<'a, T, ()>,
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

    /// `Iter([a, b])`.
    impl<'a, T: fmt::Debug> fmt::Debug for Iter<'a, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Iter").field(&self.iter).finish()
        }
    }

    pub struct IntoIter<T> {
        iter: btree_map::IntoKeys<T, ()>,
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

    /// `range`'s (no size_hint of its own, as alloc's).
    pub struct Range<'a, T> {
        iter: super::super::slice::Iter<'a, (T, ())>,
    }

    impl<'a, T> Clone for Range<'a, T> {
        fn clone(&self) -> Range<'a, T> {
            Range { iter: self.iter.clone() }
        }
    }

    impl<'a, T> Iterator for Range<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match self.iter.next() {
                Some(e) => Some(&e.0),
                None => None,
            }
        }
    }

    impl<'a, T> DoubleEndedIterator for Range<'a, T> {
        fn next_back(&mut self) -> Option<&'a T> {
            match self.iter.next_back() {
                Some(e) => Some(&e.0),
                None => None,
            }
        }
    }

    pub struct ExtractIf<'a, T, R, F> {
        set: &'a mut BTreeSet<T>,
        idx: usize,
        end: usize,
        pred: F,
        #[allow(dead_code)]
        range: R,
    }

    impl<'a, T, R, F: FnMut(&T) -> bool> Iterator for ExtractIf<'a, T, R, F> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            while self.idx < self.end {
                let i = self.idx;
                if (self.pred)(&self.set.map.entries()[i].0) {
                    self.end -= 1;
                    return Some(self.set.map.remove_at(i).0);
                }
                self.idx += 1;
            }
            None
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.set.len()))
        }
    }

    enum DifferenceInner<'a, T: 'a> {
        /// `peeked`: Peekable's (None: not peeked; Some(None): ended).
        Stitch { self_iter: Iter<'a, T>, other_iter: Iter<'a, T>, peeked: Option<Option<&'a T>> },
        Search { self_iter: Iter<'a, T>, other_set: &'a BTreeSet<T> },
        Iterate(Iter<'a, T>),
    }

    pub struct Difference<'a, T: 'a> {
        inner: DifferenceInner<'a, T>,
    }

    impl<'a, T> Clone for Difference<'a, T> {
        fn clone(&self) -> Difference<'a, T> {
            Difference {
                inner: match &self.inner {
                    DifferenceInner::Stitch { self_iter, other_iter, peeked } => DifferenceInner::Stitch { self_iter: self_iter.clone(), other_iter: other_iter.clone(), peeked: *peeked },
                    DifferenceInner::Search { self_iter, other_set } => DifferenceInner::Search { self_iter: self_iter.clone(), other_set: *other_set },
                    DifferenceInner::Iterate(it) => DifferenceInner::Iterate(it.clone()),
                },
            }
        }
    }

    /// Peekable::peek's.
    fn peek<'a, T>(it: &mut Iter<'a, T>, peeked: &mut Option<Option<&'a T>>) -> Option<&'a T> {
        match peeked {
            Some(p) => *p,
            None => {
                let p = it.next();
                *peeked = Some(p);
                p
            }
        }
    }

    impl<'a, T: Ord> Iterator for Difference<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match &mut self.inner {
                DifferenceInner::Stitch { self_iter, other_iter, peeked } => {
                    let mut self_next = match self_iter.next() {
                        Some(x) => x,
                        None => return None,
                    };
                    loop {
                        let ord = match peek(other_iter, peeked) {
                            Some(other_next) => self_next.cmp(other_next),
                            None => Ordering::Less,
                        };
                        match ord {
                            Ordering::Less => return Some(self_next),
                            Ordering::Equal => {
                                self_next = match self_iter.next() {
                                    Some(x) => x,
                                    None => return None,
                                };
                                // Peekable::next: the peeked one
                                if peeked.take().is_none() {
                                    other_iter.next();
                                }
                            }
                            Ordering::Greater => {
                                if peeked.take().is_none() {
                                    other_iter.next();
                                }
                            }
                        }
                    }
                }
                DifferenceInner::Search { self_iter, other_set } => loop {
                    let x = match self_iter.next() {
                        Some(x) => x,
                        None => return None,
                    };
                    if !other_set.contains(x) {
                        return Some(x);
                    }
                },
                DifferenceInner::Iterate(it) => it.next(),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (self_len, other_len) = match &self.inner {
                DifferenceInner::Stitch { self_iter, other_iter, peeked } => {
                    let o = match peeked {
                        Some(None) => 0,
                        Some(Some(_)) => 1 + other_iter.len(),
                        None => other_iter.len(),
                    };
                    (self_iter.len(), o)
                }
                DifferenceInner::Search { self_iter, other_set } => (self_iter.len(), other_set.len()),
                DifferenceInner::Iterate(it) => (it.len(), 0),
            };
            (self_len.saturating_sub(other_len), Some(self_len))
        }
    }

    enum IntersectionInner<'a, T: 'a> {
        Stitch { a: Iter<'a, T>, b: Iter<'a, T> },
        Search { small_iter: Iter<'a, T>, large_set: &'a BTreeSet<T> },
        Answer(Option<&'a T>),
    }

    pub struct Intersection<'a, T: 'a> {
        inner: IntersectionInner<'a, T>,
    }

    impl<'a, T> Clone for Intersection<'a, T> {
        fn clone(&self) -> Intersection<'a, T> {
            Intersection {
                inner: match &self.inner {
                    IntersectionInner::Stitch { a, b } => IntersectionInner::Stitch { a: a.clone(), b: b.clone() },
                    IntersectionInner::Search { small_iter, large_set } => IntersectionInner::Search { small_iter: small_iter.clone(), large_set: *large_set },
                    IntersectionInner::Answer(x) => IntersectionInner::Answer(*x),
                },
            }
        }
    }

    impl<'a, T: Ord> Iterator for Intersection<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match &mut self.inner {
                IntersectionInner::Stitch { a, b } => {
                    let mut a_next = match a.next() {
                        Some(x) => x,
                        None => return None,
                    };
                    let mut b_next = match b.next() {
                        Some(x) => x,
                        None => return None,
                    };
                    loop {
                        match a_next.cmp(b_next) {
                            Ordering::Less => {
                                a_next = match a.next() {
                                    Some(x) => x,
                                    None => return None,
                                }
                            }
                            Ordering::Greater => {
                                b_next = match b.next() {
                                    Some(x) => x,
                                    None => return None,
                                }
                            }
                            Ordering::Equal => return Some(a_next),
                        }
                    }
                }
                IntersectionInner::Search { small_iter, large_set } => loop {
                    let x = match small_iter.next() {
                        Some(x) => x,
                        None => return None,
                    };
                    if large_set.contains(x) {
                        return Some(x);
                    }
                },
                IntersectionInner::Answer(answer) => answer.take(),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            match &self.inner {
                IntersectionInner::Stitch { a, b } => {
                    let (x, y) = (a.len(), b.len());
                    (0, Some(if x < y { x } else { y }))
                }
                IntersectionInner::Search { small_iter, .. } => (0, Some(small_iter.len())),
                IntersectionInner::Answer(None) => (0, Some(0)),
                IntersectionInner::Answer(Some(_)) => (1, Some(1)),
            }
        }
    }

    #[derive(Clone, Copy)]
    enum Peeked<T> {
        Neither,
        A(T),
        B(T),
    }

    /// alloc's MergeIterInner: the next of each, one held back when they
    /// differ.
    struct MergeIter<'a, T: 'a> {
        a: Iter<'a, T>,
        b: Iter<'a, T>,
        peeked: Peeked<&'a T>,
    }

    impl<'a, T> Clone for MergeIter<'a, T> {
        fn clone(&self) -> MergeIter<'a, T> {
            MergeIter { a: self.a.clone(), b: self.b.clone(), peeked: self.peeked }
        }
    }

    impl<'a, T: Ord> MergeIter<'a, T> {
        fn nexts(&mut self) -> (Option<&'a T>, Option<&'a T>) {
            let (mut a_next, mut b_next) = match replace(&mut self.peeked, Peeked::Neither) {
                Peeked::A(x) => (Some(x), self.b.next()),
                Peeked::B(x) => {
                    let a = self.a.next();
                    (a, Some(x))
                }
                Peeked::Neither => {
                    let a = self.a.next();
                    (a, self.b.next())
                }
            };
            if let (Some(a1), Some(b1)) = (a_next, b_next) {
                match a1.cmp(b1) {
                    Ordering::Less => {
                        self.peeked = Peeked::B(b1);
                        b_next = None;
                    }
                    Ordering::Greater => {
                        self.peeked = Peeked::A(a1);
                        a_next = None;
                    }
                    Ordering::Equal => {}
                }
            }
            (a_next, b_next)
        }

        fn lens(&self) -> (usize, usize) {
            match self.peeked {
                Peeked::A(_) => (1 + self.a.len(), self.b.len()),
                Peeked::B(_) => (self.a.len(), 1 + self.b.len()),
                Peeked::Neither => (self.a.len(), self.b.len()),
            }
        }
    }

    pub struct SymmetricDifference<'a, T: 'a>(MergeIter<'a, T>);

    impl<'a, T> Clone for SymmetricDifference<'a, T> {
        fn clone(&self) -> SymmetricDifference<'a, T> {
            SymmetricDifference(self.0.clone())
        }
    }

    impl<'a, T: Ord> Iterator for SymmetricDifference<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            loop {
                let (a_next, b_next) = self.0.nexts();
                if a_next.is_none() || b_next.is_none() {
                    return match a_next {
                        Some(x) => Some(x),
                        None => b_next,
                    };
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (a, b) = self.0.lens();
            (0, Some(a + b))
        }
    }

    pub struct Union<'a, T: 'a>(MergeIter<'a, T>);

    impl<'a, T> Clone for Union<'a, T> {
        fn clone(&self) -> Union<'a, T> {
            Union(self.0.clone())
        }
    }

    impl<'a, T: Ord> Iterator for Union<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            let (a_next, b_next) = self.0.nexts();
            match a_next {
                Some(x) => Some(x),
                None => b_next,
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (a, b) = self.0.lens();
            (if a > b { a } else { b }, Some(a + b))
        }
    }

    impl<'a, T> IntoIterator for &'a BTreeSet<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    impl<T> IntoIterator for BTreeSet<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { iter: self.map.into_keys() }
        }
    }
}

/// G174: `LinkedList` over a VecDeque: the same items in the same order
/// (no node layout shows through its stable API, only O(1) append and
/// split_off costs). Its iterators are VecDeque's.
pub mod linked_list {
    use super::super::clone::Clone;
    use super::super::cmp::PartialEq;
    use super::super::default::Default;
    use super::super::fmt;
    use super::super::iter::{FromIterator, IntoIterator, Iterator};
    use super::super::option::Option::{self, None, Some};
    pub use super::vec_deque::{IntoIter, Iter, IterMut};
    use super::VecDeque;

    pub struct LinkedList<T> {
        d: VecDeque<T>,
    }

    impl<T> LinkedList<T> {
        pub fn new() -> LinkedList<T> {
            LinkedList { d: VecDeque::new() }
        }
        pub fn len(&self) -> usize {
            self.d.len()
        }
        pub fn is_empty(&self) -> bool {
            self.d.is_empty()
        }
        pub fn clear(&mut self) {
            self.d.clear()
        }
        pub fn push_back(&mut self, elt: T) {
            self.d.push_back(elt)
        }
        pub fn push_front(&mut self, elt: T) {
            self.d.push_front(elt)
        }
        pub fn pop_back(&mut self) -> Option<T> {
            self.d.pop_back()
        }
        pub fn pop_front(&mut self) -> Option<T> {
            self.d.pop_front()
        }
        pub fn front(&self) -> Option<&T> {
            self.d.front()
        }
        pub fn back(&self) -> Option<&T> {
            self.d.back()
        }
        pub fn front_mut(&mut self) -> Option<&mut T> {
            self.d.get_mut(0)
        }
        pub fn back_mut(&mut self) -> Option<&mut T> {
            let n = self.d.len();
            if n == 0 { None } else { self.d.get_mut(n - 1) }
        }
        pub fn iter(&self) -> Iter<'_, T> {
            self.d.iter()
        }
        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            self.d.iter_mut()
        }
        /// Moves all of `other`'s items to the end (other is left empty).
        pub fn append(&mut self, other: &mut LinkedList<T>) {
            while let Some(x) = other.d.pop_front() {
                self.d.push_back(x);
            }
        }
    }

    impl<T: PartialEq> LinkedList<T> {
        pub fn contains(&self, x: &T) -> bool {
            self.d.contains(x)
        }
    }

    impl<T> Default for LinkedList<T> {
        fn default() -> LinkedList<T> {
            LinkedList::new()
        }
    }

    /// core's: debug_list of the items.
    impl<T: fmt::Debug> fmt::Debug for LinkedList<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut l = f.debug_list();
            let mut it = self.d.iter();
            while let Some(x) = it.next() {
                l.entry(x);
            }
            l.finish()
        }
    }

    impl<T: Clone> Clone for LinkedList<T> {
        fn clone(&self) -> LinkedList<T> {
            let mut l = LinkedList::new();
            let mut it = self.d.iter();
            while let Some(x) = it.next() {
                l.d.push_back(x.clone());
            }
            l
        }
    }

    /// core's: the lengths, then each pair in order.
    impl<T: PartialEq> PartialEq for LinkedList<T> {
        fn eq(&self, other: &LinkedList<T>) -> bool {
            self.len() == other.len() && Iterator::eq(self.iter(), other.iter())
        }
    }

    impl<T> FromIterator<T> for LinkedList<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> LinkedList<T> {
            let mut l = LinkedList::new();
            let mut it = iter.into_iter();
            while let Some(x) = it.next() {
                l.d.push_back(x);
            }
            l
        }
    }

    impl<T> IntoIterator for LinkedList<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            self.d.into_iter()
        }
    }

    impl<'a, T> IntoIterator for &'a LinkedList<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.d.iter()
        }
    }
}
