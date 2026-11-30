//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-21114-kixunil.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn from_stdin(min: u64) -> Vec<u64> {
    use std::io::BufRead;

    let stdin = std::io::stdin();
    let stdin = stdin.lock();

    stdin.lines()
        .map(Result::unwrap)
        .map(|val| val.parse())
        .map(Result::unwrap)
        .filter(|val| *val >= min)
        .collect()
}

fn main() {}
