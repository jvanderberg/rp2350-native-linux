//@ milestone: M6
// A single-variant enum's fields are disjoint captures (closures note
// 1.1.1: `(color as RGB).0`): three closures, one field each, alive at
// once; and a match on such an enum reads no discriminant.
#[derive(Debug, PartialEq)]
enum Color {
    Rgb(u8, u8, u8),
}
enum One {
    Only { a: String, n: u32 },
}
fn main() {
    let mut color = Color::Rgb(0, 0, 0);
    let mut red = |v| {
        let Color::Rgb(ref mut r, _, _) = color;
        *r = v;
    };
    let mut green = |v| {
        let Color::Rgb(_, ref mut g, _) = color;
        *g = v;
    };
    let mut blue = |v| {
        let Color::Rgb(_, _, ref mut b) = color;
        *b = v;
    };
    red(1);
    green(2);
    blue(3);
    println!("{:?} {}", color, color == Color::Rgb(1, 2, 3));
    let o = One::Only { a: String::from("x"), n: 4 };
    let n = match o {
        One::Only { n, .. } => n,
    };
    let One::Only { a, .. } = o;
    println!("{} {}", n, a);
}
