//@ milestone: M6
//@ std-lite: oracle-only
// G36's get_mut, iter_mut and IndexMut, as a grid of rows in a deque.
use std::collections::VecDeque;
fn main() {
    let mut rows: VecDeque<Vec<u8>> = VecDeque::new();
    rows.push_back(vec![1, 2, 3]);
    rows.push_front(vec![4, 5, 6]);
    rows.push_back(vec![7, 8, 9]);
    rows[1][2] = 0;
    if let Some(r) = rows.get_mut(2) {
        r.push(10);
    }
    for r in rows.iter_mut() {
        r[0] *= 2;
    }
    for r in &mut rows {
        r.reverse();
    }
    let mut it = rows.iter_mut();
    if let Some(last) = it.next_back() {
        last.clear();
    }
    let n = rows.iter_mut().len();
    let first = rows.get_mut(0).map(|r| r.len());
    println!("{:?} {:?} {}", rows.get_mut(3), first, n);
    println!("{:?}", rows);
}
