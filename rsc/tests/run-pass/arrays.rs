//@ milestone: M2
fn sum(a: &[i32]) -> i32 {
    let mut s = 0;
    for i in 0..a.len() {
        s += a[i];
    }
    s
}

fn main() {
    let a = [3, 1, 4, 1, 5, 9, 2, 6];
    println!("len {} sum {}", a.len(), sum(&a));
    let mut z = [0i64; 5];
    for i in 0..5 {
        z[i] = (i as i64) * 10;
    }
    println!("{} {} {}", z[0], z[2], z[4]);
    let mut grid = [[0u8; 4]; 3];
    for r in 0..3 {
        for c in 0..4 {
            grid[r][c] = (r * 4 + c) as u8;
        }
    }
    println!("{} {} {}", grid[0][0], grid[1][2], grid[2][3]);
    let copy = a;
    let mut b = a;
    b[0] = 100;
    println!("{} {} {}", a[0], copy[0], b[0]);
    let words = ["alpha", "beta", "gamma"];
    for i in 0..words.len() {
        println!("{}: {}", i, words[i]);
    }
    let bools = [true; 3];
    println!("{}", bools[2]);
}
