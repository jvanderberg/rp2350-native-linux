//@ milestone: M2
fn wrap(x: i64) {
    println!("{}: {} {} {} {} {} {}", x, x as u8, x as i8, x as u16, x as i16, x as u32, x as i32);
}

fn chain(x: i32) -> (u8, i8, u16, i16) {
    let a = x as u8;
    let b = a as i8;
    let c = b as u16;
    let d = c as i16;
    (a, b, c, d)
}

fn main() {
    let vs = [0i64, 1, -1, 127, 128, -128, -129, 255, 256, -256, 32767, 32768, -32768, -32769, 65535, 65536, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff, 0x1_0000_0000, -0x8000_0001, i64::MAX, i64::MIN];
    for i in 0..vs.len() {
        wrap(vs[i]);
    }
    let xs = [-1, 127, 128, 200, 255, 256, -129, 40000, -40000];
    for i in 0..xs.len() {
        let (a, b, c, d) = chain(xs[i]);
        println!("{} -> {} {} {} {}", xs[i], a, b, c, d);
    }
    let b: u8 = 250;
    let s: i8 = -100;
    println!("{} {} {}", b as i8 as i32, s as u8 as u32, (b as i8) < 0);
    println!("{} {}", (s as u16) >> 8, (s as i16) >> 8);
    let h: u16 = 0xfedc;
    println!("{} {} {}", h as i16, h as u8, (h as i16) as i64);
    let c: char = 'é';
    println!("{} {}", c as u8, c as u32);
    println!("{}", 0x1f600u32 as u8 as char);
}
