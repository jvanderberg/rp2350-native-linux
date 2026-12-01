// Temporaries in an `if` condition (and so in assert!'s) drop when the
// condition ends, before the branch runs. rsc drops them after the branch.
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn no(_d: &D) -> bool {
    false
}
fn main() {
    if !no(&D(1)) {
        println!("then 1");
    }
    if no(&D(2)) {
        println!("then 2");
    } else {
        println!("else 2");
    }
    while no(&D(3)) {}
    match no(&D(4)) {
        _ => println!("arm 4"),
    }
    assert!(no(&D(5)), "assert 5");
}
