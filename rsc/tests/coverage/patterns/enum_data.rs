//@ rank: 1
//@ item: tuple and struct variants
//@ src: Book 6.1
#[derive(Debug)]
enum Message {
    Quit,
    Move { x: i32, y: i32 },
    Write(String),
    ChangeColor(i32, i32, i32),
}
fn describe(m: &Message) -> String {
    match m {
        Message::Quit => "quit".to_string(),
        Message::Move { x, y } => format!("move {x} {y}"),
        Message::Write(s) => format!("write {s}"),
        Message::ChangeColor(r, g, b) => format!("color {r} {g} {b}"),
    }
}
fn main() {
    let ms = vec![Message::Quit, Message::Move { x: 1, y: -2 }, Message::Write("hi".into()), Message::ChangeColor(1, 2, 3)];
    for m in &ms {
        println!("{} / {:?}", describe(m), m);
    }
}
