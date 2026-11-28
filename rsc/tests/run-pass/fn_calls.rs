//@ milestone: M1
fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn square(x: i32) -> i32 {
    x * x
}

fn factorial(n: i32) -> i32 {
    if n <= 1 { 1 } else { n * factorial(n - 1) }
}

fn fib(n: i32) -> i32 {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

fn many(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) -> i32 {
    a - b + c - d + e - f
}

fn say(s: &str) {
    println!("say: {}", s);
}

fn main() {
    println!("{}", add(2, square(3)));
    println!("{}", factorial(10));
    println!("{}", fib(20));
    println!("{}", many(100, 1, 20, 2, 300, 3));
    say("hi");
    say("there");
}
