//@ rank: 2
//@ item: move closures
//@ src: Book 13.1
fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}
fn main() {
    let s = String::from("owned");
    let f = move || s.len();
    println!("{}", f());
    let v = vec![1, 2, 3];
    let contains = move |x| v.contains(&x);
    println!("{} {}", contains(2), contains(5));
    println!("{}", make_adder(10)(5));
}
