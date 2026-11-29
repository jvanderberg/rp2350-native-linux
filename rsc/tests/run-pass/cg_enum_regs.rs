//@ milestone: M6
// Enums of up to two words live in registers (the LIR): a tag leaf and
// the union of the variants' leaves. Variants whose fields share an
// offset, narrow tags packed with fields in one word, signed tags, nested
// enums, a field with padding another variant's field sits in, and
// values passed to and returned from calls.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Dot,
    Byte(u8),
    Half(u16),
    Two(u8, u8),
    Word(i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Neg {
    A = -3,
    B = 7,
}

#[derive(Clone, Copy, Debug)]
struct Pad {
    a: u8,
    b: u16,
}

#[derive(Clone, Copy, Debug)]
enum Gap {
    P(Pad),
    Q(u8, u8, u8),
}

fn make(i: u32) -> Shape {
    match i % 5 {
        0 => Shape::Dot,
        1 => Shape::Byte(i as u8),
        2 => Shape::Half(i as u16 * 300),
        3 => Shape::Two(i as u8, 255 - i as u8),
        _ => Shape::Word(-(i as i32) * 1000),
    }
}

fn weigh(s: Shape) -> i64 {
    match s {
        Shape::Dot => 1,
        Shape::Byte(b) => b as i64,
        Shape::Half(h) => h as i64,
        Shape::Two(a, b) => a as i64 * 256 + b as i64,
        Shape::Word(w) => w as i64,
    }
}

fn find(v: &[i32], x: i32) -> Option<usize> {
    let mut i = 0;
    while i < v.len() {
        if v[i] == x {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn half(x: i32) -> Result<i32, u8> {
    if x % 2 == 0 {
        Ok(x / 2)
    } else {
        Err((x & 0xff) as u8)
    }
}

fn flip(n: Neg) -> Neg {
    match n {
        Neg::A => Neg::B,
        Neg::B => Neg::A,
    }
}

fn deep(i: u8) -> Option<Option<u8>> {
    match i % 3 {
        0 => None,
        1 => Some(None),
        _ => Some(Some(i)),
    }
}

fn gap(i: u8) -> Gap {
    if i % 2 == 0 {
        Gap::P(Pad { a: i, b: i as u16 * 1000 })
    } else {
        Gap::Q(i, i + 1, i + 2)
    }
}

fn main() {
    let mut total = 0i64;
    let mut last = Shape::Dot;
    for i in 0..20 {
        let s = make(i);
        total += weigh(s);
        if s == last {
            total += 1000000;
        }
        last = s;
    }
    println!("{} {:?}", total, last);

    let v = [5, -2, 9, 40, 9];
    let mut hits = 0;
    let mut where_ = None;
    let xs = [9, 3, 40, -2];
    for j in 0..4 {
        if let Some(i) = find(&v, xs[j]) {
            hits += i;
            where_ = Some(i);
        }
    }
    println!("{} {:?} {:?}", hits, where_, find(&v, 7));

    let mut acc = 0;
    let mut errs = 0u32;
    for x in 0..9 {
        match half(x * 7) {
            Ok(h) => acc += h,
            Err(e) => errs += e as u32,
        }
    }
    println!("{} {} {:?} {:?}", acc, errs, half(-6), half(255));

    let mut n = Neg::A;
    let mut s = 0;
    for _ in 0..5 {
        n = flip(n);
        s += n as i32;
    }
    println!("{:?} {}", n, s);

    let mut d = (0, 0, 0u32);
    for i in 0..10 {
        match deep(i) {
            None => d.0 += 1,
            Some(None) => d.1 += 1,
            Some(Some(x)) => d.2 += x as u32,
        }
    }
    println!("{:?} {:?}", d, deep(5));

    let mut g = 0u32;
    for i in 0..6 {
        g += match gap(i) {
            Gap::P(p) => p.a as u32 + p.b as u32,
            Gap::Q(a, b, c) => a as u32 * b as u32 * c as u32,
        };
    }
    println!("{} {:?} {:?}", g, gap(4), gap(3));

    let mut o: Option<i32> = None;
    let mut k = 0;
    while k < 6 {
        o = match o {
            None => Some(k),
            Some(x) if x > 3 => None,
            Some(x) => Some(x * 2 + k),
        };
        k += 1;
    }
    println!("{:?}", o);
}
