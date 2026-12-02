//@ milestone: M3
//@ expect: E0506
fn main() {
    let mut o: Option<i32> = Some(3);
    match &o {
        Some(v) => {
            o = None;
            println!("{}", v);
        }
        None => {}
    }
}
