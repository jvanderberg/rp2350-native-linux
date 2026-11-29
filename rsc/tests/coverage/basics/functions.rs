//@ rank: 1
//@ item: params, return values, expression bodies, early return
//@ src: Book 3.3
fn add(a: i32, b: i32) -> i32 {
    a + b
}
fn sign(x: i32) -> &'static str {
    if x < 0 {
        return "negative";
    }
    if x == 0 { "zero" } else { "positive" }
}
fn print_it(v: i64) {
    println!("value {v}");
}
fn main() {
    println!("{}", add(2, 3));
    println!("{} {} {}", sign(-2), sign(0), sign(9));
    print_it(42);
}
