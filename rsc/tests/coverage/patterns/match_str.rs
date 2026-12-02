//@ rank: 2
//@ item: match s.as_str() { "a" => .. }
//@ src: std
fn cmd(s: &str) -> i32 {
    match s {
        "up" => 1,
        "down" => -1,
        _ => 0,
    }
}
fn main() {
    let input = String::from("down");
    let r = match input.as_str() {
        "up" | "u" => "going up",
        "down" | "d" => "going down",
        other => other,
    };
    println!("{r} {} {}", cmd("up"), cmd("x"));
}
