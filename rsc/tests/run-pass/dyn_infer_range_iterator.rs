//@ milestone: M6
// G122 (fuzz found/rsc-crash-dyn-infer-var, repro.rs): a range and std
// adapters, their item types inferred, as `dyn Iterator`; the vtable's
// `next` is an instance of a std generic that nothing else names.
fn evens(n: u32) -> Box<dyn Iterator<Item = u32>> {
    Box::new((0..n).filter(|x| x % 2 == 0)) as Box<dyn Iterator<Item = u32>>
}
fn boxed<I: Iterator<Item = u32> + 'static>(i: I) -> Box<dyn Iterator<Item = u32>> {
    Box::new(i)
}
fn main() {
    let mut r = 0..3u32;
    let b: &mut dyn Iterator<Item = u32> = &mut r;
    println!("{:?}", b.next());
    // (by `next`: collect on the Box waits for std's Box<I: Iterator> impl)
    let mut e = evens(7);
    let mut v = Vec::new();
    while let Some(x) = e.next() {
        v.push(x);
    }
    let mut f = (0..9u32).map(|x| x * 3).skip(1);
    let g: &mut dyn Iterator<Item = u32> = &mut f;
    let mut h = boxed(5..7u32);
    println!("{:?} {:?} {:?} {:?} {:?}", v, b.next(), g.next(), h.next(), h.next());
}
