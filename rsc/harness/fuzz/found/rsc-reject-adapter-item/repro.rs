// rsc-reject (sema), at 20f1deb: a closure parameter on an adapter that follows another adapter
// is still `_` where the body dereferences it or a reference pattern binds it; rsc:
// error[E0614]: type `_` cannot be dereferenced (line 9) and error[E0308]: mismatched types:
// expected `_`, found a reference (line 10; also enumerate().map(|(i, &x)| ..), zip(..)
// .map(|(&a, &b)| ..), fold(0, |a, &x| ..), min_by_key(|&&x| ..)). G26 fixed casts
// (.take(2).map(|x| x as u8)); a closure directly on a source, or annotated, works.
fn main() {
    let w: Vec<u64> = vec![1, 2, 3];
    println!("{}", w.iter().take(2).map(|x| *x as u8).count());
    println!("{}", w.iter().skip(1).filter(|&&x| x > 1).count());
}
