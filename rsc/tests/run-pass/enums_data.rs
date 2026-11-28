//@ milestone: M2
enum Shape {
    Circle(f64),
    Rect { w: f64, h: f64 },
    Triangle(f64, f64, f64),
    Empty,
}

impl Shape {
    fn area(&self) -> f64 {
        match self {
            Shape::Circle(r) => 3.0 * *r * *r,
            Shape::Rect { w, h } => *w * *h,
            &Shape::Triangle(a, b, c) => {
                let s = (a + b + c) / 2.0;
                s * (s - a) * (s - b) * (s - c)
            }
            Shape::Empty => 0.0,
        }
    }

    fn name(&self) -> &'static str {
        match *self {
            Shape::Circle(_) => "circle",
            Shape::Rect { .. } => "rect",
            Shape::Triangle(..) => "triangle",
            Shape::Empty => "empty",
        }
    }
}

enum Msg {
    Move { x: i32, y: i32 },
    Write(&'static str),
    Color(u8, u8, u8),
    Quit,
}

fn handle(m: Msg) {
    match m {
        Msg::Move { x, y: 0 } => println!("move along x to {}", x),
        Msg::Move { x, y } => println!("move to {},{}", x, y),
        Msg::Write(s) => println!("write {}", s),
        Msg::Color(r, g, b) => println!("color {} {} {}", r, g, b),
        Msg::Quit => println!("quit"),
    }
}

fn main() {
    let shapes = [Shape::Circle(2.0), Shape::Rect { w: 3.0, h: 4.5 }, Shape::Triangle(3.0, 4.0, 5.0), Shape::Empty];
    for i in 0..shapes.len() {
        println!("{} {}", shapes[i].name(), shapes[i].area());
    }
    handle(Msg::Move { x: 3, y: 0 });
    handle(Msg::Move { x: 3, y: 4 });
    handle(Msg::Write("hello"));
    handle(Msg::Color(1, 2, 3));
    handle(Msg::Quit);
}
