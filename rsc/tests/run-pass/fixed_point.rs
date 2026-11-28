//@ milestone: M2
const ONE: i64 = 1 << 16;

fn fmul(a: i64, b: i64) -> i64 {
    (a * b) >> 16
}

fn fdiv(a: i64, b: i64) -> i64 {
    (a << 16) / b
}

fn to_f(a: i64) -> f64 {
    a as f64 / ONE as f64
}

fn sin_approx(x: i64) -> i64 {
    let x2 = fmul(x, x);
    let x3 = fmul(x2, x);
    let x5 = fmul(x3, x2);
    let x7 = fmul(x5, x2);
    x - x3 / 6 + x5 / 120 - x7 / 5040
}

fn mandel(cx: i64, cy: i64) -> u32 {
    let mut x: i64 = 0;
    let mut y: i64 = 0;
    let mut n = 0;
    while n < 50 {
        let xx = fmul(x, x);
        let yy = fmul(y, y);
        if xx + yy > 4 * ONE {
            break;
        }
        let xy = fmul(x, y);
        x = xx - yy + cx;
        y = 2 * xy + cy;
        n += 1;
    }
    n
}

fn main() {
    println!("{} {}", to_f(fmul(3 * ONE / 2, -5 * ONE / 4)), to_f(fdiv(ONE, 3)));
    for i in 0..7 {
        let x = i * ONE / 4;
        println!("{} {:.4}", to_f(x), to_f(sin_approx(x)));
    }
    let mut y = -ONE;
    while y <= ONE {
        let mut x = -2 * ONE;
        while x <= ONE / 2 {
            let n = mandel(x, y);
            print!("{}", if n >= 50 { "#" } else if n > 8 { "+" } else if n > 3 { "." } else { " " });
            x += ONE / 16;
        }
        println!();
        y += ONE / 8;
    }
}
