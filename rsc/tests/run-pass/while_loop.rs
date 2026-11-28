//@ milestone: M1
fn main() {
    let mut sum = 0;
    let mut i = 1;
    while i <= 100 {
        sum += i;
        i += 1;
    }
    println!("sum 1..100 = {}", sum);
    let mut n = 10;
    while n > 0 {
        print!("{} ", n);
        n -= 3;
    }
    println!();
    let mut evens = 0;
    let mut k = 0;
    while k < 50 {
        k += 1;
        if k % 2 == 1 {
            continue;
        }
        evens += 1;
        if k >= 40 {
            break;
        }
    }
    println!("evens = {}, k = {}", evens, k);
}
