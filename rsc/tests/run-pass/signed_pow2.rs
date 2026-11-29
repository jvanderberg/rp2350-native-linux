//@ milestone: M4
// Signed `/` and `%` by a constant power of two: rsc's LIR shifts (biased
// toward zero for a negative dividend) instead of dividing, and a
// remainder only compared with 0 is a mask. Every 2^k of i8, i16 and i32,
// with dividends at the rounding edges: +-2^k +-1, MIN, MAX, -1, 0;
// every i16 and i8 dividend by every 2^k, hashed.

fn i8_ops(x: i8) {
    println!("i8 {}: {} {} {} {} {} {}", x, x / 2, x / 4, x / 8, x / 16, x / 32, x / 64);
    println!("  % {} {} {} {} {} {}", x % 2, x % 4, x % 8, x % 16, x % 32, x % 64);
    println!("  0? {} {} {} {}", x % 2 == 0, x % 8 != 0, x % 64 == 0, x % i8::MIN == 0);
}

fn i16_ops(x: i16) {
    println!("i16 {}: {} {} {} {} {}", x, x / 2, x / 4, x / 128, x / 256, x / 16384);
    println!("  % {} {} {} {} {}", x % 2, x % 4, x % 128, x % 256, x % 16384);
    println!("  0? {} {} {}", x % 4 == 0, x % 256 != 0, x % 16384 == 0);
}

fn i32_ops(x: i32) {
    println!("i32 {}: {} {} {} {} {} {}", x, x / 2, x / 4, x / 8, x / 1024, x / 65536, x / 1073741824);
    println!("  % {} {} {} {} {} {}", x % 2, x % 4, x % 8, x % 1024, x % 65536, x % 1073741824);
    println!("  MIN {} {}", x / i32::MIN, x % i32::MIN);
    println!("  0? {} {} {} {}", x % 2 == 0, x % 16 != 0, x % 1073741824 == 0, x % i32::MIN == 0);
    let r = x % 8;
    let kind = match x % 2 {
        0 => "even",
        _ => "odd",
    };
    // a remainder compared with 0 and used for its value
    println!("  {} {} {}", kind, r == 0, r);
}

fn every_k(x: i32) -> i32 {
    let mut h = 0i32;
    h = h ^ (x / 2) ^ (x % 2);
    h = h ^ (x / 4) ^ (x % 4);
    h = h ^ (x / 8) ^ (x % 8);
    h = h ^ (x / 16) ^ (x % 16);
    h = h ^ (x / 32) ^ (x % 32);
    h = h ^ (x / 64) ^ (x % 64);
    h = h ^ (x / 128) ^ (x % 128);
    h = h ^ (x / 256) ^ (x % 256);
    h = h ^ (x / 512) ^ (x % 512);
    h = h ^ (x / 2048) ^ (x % 2048);
    h = h ^ (x / 4096) ^ (x % 4096);
    h = h ^ (x / 8192) ^ (x % 8192);
    h = h ^ (x / 32768) ^ (x % 32768);
    h = h ^ (x / 131072) ^ (x % 131072);
    h = h ^ (x / 262144) ^ (x % 262144);
    h = h ^ (x / 524288) ^ (x % 524288);
    h = h ^ (x / 1048576) ^ (x % 1048576);
    h = h ^ (x / 2097152) ^ (x % 2097152);
    h = h ^ (x / 4194304) ^ (x % 4194304);
    h = h ^ (x / 8388608) ^ (x % 8388608);
    h = h ^ (x / 16777216) ^ (x % 16777216);
    h = h ^ (x / 33554432) ^ (x % 33554432);
    h = h ^ (x / 67108864) ^ (x % 67108864);
    h = h ^ (x / 134217728) ^ (x % 134217728);
    h = h ^ (x / 268435456) ^ (x % 268435456);
    h = h ^ (x / 536870912) ^ (x % 536870912);
    h
}

fn mix(h: u32, v: i32) -> u32 {
    (h << 5) ^ (h >> 27) ^ (v as u32)
}

// every i16 dividend, every 2^k
fn all_k16(x: i16, h: u32) -> u32 {
    let mut h = h;
    h = mix(h, (x / 2) as i32);
    h = mix(h, (x % 2) as i32);
    h = mix(h, (x % 2 == 0) as i32);
    h = mix(h, (x / 4) as i32);
    h = mix(h, (x % 4) as i32);
    h = mix(h, (x % 4 == 0) as i32);
    h = mix(h, (x / 8) as i32);
    h = mix(h, (x % 8) as i32);
    h = mix(h, (x % 8 == 0) as i32);
    h = mix(h, (x / 16) as i32);
    h = mix(h, (x % 16) as i32);
    h = mix(h, (x % 16 == 0) as i32);
    h = mix(h, (x / 32) as i32);
    h = mix(h, (x % 32) as i32);
    h = mix(h, (x % 32 == 0) as i32);
    h = mix(h, (x / 64) as i32);
    h = mix(h, (x % 64) as i32);
    h = mix(h, (x % 64 == 0) as i32);
    h = mix(h, (x / 128) as i32);
    h = mix(h, (x % 128) as i32);
    h = mix(h, (x % 128 == 0) as i32);
    h = mix(h, (x / 256) as i32);
    h = mix(h, (x % 256) as i32);
    h = mix(h, (x % 256 == 0) as i32);
    h = mix(h, (x / 512) as i32);
    h = mix(h, (x % 512) as i32);
    h = mix(h, (x % 512 == 0) as i32);
    h = mix(h, (x / 1024) as i32);
    h = mix(h, (x % 1024) as i32);
    h = mix(h, (x % 1024 == 0) as i32);
    h = mix(h, (x / 2048) as i32);
    h = mix(h, (x % 2048) as i32);
    h = mix(h, (x % 2048 == 0) as i32);
    h = mix(h, (x / 4096) as i32);
    h = mix(h, (x % 4096) as i32);
    h = mix(h, (x % 4096 == 0) as i32);
    h = mix(h, (x / 8192) as i32);
    h = mix(h, (x % 8192) as i32);
    h = mix(h, (x % 8192 == 0) as i32);
    h = mix(h, (x / 16384) as i32);
    h = mix(h, (x % 16384) as i32);
    h = mix(h, (x % 16384 == 0) as i32);
    h
}

// every i8 dividend, every 2^k
fn all_k8(x: i8, h: u32) -> u32 {
    let mut h = h;
    h = mix(h, (x / 2) as i32);
    h = mix(h, (x % 2) as i32);
    h = mix(h, (x % 2 != 0) as i32);
    h = mix(h, (x / 4) as i32);
    h = mix(h, (x % 4) as i32);
    h = mix(h, (x % 4 != 0) as i32);
    h = mix(h, (x / 8) as i32);
    h = mix(h, (x % 8) as i32);
    h = mix(h, (x % 8 != 0) as i32);
    h = mix(h, (x / 16) as i32);
    h = mix(h, (x % 16) as i32);
    h = mix(h, (x % 16 != 0) as i32);
    h = mix(h, (x / 32) as i32);
    h = mix(h, (x % 32) as i32);
    h = mix(h, (x % 32 != 0) as i32);
    h = mix(h, (x / 64) as i32);
    h = mix(h, (x % 64) as i32);
    h = mix(h, (x % 64 != 0) as i32);
    h
}

fn main() {
    let a8 = [i8::MIN, -127, -65, -64, -63, -33, -32, -31, -17, -16, -15, -9, -8, -7, -5, -4, -3, -2, -1, 0, 1, 2, 3, 7, 8, 9, 63, 64, 65, 126, i8::MAX];
    for i in 0..a8.len() {
        i8_ops(a8[i]);
    }
    let a16 = [i16::MIN, -32767, -16385, -16384, -16383, -257, -256, -255, -129, -128, -127, -5, -4, -3, -2, -1, 0, 1, 3, 4, 255, 256, 16384, i16::MAX];
    for i in 0..a16.len() {
        i16_ops(a16[i]);
    }
    let a32 = [
        i32::MIN, -2147483647, -1073741825, -1073741824, -1073741823, -65537, -65536, -65535, -1025, -1024, -1023, -17, -16, -15,
        -9, -8, -7, -5, -4, -3, -2, -1, 0, 1, 2, 3, 7, 8, 9, 1023, 1024, 65536, 1073741824, 2147483646, i32::MAX,
    ];
    for i in 0..a32.len() {
        i32_ops(a32[i]);
    }
    let mut h = 0i32;
    let mut x = -2147483647i32;
    let mut i = 0;
    while i < 3000 {
        h = h ^ every_k(x) ^ every_k(-x) ^ every_k(x / 7);
        x = x / 3 * 2 + 12345 + i;
        i += 1;
    }
    println!("every k: {}", h);
    let mut h = 0u32;
    let mut x = i16::MIN;
    loop {
        h = all_k16(x, h);
        if x == i16::MAX {
            break;
        }
        x += 1;
    }
    println!("all i16: {}", h);
    let mut h = 0u32;
    let mut x = i8::MIN;
    loop {
        h = all_k8(x, h);
        if x == i8::MAX {
            break;
        }
        x += 1;
    }
    println!("all i8: {}", h);
}
