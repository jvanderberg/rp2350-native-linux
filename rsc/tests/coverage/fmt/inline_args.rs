//@ rank: 1
//@ item: inline {x}, {x:?}
//@ src: std
fn main() {
    let name = "Ann";
    let age = 30;
    let v = vec![1, 2];
    println!("{name} is {age}");
    println!("{v:?} {name:?}");
    let pi = 3.14159;
    println!("{pi:.2} {age:>5} {age:05}");
}
