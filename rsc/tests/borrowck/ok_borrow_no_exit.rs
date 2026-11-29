//@ milestone: M5
//@ expect: accept
// No return after these borrows either, but none must outlive the
// function: a local borrow, a promoted constant, a borrow used in the loop.

fn local() {
    let a = 1;
    let r: &i32 = &a;
    let _ = r;
    loop {}
}

fn promoted() {
    let a = 1;
    let r: &'static i32 = &1;
    let _ = (r, a);
    loop {}
}

fn in_loop() {
    let a = 1;
    let v: Vec<&i32> = vec![&a];
    loop {
        let _ = v.len();
    }
}

fn main() {
    let _ = (local, promoted, in_loop);
}
