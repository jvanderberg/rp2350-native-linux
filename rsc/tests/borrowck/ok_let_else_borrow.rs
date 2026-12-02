//@ milestone: M3
//@ expect: accept
// `let else` with a borrowed binding.
fn first_even(a: &[i32; 4]) -> i32 {
    let mut found = None;
    for i in 0..4 {
        if a[i] % 2 == 0 {
            found = Some(&a[i]);
            break;
        }
    }
    let Some(v) = found else {
        return -1;
    };
    *v
}

fn main() {
    let a = [1, 3, 4, 6];
    println!("{}", first_even(&a));
}
