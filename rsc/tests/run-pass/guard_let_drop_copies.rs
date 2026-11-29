//@ milestone: M5
// A guard's `let` of a Drop value, in a range arm that later arms split
// into segments: every copy of the guard drops its value, every time it
// runs, as rustc's single guard does.
struct Noisy(u32);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("  drop {}", self.0);
    }
}

fn f(x: u32) -> u32 {
    let mut n = 0;
    for i in 0..2 {
        match x {
            10..=100 if { let d = Noisy(x * 10 + i); d.0 % 2 == 0 } => n += 1,
            50..=60 => n += 10,
            70 => n += 100,
            _ => n += 1000,
        }
    }
    n
}

fn main() {
    let xs = [20u32, 55, 70, 90, 5];
    for k in 0..xs.len() {
        println!("f({}) = {}", xs[k], f(xs[k]));
    }
}
