//@ milestone: M5
//@ expect: E0597
// A borrow of a local that must outlive the function, when no return is
// reachable after it: rustc's unwind path (from a call, a panic, or a
// loop's head) still ends the local's storage.

fn looping(v: &mut Vec<&'static i32>) {
    let a = 1;
    v.push(&a);
    loop {}
}

fn panics(x: &mut Option<&'static i32>) {
    let a = 1;
    *x = Some(&a);
    panic!()
}

fn on_a_branch(x: &mut Option<&'static i32>, c: bool) {
    let a = 1;
    if c {
        *x = Some(&a);
        loop {}
    }
}

fn never() -> ! {
    let a = 1;
    let _r: &'static i32 = &a;
    loop {}
}

fn main() {
    let _ = (looping, panics, on_a_branch, never);
}
