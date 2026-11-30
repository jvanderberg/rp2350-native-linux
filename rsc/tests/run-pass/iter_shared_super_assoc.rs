//@ milestone: M6
// G13: two subtraits of Iterator on one parameter share its Item (a parameter,
// or the type written on either); unrelated traits' same-named Item don't.
fn f<I: ExactSizeIterator + DoubleEndedIterator>(mut i: I) -> Option<I::Item> { let n = i.len(); let a = i.next_back(); let b = i.next(); if n > 1 { a } else { b } }
fn g<I: ExactSizeIterator<Item = u8> + DoubleEndedIterator>(mut i: I) -> u8 { let x: u8 = i.next_back().unwrap(); x + i.next().unwrap() }
fn main() { println!("{:?} {}", f([1, 2].iter()), g(vec![3u8, 4].into_iter())); tail(); }
trait A { type Item; fn a(&self) -> Self::Item; }
trait B { type Item; fn b(&self) -> Self::Item; }
fn f2<T: A<Item = u8> + B<Item = u16>>(t: &T) -> u32 { let x: u8 = t.a(); let y: u16 = t.b(); x as u32 + y as u32 }
fn h2<I: Iterator>(mut i: I) -> Option<I::Item> where I: DoubleEndedIterator { i.next(); i.next_back() }
fn k2<I>(mut i: I) -> u8 where I: DoubleEndedIterator<Item = u8>, I: ExactSizeIterator { let n = i.len() as u8; n + i.next().unwrap() }
struct S2; impl A for S2 { type Item = u8; fn a(&self) -> u8 { 1 } } impl B for S2 { type Item = u16; fn b(&self) -> u16 { 2 } }
fn tail() { println!("{} {:?} {}", f2(&S2), h2(0..3), k2(vec![5u8].into_iter())); }
