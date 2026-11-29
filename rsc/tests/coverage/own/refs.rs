//@ rank: 1
//@ item: &T params, &mut T params, *r
//@ src: Book 4.2
fn calc_len(s: &String) -> usize {
    s.len()
}
fn change(s: &mut String) {
    s.push_str(", world");
}
fn bump(x: &mut i32) {
    *x += 1;
}
fn main() {
    let mut s = String::from("hello");
    println!("{}", calc_len(&s));
    change(&mut s);
    println!("{s}");
    let mut n = 1;
    bump(&mut n);
    let r = &n;
    println!("{} {}", n, *r + 1);
}
