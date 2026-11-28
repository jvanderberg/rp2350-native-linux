//@ milestone: M2
fn get(a: &[i32], i: usize) -> i32 {
    a[i]
}

fn main() {
    let a = [10, 20, 30, 40];
    println!("{}", get(&a, 3));
    println!("{}", get(&a, 4));
}
