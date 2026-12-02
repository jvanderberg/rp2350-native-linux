//@ rank: 3
//@ item: n @ 1..=9, Some(x @ 5)
//@ src: Book 18.3
enum Message { Hello { id: i32 } }
fn age_group(age: u32) -> String {
    match age {
        0 => "infant".to_string(),
        n @ 1..=12 => format!("child {n}"),
        n @ (13..=19) => format!("teen {n}"),
        n => format!("adult {n}"),
    }
}
fn main() {
    let msg = Message::Hello { id: 5 };
    match msg {
        Message::Hello { id: id_variable @ 3..=7 } => println!("Found an id in range: {id_variable}"),
        Message::Hello { id: 10..=12 } => println!("Found an id in another range"),
        Message::Hello { id } => println!("Found some other id: {id}"),
    }
    println!("{} {} {}", age_group(5), age_group(15), age_group(40));
    if let Some(x @ 5) = Some(5) { println!("five {x}"); }
}
