//@ milestone: M2
// A match guard whose block declares a `let`, in a `for` loop, with a later
// arm overlapping the guarded range: rsc lowers the guard once per range
// segment, and each copy needs its own StorageLive/StorageDead (the
// fuzzer's rsc-reject-guard-let-in-loop: a false E0384).
fn f(a1: u32) -> u32 {
    let mut n = 0;
    for _ in 0..2 {
        match a1 {
            10..=100 if { let b: i32 = 42; b } > 3 => n += 1,
            50..=60 => n += 2,
            _ => n += 3,
        }
    }
    n
}

fn main() {
    println!("{} {} {} {} {}", f(60), f(5), f(10), f(99), f(200));
}
