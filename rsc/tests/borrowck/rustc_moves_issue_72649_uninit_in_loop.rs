//@ milestone: M5
//@ expect: E0381,E0382
// From rustc's tests/ui/moves/issue-72649-uninit-in-loop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #72649
// Tests that we don't emit spurious
// 'value moved in previous iteration of loop' message

struct NonCopy;

fn good() {
    loop {
        let value = NonCopy{};
        let _used = value;
    }
}

fn moved_here_1() {
    loop {
        let value = NonCopy{};
        let _used = value;
        let _used2 = value;
    }
}

fn moved_here_2() {
    let value = NonCopy{};
    loop {
        let _used = value;
        loop {
            let _used2 = value;
        }
    }
}

fn moved_loop_1() {
    let value = NonCopy{};
    loop {
        let _used = value;
    }
}

fn moved_loop_2() {
    let mut value = NonCopy{};
    let _used = value;
    value = NonCopy{};
    loop {
        let _used2 = value;
    }
}

fn uninit_1() {
    loop {
        let value: NonCopy;
        let _used = value;
    }
}

fn uninit_2() {
    let mut value: NonCopy;
    loop {
        let _used = value;
    }
}

fn main() {}
