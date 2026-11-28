//@ milestone: M2
fn classify(n: i32) -> &'static str {
    match n {
        0 => "zero",
        1 | 2 | 3 => "small",
        x if x < 0 => "negative",
        x if x % 2 == 0 => "even",
        _ => "odd",
    }
}

fn pair(p: (i32, i32)) -> &'static str {
    match p {
        (0, 0) => "origin",
        (x, 0) if x > 0 => "positive x axis",
        (_, 0) => "negative x axis",
        (0, _) => "y axis",
        (x, y) if x == y => "diagonal",
        _ => "elsewhere",
    }
}

fn main() {
    let tests = [0, 2, -5, 10, 11];
    for i in 0..tests.len() {
        println!("{} {}", tests[i], classify(tests[i]));
    }
    println!("{}", pair((0, 0)));
    println!("{}", pair((4, 0)));
    println!("{}", pair((-4, 0)));
    println!("{}", pair((0, 9)));
    println!("{}", pair((7, 7)));
    println!("{}", pair((1, 2)));
    let v = 5;
    let r = match v {
        n @ 1..=9 => n * 10,
        n => n,
    };
    println!("{}", r);
    let b = true;
    let s = match b {
        true => "yes",
        false => "no",
    };
    println!("{}", s);
}
