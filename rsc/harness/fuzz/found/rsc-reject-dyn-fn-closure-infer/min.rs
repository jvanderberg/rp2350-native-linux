fn adder(k: i64) -> Box<dyn Fn(i64) -> i64> {
    Box::new(move |x| x.wrapping_add(k))
}

fn main() {
    println!("{}", adder(3)(5));
}
