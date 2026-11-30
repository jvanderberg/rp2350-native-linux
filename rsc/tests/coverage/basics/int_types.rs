//@ rank: 1
//@ item: i8–i64, u8–u64, isize/usize; suffixes, _ separators, hex/octal/binary/byte literals
//@ src: Book 3.2
fn main() {
    let a: i8 = -128;
    let b: u8 = 255;
    let c: i16 = -32_768;
    let d: u16 = 65_535;
    let e: i32 = 1_000_000;
    let f: u32 = 0xff_ff;
    let g: i64 = -9_000_000_000;
    let h: u64 = 0o777;
    let i: isize = -5;
    let j: usize = 0b1010_1010;
    let k = b'A';
    let l = 42u8;
    let m = 7_i64;
    println!("{a} {b} {c} {d} {e} {f} {g} {h} {i} {j} {k} {l} {m}");
}
