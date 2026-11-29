// False reject: a match guard with a `let` in a block, inside a loop, when a
// later arm's pattern overlaps the guarded one: rsc says E0384 "cannot
// assign twice to immutable variable" (at the guard's `b`); rustc accepts
// and prints 6. Without the loop, or with a later arm that can't overlap
// (200), rsc accepts. At run time the guard is evaluated once, as rustc does.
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
    println!("{}", f(60));
}
