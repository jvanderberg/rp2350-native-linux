//@ milestone: M3
//@ expect: accept
// Borrowing into an enum payload in one arm while other arms do other things.
enum Shape {
    Circle(i32),
    Rect(i32, i32),
}

fn grow(s: &mut Shape) {
    match s {
        Shape::Circle(r) => *r += 1,
        Shape::Rect(w, h) => {
            *w += 1;
            *h += 1;
        }
    }
}

fn area(s: &Shape) -> i32 {
    match s {
        Shape::Circle(r) => 3 * r * r,
        Shape::Rect(w, h) => w * h,
    }
}

fn main() {
    let mut a = Shape::Circle(1);
    let mut b = Shape::Rect(2, 3);
    grow(&mut a);
    grow(&mut b);
    println!("{} {}", area(&a), area(&b));
}
