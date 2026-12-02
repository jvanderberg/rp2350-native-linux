//@ milestone: M1
fn gcd(a: i32, b: i32) -> i32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn is_even(n: i32) -> bool {
    if n == 0 { true } else { is_odd(n - 1) }
}

fn is_odd(n: i32) -> bool {
    if n == 0 { false } else { is_even(n - 1) }
}

fn ackermann(m: i32, n: i32) -> i32 {
    if m == 0 {
        n + 1
    } else if n == 0 {
        ackermann(m - 1, 1)
    } else {
        ackermann(m - 1, ackermann(m, n - 1))
    }
}

fn hanoi(n: i32, from: i32, to: i32, via: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    let a = hanoi(n - 1, from, via, to);
    if n == 3 {
        println!("move disk 3 from {} to {}", from, to);
    }
    a + 1 + hanoi(n - 1, via, to, from)
}

fn main() {
    println!("{} {} {}", gcd(48, 18), gcd(17, 5), gcd(0, 9));
    println!("{} {}", is_even(10), is_odd(7));
    println!("{}", ackermann(2, 3));
    println!("moves: {}", hanoi(5, 1, 3, 2));
}
