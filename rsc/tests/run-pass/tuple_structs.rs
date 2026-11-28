//@ milestone: M2
struct Meters(f64);
struct Color(u8, u8, u8);
struct Marker;

fn brightness(c: &Color) -> u32 {
    c.0 as u32 + c.1 as u32 + c.2 as u32
}

fn mark(_m: Marker) -> &'static str {
    "marked"
}

fn main() {
    let d = Meters(12.5);
    let Meters(raw) = d;
    println!("{} m", raw);
    let mut c = Color(10, 200, 30);
    c.2 = 255;
    println!("{} {} {} -> {}", c.0, c.1, c.2, brightness(&c));
    let Color(r, _, b) = c;
    println!("r={} b={}", r, b);
    println!("{}", mark(Marker));
}
