//@ milestone: M2
fn fill(n: usize) {
    let mut a = [0u8; 8];
    let mut i = 0;
    while i < n {
        a[i] = i as u8;
        i += 1;
    }
    println!("{}", a[7]);
}

fn main() {
    fill(8);
    fill(9);
}
