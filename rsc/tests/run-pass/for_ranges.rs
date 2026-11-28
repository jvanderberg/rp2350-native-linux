//@ milestone: M2
fn main() {
    for i in 0..5 {
        print!("{} ", i);
    }
    println!();
    for i in 3..=6 {
        print!("{} ", i);
    }
    println!();
    for _ in 5..5 {
        println!("never");
    }
    for _ in 5..=4 {
        println!("never");
    }
    let mut total: i64 = 0;
    for i in 0..100000 {
        total += i;
    }
    println!("{}", total);
    let n = 4;
    for i in 1..n {
        for j in i..n {
            print!("({},{})", i, j);
        }
    }
    println!();
    for c in b'a'..=b'e' {
        print!("{}", c as char);
    }
    println!();
    let mut last = 0;
    for i in 0..10 {
        if i == 7 {
            break;
        }
        if i % 2 == 0 {
            continue;
        }
        last = i;
    }
    println!("last {}", last);
    for i in -3i32..0 {
        print!("{} ", i);
    }
    println!();
}
