//@ rank: 3
//@ item: [first, .., last], [x, rest @ ..]
//@ src: RBE 8.5
fn describe(xs: &[i32]) -> String {
    match xs {
        [] => "empty".to_string(),
        [x] => format!("one {x}"),
        [first, .., last] if first == last => format!("same ends {first}"),
        [first, rest @ ..] => format!("first {first}, {} more", rest.len()),
    }
}
fn main() {
    println!("{}", describe(&[]));
    println!("{}", describe(&[4]));
    println!("{}", describe(&[1, 2, 1]));
    println!("{}", describe(&[1, 2, 3, 4]));
    let arr = [1, 2, 3];
    let [a, b, c] = arr;
    if let [.., penult, _] = &arr[..] { println!("{penult}"); }
    println!("{a}{b}{c}");
}
