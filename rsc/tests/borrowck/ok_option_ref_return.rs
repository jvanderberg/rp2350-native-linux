//@ milestone: M3
//@ expect: accept
// Returning `Option<&T>` into a parameter and using it after.
fn find(a: &[i32; 4], v: i32) -> Option<&i32> {
    for i in 0..4 {
        if a[i] == v {
            return Some(&a[i]);
        }
    }
    None
}

fn main() {
    let a = [4, 5, 6, 7];
    let f = find(&a, 6);
    let g = find(&a, 9);
    println!("{:?} {:?}", f, g);
}
