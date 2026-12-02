//@ rank: 1
//@ item: _, | alternatives, ranges 1..=5
//@ src: Book 6.2, 18.3
fn classify(x: i32) -> &'static str {
    match x {
        0 => "zero",
        1 | 2 => "one or two",
        3..=9 => "single digit",
        i32::MIN..=-1 => "negative",
        _ => "big",
    }
}
fn main() {
    for x in [0, 2, 5, -4, 100] {
        println!("{x}: {}", classify(x));
    }
}
