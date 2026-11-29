//@ rank: 1
//@ item: get(i) returning Option
//@ src: Book 8.1
fn main() {
    let v = vec![1, 2, 3, 4, 5];
    println!("{:?} {:?}", v.get(2), v.get(100));
    match v.get(2) {
        Some(third) => println!("The third element is {third}"),
        None => println!("There is no third element."),
    }
    let mut m = vec![1, 2];
    if let Some(x) = m.get_mut(1) { *x = 20; }
    println!("{:?} {:?}", m, v.get(1..3));
}
