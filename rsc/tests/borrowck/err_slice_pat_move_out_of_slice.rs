//@ milestone: M3
//@ expect: E0508
// Moving out of a slice behind a reference with a pattern.
struct T {
    v: i32,
}

fn first(s: &[T]) -> i32 {
    match *s {
        [t, ..] => t.v,
        [] => 0,
    }
}

fn main() {
    let a = [T { v: 4 }];
    println!("{}", first(&a));
}
