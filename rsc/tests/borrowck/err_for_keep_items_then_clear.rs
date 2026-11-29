//@ milestone: M6
//@ expect: E0502
// Item references collected in a loop, kept live across a `clear`.

fn main() {
    let mut v = vec![String::from("a"), String::from("b")];
    let mut keep: Vec<&String> = Vec::new();
    for s in &v {
        keep.push(s);
    }
    v.clear();
    println!("{}", keep.len());
}
