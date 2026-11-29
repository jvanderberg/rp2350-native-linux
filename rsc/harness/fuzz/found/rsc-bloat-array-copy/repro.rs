//@ max-text: 8192
fn pick<T: Copy>(c: bool, a: T, b: T) -> T { if c { a } else { b } }
fn rep(x: i32) -> i32 { let v: [i32; 512] = [x ^ 3; 512]; v[(x as usize) % 512] }
fn pk(c: bool) -> bool { let v: [bool; 512] = pick(c, [c; 512], [true; 512]); v[1] }
fn cmp(a: [u8; 512], b: [u8; 512]) -> bool { a == b }
fn mv(a: [u16; 512]) -> u16 { let b = a; let c = b; c[2] }
fn main() { println!("{} {} {} {}", rep(5), pk(false), cmp([1; 512], [1; 512]), mv([7; 512])); }
