//@ rank: 3
//@ item: fn(i32) -> i32 values, a table of them
//@ src: Book 19.5
fn add_one(x: i32) -> i32 { x + 1 }
fn sub_one(x: i32) -> i32 { x - 1 }
fn do_twice(f: fn(i32) -> i32, arg: i32) -> i32 {
    f(arg) + f(arg)
}
fn main() {
    println!("{}", do_twice(add_one, 5));
    let table: [(&str, fn(i32) -> i32); 2] = [("inc", add_one), ("dec", sub_one)];
    for (name, f) in table.iter() {
        print!("{name}={} ", f(10));
    }
    let g: fn(i32) -> i32 = |x| x * 100;
    println!("{}", g(2));
}
