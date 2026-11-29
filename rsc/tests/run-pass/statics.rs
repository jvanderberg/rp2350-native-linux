//@ milestone: M5
// Statics are places in read-only data: scalars, a struct, an enum with
// data, an array, a `&str` inside a struct. A use reads the place (a
// Copy value is copied); `&STATIC.field` is a `&'static`.
static N: u32 = 7;
static NEG: i16 = -300;
static PI: f64 = 3.25;
static HALF: f32 = 0.5;
static YES: bool = true;
static C: char = 'z';
static UNIT: () = ();

struct Bar {
    a: u32,
    b: u8,
    name: &'static str,
    pair: (i64, bool),
}

static BAR: Bar = Bar { a: 41, b: 2, name: "bar", pair: (-9, true) };

#[derive(Debug, Clone, Copy)]
enum Shape {
    Dot,
    Circle(u32),
    Rect { w: u16, h: u16 },
}

static SHAPES: [Shape; 3] = [Shape::Dot, Shape::Circle(5), Shape::Rect { w: 3, h: 4 }];
static PRIMES: [u16; 5] = [2, 3, 5, 7, 11];
static GREETING: &str = "hello, statics";
static NONE: Option<u8> = None;
static SOME: Option<u8> = Some(200);

const DOUBLE: u32 = N * 2;

fn area(s: &Shape) -> u32 {
    match *s {
        Shape::Dot => 0,
        Shape::Circle(r) => 3 * r * r,
        Shape::Rect { w, h } => w as u32 * h as u32,
    }
}

fn longest() -> &'static str {
    BAR.name
}

fn field_ref() -> &'static u32 {
    &BAR.a
}

fn main() {
    println!("{} {} {} {} {} {} {:?}", N, NEG, PI, HALF, YES, C, UNIT);
    println!("{N} {DOUBLE}");
    let s: &'static u32 = &BAR.a;
    println!("{} {} {} {:?}", *s + 1, BAR.b, BAR.name, BAR.pair);
    println!("{} {}", longest(), *field_ref());
    let mut total = 0;
    for i in 0..SHAPES.len() {
        total += area(&SHAPES[i]);
    }
    println!("areas {} {:?}", total, SHAPES[2]);
    let mut sum = 0u32;
    for i in 0..PRIMES.len() {
        sum += PRIMES[i] as u32;
    }
    println!("primes {} {} {}", sum, PRIMES.len(), PRIMES[4]);
    println!("{} {}", GREETING, GREETING.len());
    println!("{:?} {:?}", NONE, SOME);
    let r: &'static [u16] = &PRIMES[1..3];
    println!("{:?}", r);
    let p: &'static Bar = &BAR;
    println!("{}", p.a + p.b as u32);
}
