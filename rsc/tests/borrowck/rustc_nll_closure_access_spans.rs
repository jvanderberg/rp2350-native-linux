//@ milestone: M5
//@ expect: E0382,E0499,E0502,E0503,E0505
// From rustc's tests/ui/nll/closure-access-spans.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// check that accesses due to a closure capture give a special note

fn closure_imm_capture_conflict(mut x: i32) {
    let r = &mut x;
    || x;
    r.use_mut();
}

fn closure_mut_capture_conflict(mut x: i32) {
    let r = &mut x;
    || x = 2;
    r.use_mut();
}

fn closure_unique_capture_conflict(mut x: &mut i32) {
    let r = &mut x;
    || *x = 2;
    r.use_mut();
}

fn closure_copy_capture_conflict(mut x: i32) {
    let r = &mut x;
    move || x;
    r.use_ref();
}

fn closure_move_capture_conflict(mut x: String) {
    let r = &x;
    || x;
    r.use_ref();
}

fn closure_imm_capture_moved(mut x: String) {
    let r = x;
    || x.len();
}

fn closure_mut_capture_moved(mut x: String) {
    let r = x;
    || x = String::new();
}

fn closure_unique_capture_moved(x: &mut String) {
    let r = x;
    || *x = String::new();
}

fn closure_move_capture_moved(x: &mut String) {
    let r = x;
    || x;
}

fn main() {}

trait Fake { fn use_mut(&mut self) { } fn use_ref(&self) { }  }
impl<T> Fake for T { }
