// wrong-output (std): Zip pulls one more item from its first iterator after the second ends,
// where rustc's doesn't when both are TrustedRandomAccess (ranges, slice iter(), a Copy Vec's
// into_iter(), and map, enumerate, skip, zip, copied of those): rustc prints fx 1..3 then
// "c 3"; rsc prints fx 1..4 then "c 3". The same through next(), nth, last, fold and
// count. With a filter on either side (not TrustedRandomAccess) rustc pulls the extra item
// too, and rsc agrees; zip(..).rev() agrees as well.
fn main() {
    println!("c {:?}", (1u32..8).map(|x| { println!("fx {}", x); x }).zip(10u32..13).count());
}
