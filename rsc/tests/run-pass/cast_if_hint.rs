//@ milestone: M6
// G225: an `as` target is a hint for a literal and a block's tail, not
// for an if's or a match's branches (rustc's adjust_for_branches):
// `if c { 512 } else { w } as usize` with `w: i32` casts the i32 if;
// `(if c { 300 } else { 5 }) as u8` casts an i32 300 (44).
fn main() {
    let w: i32 = 600;
    let n = if w > 512 { 512 } else { w } as usize;
    let m = (if w > 512 { 512 } else { w }) as usize;
    let k = match w { 600 => 3, _ => w } as u8;
    let b = (if w > 0 { 300 } else { 5 }) as u8;
    let d = (if w > 0 { 2.5 } else { 1.0 }) as f32;
    println!("{} {} {} {} {}", n, m, k, b, d);
}
