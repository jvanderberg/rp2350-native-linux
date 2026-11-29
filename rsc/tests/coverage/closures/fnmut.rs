//@ rank: 2
//@ item: an FnMut counter
//@ src: Book 13.1
fn main() {
    let mut count = 0;
    let mut inc = || {
        count += 1;
        count
    };
    inc();
    inc();
    println!("{}", inc());
    println!("{count}");
    let mut list = vec![1, 2, 3];
    let mut borrows_mutably = || list.push(7);
    borrows_mutably();
    println!("{:?}", list);
}
