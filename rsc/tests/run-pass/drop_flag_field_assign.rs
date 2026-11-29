//@ milestone: M5
// A field of a Drop value assigned, then the value moved on one branch:
// the other branch still drops it (from the fuzzer: rsc lost the drop).
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn f(c: bool) {
    let mut v = D(1);
    v.0 = 5;
    if c {
        drop(v);
    }
    println!("end f");
}

fn main() {
    f(false);
    f(true);
}
