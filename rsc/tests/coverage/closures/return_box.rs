//@ rank: 3
//@ item: returning Box<dyn Fn(i32) -> i32>
//@ src: Book 19.5
fn make_op(kind: &str) -> Box<dyn Fn(i32) -> i32> {
    match kind {
        "double" => Box::new(|x| x * 2),
        "square" => Box::new(|x| x * x),
        _ => Box::new(move |x| x),
    }
}
fn main() {
    let ops = ["double", "square", "id"];
    for o in ops {
        print!("{} ", make_op(o)(7));
    }
    println!();
}
