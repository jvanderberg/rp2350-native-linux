fn main() {
    let k = 11i64;
    let f: Box<dyn Fn(i64) -> i64> = Box::new(move |x| x.wrapping_mul(2).wrapping_add(k));
    let g: &dyn Fn(i64) -> i64 = &|x| x.wrapping_sub(1);
    println!("{} {}", f(4), g(4));
}
