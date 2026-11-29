//@ milestone: M2
// The same with `loop` and a guard that can fail, so every segment's copy
// of the guard runs.
fn f(a1: u32, lim: i32) -> u32 {
    let mut n = 0;
    let mut i = 0;
    loop {
        if i == 3 {
            break;
        }
        i += 1;
        match a1 {
            10..=100 if { let b: i32 = i * 10; b } > lim => n += 1,
            50..=60 => n += 10,
            _ => n += 100,
        }
    }
    n
}

fn main() {
    println!("{} {} {}", f(55, 15), f(20, 15), f(70, 35));
    println!("{} {}", f(5, 0), f(55, 100));
}
