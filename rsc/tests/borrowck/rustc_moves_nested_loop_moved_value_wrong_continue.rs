//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/nested-loop-moved-value-wrong-continue.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo() {
    let foos = vec![String::new()];
    let bars = vec![""];
    let mut baz = vec![];
    let mut qux = vec![];
    for foo in foos { for bar in &bars { if foo == *bar {
        baz.push(foo);
        continue;
    } }
    qux.push(foo);
    }
}

fn main() {
    let foos = vec![String::new()];
    let bars = vec![""];
    let mut baz = vec![];
    let mut qux = vec![];
    for foo in foos {
        for bar in &bars {
            if foo == *bar {
                baz.push(foo);
                continue;
            }
        }
        qux.push(foo);
    }
}
