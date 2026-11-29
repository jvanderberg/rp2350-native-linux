//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/loop-no-reinit-needed-post-bot.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct S;
// Ensure S is moved, not copied, on assignment.
impl Drop for S { fn drop(&mut self) { } }

// user-defined function "returning" bottom (i.e., no return at all).
fn my_panic() -> ! { loop {} }

pub fn step(f: bool) {
    let mut g = S;
    let mut i = 0;
    loop
    {
        if i > 10 { break; } else { i += 1; }

        let _g = g;

        if f {
            // re-initialize g, but only before restarting loop.
            g = S;
            continue;
        }

        my_panic();

        // we never get here, so we do not need to re-initialize g.
    }
}

pub fn main() {
    step(true);
}
