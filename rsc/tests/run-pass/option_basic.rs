//@ milestone: M2
fn find(a: &[i32], x: i32) -> Option<usize> {
    for i in 0..a.len() {
        if a[i] == x {
            return Some(i);
        }
    }
    None
}

fn half(n: i32) -> Option<i32> {
    if n % 2 == 0 { Some(n / 2) } else { None }
}

fn show(o: Option<usize>) {
    match o {
        Some(i) => println!("found at {}", i),
        None => println!("not found"),
    }
}

fn main() {
    let a = [4, 8, 15, 16, 23, 42];
    show(find(&a, 15));
    show(find(&a, 99));
    if let Some(i) = find(&a, 42) {
        println!("42 is at {}", i);
    }
    if let None = find(&a, 7) {
        println!("no 7");
    }
    let mut n = 96;
    while let Some(h) = half(n) {
        print!("{} ", h);
        n = h;
    }
    println!();
    let x = match half(10) {
        Some(v) if v > 3 => v * 100,
        Some(v) => v,
        None => -1,
    };
    println!("{}", x);
    let nested: Option<Option<i32>> = Some(None);
    match nested {
        Some(Some(v)) => println!("value {}", v),
        Some(None) => println!("inner none"),
        None => println!("outer none"),
    }
}
