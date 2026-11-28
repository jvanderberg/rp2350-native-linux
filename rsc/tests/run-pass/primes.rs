//@ milestone: M1
fn is_prime(n: i32) -> bool {
    if n < 2 {
        return false;
    }
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 1;
    }
    true
}

fn main() {
    let mut count = 0;
    let mut n = 0;
    while n < 100 {
        if is_prime(n) {
            print!("{} ", n);
            count += 1;
        }
        n += 1;
    }
    println!();
    println!("{} primes below 100", count);
    let mut big = 0;
    let mut m = 2;
    while m < 20000 {
        if is_prime(m) {
            big += 1;
        }
        m += 1;
    }
    println!("{} primes below 20000", big);
}
