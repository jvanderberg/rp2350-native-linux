//@ milestone: M5
//@ expect: E0594,E0596
//@ known: borrowck: E0596 for E0594 (a capture the body assigns; the creator sees only its &mut)
// From rustc's tests/ui/nll/closure-captures.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Some cases with closures that might be problems

// Should have one error per assignment

fn one_closure(x: i32) {
    ||
    x = 1;
    move ||
    x = 1;
}

fn two_closures(x: i32) {
    || {
        ||
        x = 1;
    };
    move || {
        ||
        x = 1;
    };
}

fn fn_ref<F: Fn()>(f: F) -> F { f }

fn two_closures_ref_mut(mut x: i32) {
    fn_ref(|| {
        ||
         x = 1;}
    );
    fn_ref(move || {
        ||
    x = 1;});
}

// This still gives two messages, but it requires two things to be fixed.
fn two_closures_ref(x: i32) {
    fn_ref(|| {
        ||
         x = 1;}
    );
    fn_ref(move || {
        ||
    x = 1;});
}

fn two_closures_two_refs(x: &mut i32) {
    fn_ref(|| {
        ||
        *x = 1;});
    fn_ref(move || {
        ||
        *x = 1;});
}

fn main() {}
