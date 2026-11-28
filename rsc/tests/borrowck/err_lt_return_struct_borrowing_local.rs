//@ milestone: M3
//@ expect: E0515
// Returning a struct that borrows a local of the function.
struct View<'a> {
    v: &'a i32,
}

fn make<'a>() -> View<'a> {
    let x = 7;
    View { v: &x }
}

fn main() {
    let v = make();
    println!("{}", v.v);
}
