// rsc-reject (sema), at 20f1deb: a for loop over an adapter that holds a closure; rsc:
// error[E0277]: `Map<_, _>` is not an iterator (line 8), the same with filter, filter_map,
// skip_while, flat_map, and enumerate or chain after them, closure parameter annotated or
// not. G26 fixed the rest: a for over take, skip, rev, enumerate, peekable of a source,
// `&mut r`, r.by_ref(), and it.next() over the same Map work.
fn main() {
    let w: Vec<u64> = vec![1, 2, 3];
    for x in w.iter().map(|y: &u64| *y + 1) {
        println!("{}", x as u8);
    }
}
