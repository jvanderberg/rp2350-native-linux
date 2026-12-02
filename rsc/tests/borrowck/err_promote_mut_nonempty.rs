//@ milestone: M6
//@ expect: E0515
// `&mut [1]` isn't promoted (only the empty `&mut []` is), so returning it
// returns a reference to a temporary.

fn n<'a>() -> &'a mut [i32] { &mut [1] }

fn main() {
    n()[0] += 1;
}
