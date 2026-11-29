//@ milestone: M6
// G74: a closure's use through a raw pointer's deref (`&mut (*p).s`)
// captures the pointer by shared reference (rustc truncates the place
// there), so the closure is Fn, not FnMut.
struct S {
    s: String,
    n: u32,
}
fn twice<F: Fn()>(f: F) {
    f();
    f();
}
fn main() {
    let mut b = Box::new(S { s: String::new(), n: 0 });
    let p: *mut S = &mut *b;
    let c = || {
        let x = unsafe { &mut (*p).s };
        x.push('a');
    };
    c();
    c();
    twice(|| unsafe { (*p).n += 1 });
    let q = p;
    let d = move || unsafe { (*q).s.push('b') };
    d();
    println!("{} {}", b.s, b.n);
}
