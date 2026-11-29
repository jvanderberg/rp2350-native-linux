// From tests/run-pass/collatz.rs: the longest chain below 30,000.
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
    let mut total = 0;
    let mut n = 1;
    while n < 30000 {
        let s = steps(n);
        total += s;
        if s > best {
            best = s;
            best_n = n;
        }
        n += 1;
    }
    println!("collatz: {} with {} steps, {} in all", best_n, best, total);
}
