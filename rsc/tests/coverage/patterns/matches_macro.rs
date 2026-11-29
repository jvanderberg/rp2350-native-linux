//@ rank: 3
//@ item: matches!(x, A | B)
//@ src: std
#[derive(Debug)]
enum T { A, B(i32), C }
fn main() {
    let xs = [T::A, T::B(5), T::C, T::B(-1)];
    for x in &xs {
        println!("{} {} {}", matches!(x, T::A | T::C), matches!(x, T::B(n) if *n > 0), matches!(x, T::B(_)));
    }
    let c = 'k';
    println!("{}", matches!(c, 'a'..='z'));
}
