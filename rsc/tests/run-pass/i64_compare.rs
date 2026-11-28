//@ milestone: M2
fn cmp_u(a: u64, b: u64) -> i32 {
    if a < b { -1 } else if a > b { 1 } else { 0 }
}

fn cmp_i(a: i64, b: i64) -> i32 {
    if a < b { -1 } else if a > b { 1 } else { 0 }
}

fn flags(a: i64, b: i64) -> u32 {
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
    let vs = [0i64, 1, -1, 0xffff_ffff, 0x1_0000_0000, -0x1_0000_0000, -0xffff_ffff, i64::MAX, i64::MIN, 0x7fff_ffff, -0x8000_0000];
    for i in 0..vs.len() {
        let mut line = 0u64;
        for j in 0..vs.len() {
            line = line * 3 + (cmp_i(vs[i], vs[j]) + 1) as u64;
            line = line * 3 + (cmp_u(vs[i] as u64, vs[j] as u64) + 1) as u64;
        }
        println!("{} {}", vs[i], line);
    }
    println!("{} {} {}", flags(1, 2), flags(-1, 1), flags(0x1_0000_0000, 0xffff_ffff));
    println!("{} {}", flags(i64::MIN, i64::MIN), flags(-0x1_0000_0000, -0xffff_ffff));
    let mut mx: i64 = i64::MIN;
    let mut mn: u64 = u64::MAX;
    for i in 0..vs.len() {
        if vs[i] > mx { mx = vs[i]; }
        if (vs[i] as u64) < mn { mn = vs[i] as u64; }
    }
    println!("{} {}", mx, mn);
}
