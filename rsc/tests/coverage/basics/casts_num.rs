//@ rank: 2
//@ item: as between ints (truncation, sign), int↔float (saturating), u8 as char, char as u32, bool as i32
//@ src: RBE 5.1
fn main() {
    let a = 300i32 as u8;
    let b = -1i32 as u32;
    let c = 3.99f64 as i32;
    let d = -3.99f64 as i32;
    let e = 1e20f64 as i32;
    let f = f64::NAN as u8;
    let g = 97u8 as char;
    let h = 'A' as u32;
    let i = true as i32;
    let j = 255u8 as i8;
    let k = 7 as f64 / 2 as f64;
    let l = u64::MAX as f32;
    println!("{a} {b} {c} {d} {e} {f} {g} {h} {i} {j} {k} {l}");
}
