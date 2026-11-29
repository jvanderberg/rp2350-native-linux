//@ milestone: M6
// G50 on the target: 400 generated decimal strings (1 to 22 digits, a
// dot, an exponent from -340 to 340) parsed as f64 and f32, printed.
fn main() {
    let mut r: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut line = String::new();
    for k in 0..400 {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let nd = 1 + (r >> 59) as usize % 22;
        let dot = (r >> 50) as usize % (nd + 1);
        let mut w = r;
        let mut s = String::new();
        for i in 0..nd {
            if i == dot {
                s.push('.');
            }
            s.push((b'0' + (w % 10) as u8) as char);
            w /= 10;
        }
        let e = (r >> 32) as i64 % 681 - 340;
        s.push_str(&format!("e{}", e));
        let a: f64 = s.parse().unwrap();
        let b: f32 = s.parse().unwrap();
        line.push_str(&format!("{:?} {:?}; ", a, b));
        if k % 4 == 3 {
            println!("{}", line);
            line.clear();
        }
    }
}
