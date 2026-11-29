// rsc-reject (sema): a closure parameter of an adapter that follows another adapter is `_`
// until the body constrains it, and a cast or an operator then unifies the item with the
// result; rsc: error[E0277]: the trait bound `Take<Range<u32>>: Iterator<u8>` is not
// satisfied (line 8). With `|x| *x` the message is "type `_` cannot be dereferenced", and
// other bodies give "no method named `filter` found for `Map<..>`". A closure directly on a
// source (or its peekable()) is typed, and annotating the parameter (|x: u32|) works.
fn main() {
    println!("{}", (0u32..5).take(2).map(|x| x as u8).count());
    println!("{}", (0u32..5).map(|x| x).map(|y| y as u8).count());
}
