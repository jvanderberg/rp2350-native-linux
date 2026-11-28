//@ milestone: M3
//@ expect: accept
// A struct holding a shared borrow; once it's no longer used the local can
// be mutated (NLL), even while the struct variable is still in scope.
struct View<'a> {
    v: &'a i32,
}

fn main() {
    let mut x = 1;
    let view = View { v: &x };
    let seen = *view.v;
    x += seen;
    println!("{}", x);
}
