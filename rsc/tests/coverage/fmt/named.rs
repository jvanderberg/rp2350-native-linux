//@ rank: 2
//@ item: {name} with name = ..
//@ src: RBE 1.2
fn main() {
    println!("{name} is {age} years old", name = "Bob", age = 42);
    println!("{a} {b} {a}", a = 1, b = 2);
    let w = 6;
    println!("[{val:>w$}]", val = 7);
}
