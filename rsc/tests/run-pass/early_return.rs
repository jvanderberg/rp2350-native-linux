//@ milestone: M1
fn find_divisor(n: i32) -> i32 {
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            return d;
        }
        d += 1;
    }
    n
}

fn check(x: i32) -> &'static str {
    if x < 0 {
        return "negative";
    }
    let mut i = 0;
    loop {
        if i == x {
            return "small";
        }
        if i > 10 {
            return "large";
        }
        i += 1;
    }
}

fn main() {
    println!("{} {} {}", find_divisor(91), find_divisor(97), find_divisor(1001));
    println!("{} {} {}", check(-1), check(5), check(50));
}
