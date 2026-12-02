//@ milestone: M6
//@ std-lite: oracle-only
// G254 (pulse-rs port): std::slice::from_mut and from_ref.
// pulse-rs: one counter passed to a fn that fills a slice of them.
fn fill(out: &mut [u64]) -> usize {
    for (i, x) in out.iter_mut().enumerate() {
        *x = 10 + i as u64;
    }
    out.len()
}
fn main() {
    let mut ctxt = 0u64;
    let n = fill(std::slice::from_mut(&mut ctxt));
    println!("{} {}", n, ctxt);
    let one = std::slice::from_ref(&ctxt);
    println!("{:?}", one);
}
