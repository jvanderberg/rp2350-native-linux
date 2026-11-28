// f32/f64 formatting: every power of two and its neighbours (where the
// rounding interval is asymmetric), random bit patterns, and ties.
fn rng(s: &mut u64) -> u64 {
    *s ^= *s >> 12; *s ^= *s << 25; *s ^= *s >> 27;
    s.wrapping_mul(0x2545F4914F6CDD1D)
}
fn main() {
    for k in -1074i32..=1023 {
        let b: u64 = if k < -1022 { 1u64 << (k + 1074) } else { ((k + 1023) as u64) << 52 };
        let x = f64::from_bits(b);
        println!("p64 {} {:?}", k, x);
    }
    for k in -149i32..=127 {
        let b: u32 = if k < -126 { 1u32 << (k + 149) } else { ((k + 127) as u32) << 23 };
        let (x, lo, hi) = (f32::from_bits(b), f32::from_bits(b - 1), f32::from_bits(b + 1));
        println!("p32 {} {:?} {:e} {:?} {:?}", k, x, x, lo, hi);
    }
    let mut s = 0x9E3779B97F4A7C15u64;
    for _ in 0..800 {
        let b = rng(&mut s);
        let x = f64::from_bits(b);
        println!("r64 {:016x} {:?} {:e}", b, x, x);
        let e = (b >> 52) & 0x7ff;
        if e > 1023 - 60 && e < 1023 + 60 { println!("d64 {} {:.3} {:.2e}", x, x, x); }
    }
    for _ in 0..800 {
        let b = (rng(&mut s) >> 32) as u32;
        let x = f32::from_bits(b);
        println!("r32 {:08x} {:?} {:e}", b, x, x);
        let e = (b >> 23) & 0xff;
        if e > 127 - 40 && e < 127 + 40 { println!("d32 {} {:.3} {:.2e}", x, x, x); }
    }
    let ties = [0.5f64, 1.5, 2.5, 0.125, 0.375, 0.05, 0.15, 0.25, 0.35, 1.005, 2.675, 1e23, 8.5, 9.5, 0.0625];
    for &t in ties.iter() {
        println!("t {:?} {:.0} {:.1} {:.2} {:.0e} {:.1e} {:.17e} {:.40}", t, t, t, t, t, t, t, t);
    }
    for &t in [0.1f32, 0.2, 1.0 / 3.0, 16777216.0, 16777217.0, 3.4028235e38, 1e-45, 7e-45].iter() {
        println!("t32 {:?} {} {:.10} {:e} {:.12e}", t, t, t, t, t);
    }
    println!("big {} {}", f64::MAX, -f64::MIN_POSITIVE);
    println!("prec {:.400}", 5e-324f64);
}
