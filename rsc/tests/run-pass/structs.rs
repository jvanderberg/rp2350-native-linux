//@ milestone: M2
struct Point {
    x: i32,
    y: i32,
}

struct Rect {
    min: Point,
    max: Point,
    label: &'static str,
}

fn area(r: &Rect) -> i32 {
    (r.max.x - r.min.x) * (r.max.y - r.min.y)
}

fn grow(r: &mut Rect, by: i32) {
    r.min.x -= by;
    r.min.y -= by;
    r.max.x += by;
    r.max.y += by;
}

fn main() {
    let p = Point { x: 1, y: 2 };
    let q = Point { y: 10, ..p };
    println!("p = ({}, {}), q = ({}, {})", p.x, p.y, q.x, q.y);
    let mut r = Rect { min: Point { x: 0, y: 0 }, max: Point { x: 4, y: 3 }, label: "box" };
    println!("{} area {}", r.label, area(&r));
    grow(&mut r, 2);
    println!("{} area {}", r.label, area(&r));
    r.max.y = 0;
    println!("min ({}, {}) max ({}, {})", r.min.x, r.min.y, r.max.x, r.max.y);
    let x = 5;
    let y = 6;
    let s = Point { x, y };
    println!("shorthand {} {}", s.x, s.y);
}
