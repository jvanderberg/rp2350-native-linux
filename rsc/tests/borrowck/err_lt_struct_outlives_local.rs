//@ milestone: M3
//@ expect: E0597
// The struct outlives the local it borrows.
struct View<'a> {
    v: &'a i32,
}

fn main() {
    let view;
    {
        let x = 5;
        view = View { v: &x };
    }
    println!("{}", view.v);
}
