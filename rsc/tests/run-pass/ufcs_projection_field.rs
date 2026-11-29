//@ milestone: M5
// A field of a UFCS Deref/Index call's result (`Deref::deref(&w).x`),
// whose type is `&?Target` until the pending projection is selected, as
// for a method receiver (ufcs_projection_receiver). H's cases.
use std::ops::{Deref, Index};
#[derive(Clone)]
struct P { x: i32, y: i32 }
struct W<T> { i: T }
impl<T> Deref for W<T> { type Target = T; fn deref(&self) -> &T { &self.i } }
struct Row { ps: Vec<P> }
impl Index<usize> for Row { type Output = P; fn index(&self, k: usize) -> &P { &self.ps[k] } }
fn main() {
    let w = W { i: P { x: 1, y: 2 } };
    println!("{}", Deref::deref(&w).x);
    println!("{}", <W<P> as Deref>::deref(&w).y);
    let r = Row { ps: vec![P { x: 3, y: 4 }, P { x: 5, y: 6 }] };
    println!("{}", Index::index(&r, 1).x);
    println!("{}", Index::index(&r, 0).clone().y);
}
