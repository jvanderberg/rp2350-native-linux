//@ rank: 2
//@ item: while let Some(x) = stack.pop()
//@ src: Book 18.1
fn main() {
    let mut stack = vec![1, 2, 3];
    while let Some(top) = stack.pop() {
        println!("{top}");
    }
    let mut n = Some(0);
    while let Some(i) = n {
        n = if i < 3 { Some(i + 1) } else { None };
        print!("{i} ");
    }
    println!();
}
