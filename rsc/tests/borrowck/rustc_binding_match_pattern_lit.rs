//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-pattern-lit.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn altlit(f: isize) -> isize {
    match f {
      10 => { println!("case 10"); return 20; }
      11 => { println!("case 11"); return 22; }
      _  => panic!("the impossible happened")
    }
}

pub fn main() {
    assert_eq!(altlit(10), 20);
    assert_eq!(altlit(11), 22);
}
