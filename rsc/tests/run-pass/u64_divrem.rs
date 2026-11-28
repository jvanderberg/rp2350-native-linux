//@ milestone: M2
fn div(a: u64, b: u64) -> (u64, u64) {
    (a / b, a % b)
}

fn idiv(a: i64, b: i64) -> (i64, i64) {
    (a / b, a % b)
}

fn main() {
    let us = [u64::MAX, 0x1_0000_0000, 0xffff_ffff, 10_000_000_000_000_000_000, 1, 0];
    let ds = [1u64, 2, 3, 7, 0xffff_ffff, 0x1_0000_0000, 0x1_0000_0001, u64::MAX];
    for i in 0..us.len() {
        for j in 0..ds.len() {
            let (q, r) = div(us[i], ds[j]);
            println!("{} / {} = {} r {}", us[i], ds[j], q, r);
        }
    }
    let is = [i64::MAX, i64::MIN, -1, -1_000_000_000_007, 999_999_999_989];
    let js = [1i64, -1, 2, -3, 1_000_000_007, -4_294_967_296];
    for i in 0..is.len() {
        for j in 0..js.len() {
            if is[i] == i64::MIN && js[j] == -1 {
                continue;
            }
            let (q, r) = idiv(is[i], js[j]);
            println!("{} / {} = {} r {}", is[i], js[j], q, r);
        }
    }
}
