// rsc-reject (sema): the item of an adapter (take, map, filter, enumerate, rev, ...) is left
// `_` where a for loop or it.next() binds it; rsc: error[E0614]: type `_` cannot be
// dereferenced (lines 10 and 14). With a closure in the adapter the message is
// "`Map<_, _>` is not an iterator". A source (w.iter(), w.into_iter(), a range, &w, &mut w,
// w) and its peekable() work, and so does `let x: &u64 = x;` as the body's first statement.
// The plan's G26.
fn main() {
    let w: Vec<u64> = vec![1, 2, 3];
    for x in w.iter().take(2) {
        println!("{}", *x as u8);
    }
    let mut it = w.iter().take(2);
    while let Some(x) = it.next() {
        println!("{}", *x as u8);
    }
}
