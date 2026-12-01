//@ milestone: M6
// G177: a qualified path whose trait has a module path (A's q04_type_pos)
//@ rank: 3
//@ item: `<I as path::Iterator>::Item` in a type (multi-segment), and `<I as Iterator>::Item`
fn first<I: Iterator>(mut i: I) -> Option<<I as Iterator>::Item> { i.next() }
fn last<I: std::iter::Iterator>(i: I) -> Option<<I as std::iter::Iterator>::Item> { i.last() }
fn main() { println!("{:?} {:?}", first(1..3), last("abc".chars())); }
