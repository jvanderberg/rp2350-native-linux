//@ milestone: M2
struct Mat {
    m: [[f64; 3]; 3],
    tag: u8,
}

struct Wide {
    a: u64,
    b: [i32; 20],
    c: i8,
}

fn det(x: Mat) -> f64 {
    let m = x.m;
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn after(a: i32, b: i32, c: i32, d: i32, x: Mat, e: u64, w: Wide, f: i8) -> f64 {
    let mut s = (a + b + c + d) as f64 + e as f64 + f as f64 + x.tag as f64;
    s += det(x);
    for i in 0..w.b.len() {
        s += w.b[i] as f64;
    }
    s + w.a as f64 + w.c as f64
}

fn mid(a: u8, w: Wide, b: u8) -> Wide {
    let mut r = w;
    r.a += a as u64;
    r.c = b as i8;
    r.b[19] = r.b[0] + r.b[1];
    r
}

fn sum_w(w: &Wide) -> i64 {
    let mut s = w.a as i64 + w.c as i64;
    for i in 0..w.b.len() {
        s += w.b[i] as i64;
    }
    s
}

fn main() {
    let x = Mat { m: [[2.0, 0.0, 1.0], [1.0, 3.0, 2.0], [1.0, 1.0, 1.0]], tag: 9 };
    let mut b = [0i32; 20];
    for i in 0..20 {
        b[i] = i as i32 * i as i32 - 50;
    }
    let w = Wide { a: 1 << 40, b: b, c: -5 };
    println!("{}", after(1, 2, 3, 4, x, 1 << 33, w, -1));
    let w2 = mid(7, Wide { a: 3, b: b, c: 0 }, 200);
    println!("{} {} {}", sum_w(&w2), w2.c, w2.b[19]);
    let w3 = mid(1, mid(2, mid(3, w2, 4), 5), 6);
    println!("{} {}", sum_w(&w3), w3.a);
}
