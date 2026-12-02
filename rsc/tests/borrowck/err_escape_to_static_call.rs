//@ milestone: M3
//@ expect: E0521
// A reference argument passed on to a function that needs it 'static.
fn keep(_x: &'static i32) {}

fn pass(x: &i32) {
    keep(x);
}

fn main() {
    pass(&1);
}
