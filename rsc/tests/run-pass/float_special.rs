//@ milestone: M2
fn div(a: f64, b: f64) -> f64 {
    a / b
}

fn rel(a: f64, b: f64) -> u32 {
    let mut f = 0;
    if a < b { f |= 1; }
    if a <= b { f |= 2; }
    if a > b { f |= 4; }
    if a >= b { f |= 8; }
    if a == b { f |= 16; }
    if a != b { f |= 32; }
    f
}

fn main() {
    let inf = div(1.0, 0.0);
    let ninf = div(-1.0, 0.0);
    let nan = div(0.0, 0.0);
    let nz = div(-1.0, inf);
    println!("{} {} {} {}", inf, ninf, nan, nz);
    println!("{} {} {}", inf + ninf, inf * 0.0, inf - inf);
    println!("{} {} {}", inf * -2.0, 1.0 / ninf, nz * nz);
    let vs = [0.0, nz, 1.0, -1.0, inf, ninf, nan, f64::MAX, f64::MIN_POSITIVE];
    for i in 0..vs.len() {
        let mut line = 0u64;
        for j in 0..vs.len() {
            line = line * 64 + rel(vs[i], vs[j]) as u64;
        }
        println!("{} {}", vs[i], line % 1_000_000_007);
    }
    println!("{}", nan == nan);
    println!("{}", nan != nan);
    println!("{}", !(nan < 1.0) && !(nan >= 1.0));
    println!("{}", 0.0 == nz);
    println!("{}", f64::MAX * 2.0);
    println!("{}", f64::MIN_POSITIVE / 4.0);
    println!("{}", -f64::MAX - f64::MAX);
    println!("{:?} {:?}", nz, -nan);
    let mut x = 1.0f64;
    let mut n = 0;
    while x != 0.0 {
        x /= 2.0;
        n += 1;
    }
    println!("{}", n);
}
