//@ rank: 1
//@ item: #[derive(Debug)], {:?} and {:#?} on a struct
//@ src: Book 5.2
#[derive(Debug)]
struct Point {
    x: i32,
    y: i32,
}
#[derive(Debug)]
struct Line {
    name: String,
    points: Vec<Point>,
    closed: Option<bool>,
}
fn main() {
    let l = Line {
        name: String::from("l1"),
        points: vec![Point { x: 1, y: 2 }, Point { x: -3, y: 4 }],
        closed: Some(false),
    };
    println!("{:?}", l);
    println!("{:#?}", l);
}
