//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/loop-break-cont.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
  let mut i = 0_usize;
  loop {
    println!("a");
    i += 1_usize;
    if i == 10_usize {
      break;
    }
  }
  assert_eq!(i, 10_usize);
  let mut is_even = false;
  loop {
    if i == 21_usize {
        break;
    }
    println!("b");
    is_even = false;
    i += 1_usize;
    if i % 2_usize != 0_usize {
        continue;
    }
    is_even = true;
  }
  assert!(!is_even);
  loop {
    println!("c");
    if i == 22_usize {
        break;
    }
    is_even = false;
    i += 1_usize;
    if i % 2_usize != 0_usize {
        continue;
    }
    is_even = true;
  }
  assert!(is_even);
}
