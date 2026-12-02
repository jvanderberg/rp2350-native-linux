//@ milestone: M2
fn classify(x: u64) -> &'static str {
    match x {
        0 => "zero",
        1..=9 => "digit",
        10..=0xffff_ffff => "u32",
        0x1_0000_0000 => "2^32",
        0x1_0000_0001..=0xffff_ffff_ffff => "48-bit",
        u64::MAX => "max",
        _ => "huge",
    }
}

fn sign(x: i64) -> i32 {
    match x {
        i64::MIN => -3,
        i64::MIN..=-0x1_0000_0000 => -2,
        -0xffff_ffff..=-1 => -1,
        0 => 0,
        1..=0xffff_ffff => 1,
        _ => 2,
    }
}

fn exact(x: i64) -> u32 {
    match x {
        -1_000_000_000_000 => 1,
        1_000_000_000_000 => 2,
        4_294_967_296 => 3,
        4_294_967_297 => 4,
        -4_294_967_296 => 5,
        8_589_934_592 => 6,
        _ => 0,
    }
}

fn narrow(x: i16) -> u8 {
    match x {
        i16::MIN..=-1000 => 1,
        -999..=-1 => 2,
        0 => 3,
        1..=255 => 4,
        256..=i16::MAX => 5,
    }
}

fn main() {
    let us = [0u64, 5, 10, 0xffff_ffff, 0x1_0000_0000, 0x1_0000_0001, 0xffff_ffff_ffff, 0x1_0000_0000_0000, u64::MAX - 1, u64::MAX];
    for i in 0..us.len() {
        println!("{} {}", us[i], classify(us[i]));
    }
    let is = [i64::MIN, i64::MIN + 1, -0x1_0000_0000, -0xffff_ffff, -1, 0, 1, 0xffff_ffff, 0x1_0000_0000, i64::MAX];
    for i in 0..is.len() {
        print!("{} ", sign(is[i]));
    }
    println!();
    let es = [-1_000_000_000_000i64, 1_000_000_000_000, 4_294_967_296, 4_294_967_297, -4_294_967_296, 8_589_934_592, 0, 1, -1, 3];
    for i in 0..es.len() {
        print!("{} ", exact(es[i]));
    }
    println!();
    let ns = [i16::MIN, -1000, -999, -1, 0, 1, 255, 256, i16::MAX];
    for i in 0..ns.len() {
        print!("{} ", narrow(ns[i]));
    }
    println!();
}
