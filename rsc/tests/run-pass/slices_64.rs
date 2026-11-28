//@ milestone: M2
fn sum(xs: &[i64]) -> i64 {
    let mut s = 0;
    for i in 0..xs.len() {
        s += xs[i];
    }
    s
}

fn scale(xs: &mut [u64], k: u64) {
    for i in 0..xs.len() {
        xs[i] *= k;
    }
}

fn max_idx(xs: &[f64]) -> usize {
    let mut m = 0;
    for i in 1..xs.len() {
        if xs[i] > xs[m] {
            m = i;
        }
    }
    m
}

fn rev(xs: &mut [i16]) {
    let n = xs.len();
    for i in 0..n / 2 {
        let t = xs[i];
        xs[i] = xs[n - 1 - i];
        xs[n - 1 - i] = t;
    }
}

fn main() {
    let a = [1i64 << 40, -(1 << 39), 7, -7, i64::MAX / 4];
    println!("{} {} {}", sum(&a), sum(&a[1..]), sum(&a[..2]));
    println!("{}", sum(&a[2..4]));
    let mut b = [1u64, 2, 3, 0x1_0000_0000, 5];
    scale(&mut b, 3);
    scale(&mut b[1..3], 1 << 31);
    println!("{:?}", b);
    let c = [0.5, -1.0, 9.75, 9.5, 2.0];
    println!("{} {}", max_idx(&c), max_idx(&c[3..]));
    let mut d = [1i16, -2, 3, -4, 5, -6, 7];
    rev(&mut d);
    println!("{:?}", d);
    rev(&mut d[2..5]);
    println!("{:?}", d);
    let e: [u8; 0] = [];
    println!("{} {}", e.len(), sum(&[]));
    let m = [[1u64, 2, 3], [4, 5, 6]];
    let row = &m[1];
    println!("{} {}", row[2], m[0][1] + row.len() as u64);
}
