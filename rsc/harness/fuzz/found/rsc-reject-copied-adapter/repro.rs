// rsc-reject (sema or std): the result of copied() or cloned() takes no further adapter, for
// loop, next() or by_ref(): its type stays `Copied<_>`; rsc: error[E0599]: no method named
// `count` found for `Take<_>` in the current scope (line 8). Other chains give "type
// annotations needed". A consumer directly on it (w.iter().copied().count(), .sum(), ..)
// works, and so does .map(|y: &u64| *y) in its place.
fn main() {
    let w: Vec<u64> = vec![1, 2, 3];
    println!("{}", w.iter().copied().take(2).count());
}
