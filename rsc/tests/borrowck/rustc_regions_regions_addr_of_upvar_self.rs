//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/regions-addr-of-upvar-self.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Dog {
    food: usize,
}

impl Dog {
    pub fn chase_cat(&mut self) {
        let _f = || {
            let p: &'static mut usize = &mut self.food;
            *p = 3;
        };
    }
}

fn main() {
}
