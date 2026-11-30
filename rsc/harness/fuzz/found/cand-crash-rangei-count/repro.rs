// cand-crash (std: a timeout): count() of a Range or RangeInclusive steps through every
// item in std-lite; core's is O(1) (Step::steps_between). rustc prints 3867725209 at once;
// rsc runs past the 10 s timeout under qemu (status 124). Seen with usize and i64 spans of
// about 4e9 from `a..=b` as a value (--m7, 61fafed). RangeInclusive::last and Range::nth
// time out the same way.
#[inline(never)]
fn id<T>(x: T) -> T { x }
fn main() {
    let r = id(2usize)..=id(3867725210usize);
    println!("{}", r.clone().count());
    println!("{}", (id(1u32)..id(4000000000u32)).count());
}
