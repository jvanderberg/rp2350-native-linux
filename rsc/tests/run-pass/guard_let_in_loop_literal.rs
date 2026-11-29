//@ milestone: M2
// The same with a later literal arm inside the guarded range.
fn f(a1: u32) -> u32 {
    let mut n = 0;
    for k in 0..3 {
        match a1 {
            10..=100 if { let b: u32 = k; b } != 1 => n += 1,
            70 => n += 20,
            _ => n += 300,
        }
    }
    n
}

fn main() {
    println!("{} {} {} {}", f(70), f(69), f(71), f(5));
}
