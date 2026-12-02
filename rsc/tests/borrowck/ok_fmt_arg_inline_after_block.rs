//@ milestone: M6
//@ expect: accept
// G239: an inline `{s}` capture is evaluated after the explicit arguments, so the block's push comes first
fn main() { let mut s = String::from("a"); println!("{s} {}", { s.push('b'); 1 }); }
