//@ milestone: M1
fn steps(mut n: i32) -> i32 {
    let mut s = 0;
    while n != 1 {
        if n % 2 == 0 {
            n = n / 2;
        } else {
            n = 3 * n + 1;
        }
        s += 1;
    }
    s
}

fn main() {
    let mut best = 0;
    let mut best_n = 0;
    let mut n = 1;
    while n < 1000 {
        let s = steps(n);
        if s > best {
            best = s;
            best_n = n;
        }
        n += 1;
    }
    println!("longest below 1000: {} with {} steps", best_n, best);
    println!("27 takes {}", steps(27));
}
