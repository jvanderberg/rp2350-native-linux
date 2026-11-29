//@ rank: 2
//@ item: nested enum patterns (Msg::Color(Color::Rgb(r, g, b)))
//@ src: Book 18.3
enum Color {
    Rgb(i32, i32, i32),
    Hsv(i32, i32, i32),
}
enum Message {
    Quit,
    ChangeColor(Color),
}
fn main() {
    let msgs = [Message::ChangeColor(Color::Hsv(0, 160, 255)), Message::ChangeColor(Color::Rgb(1, 2, 3)), Message::Quit];
    for msg in msgs {
        match msg {
            Message::ChangeColor(Color::Rgb(r, g, b)) => println!("rgb {r} {g} {b}"),
            Message::ChangeColor(Color::Hsv(h, s, v)) => println!("hsv {h} {s} {v}"),
            Message::Quit => println!("quit"),
        }
    }
    let o: Option<Option<i32>> = Some(None);
    match o { Some(Some(x)) => println!("{x}"), Some(None) => println!("inner none"), None => println!("none") }
}
