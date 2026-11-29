fn f(c: bool) -> u32 {
    ('b: { if c { break 'b 'x'; } 'y' }) as u32
}
fn g(c: bool) -> u32 {
    let w: u32 = ('b: { if c { break 'b 7u8; } 9u8 }) as u32;
    w
}
fn main() {
    println!("{} {}", f(true), g(false));
}
