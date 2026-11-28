//@ milestone: M3
//@ expect: accept
// Borrows of constant expressions are promoted to 'static: arithmetic on
// literals (through the overflow check), arrays, enum and struct literals.
struct S {
    v: i32,
}

fn sum() -> &'static i32 {
    &(1 + 2)
}

fn arr() -> &'static [i32; 3] {
    &[1, 2, 3]
}

fn opt() -> &'static Option<i32> {
    &Some(4)
}

fn lit() -> &'static S {
    &S { v: 7 }
}

fn main() {
    let r;
    {
        r = &(2 * 3);
    }
    println!("{} {} {:?} {} {}", sum(), arr()[1], opt(), lit().v, r);
}
