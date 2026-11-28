//@ milestone: M1
fn sign(n: i32) -> i32 {
    if n < 0 {
        -1
    } else if n == 0 {
        0
    } else {
        1
    }
}

fn describe(n: i32) -> &'static str {
    if n % 15 == 0 {
        "both"
    } else if n % 3 == 0 {
        "three"
    } else if n % 5 == 0 {
        "five"
    } else {
        "neither"
    }
}

fn main() {
    println!("{} {} {}", sign(-9), sign(0), sign(42));
    let mut i = 1;
    while i <= 15 {
        println!("{} {}", i, describe(i));
        i += 7;
    }
    let big = if sign(3) > 0 { 100 } else { 200 };
    println!("{}", big + if true { 1 } else { 2 });
}
