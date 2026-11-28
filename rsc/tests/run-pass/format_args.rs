//@ milestone: M2
fn main() {
    let name = "world";
    let n = 3;
    println!("{0} {1} {0}", "a", "b");
    println!("{x} and {y}", x = 1, y = 2);
    println!("hello {name}, n = {n}");
    println!("{n:>4} {name:?}");
    println!("{{}} {{{}}}", n);
    println!("{} {} {}", n, n + 1, n * 2);
    println!("{0:?} {0}", "q\"");
    let s = format_two(5, 6);
    println!("{}", s);
}

fn format_two(a: i32, b: i32) -> i32 {
    println!("{a}+{b}={}", a + b);
    a * b
}
