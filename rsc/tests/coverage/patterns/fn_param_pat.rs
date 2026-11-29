//@ rank: 2
//@ item: fn f(&(x, y): &(i32, i32))
//@ src: Book 18.1
fn print_coordinates(&(x, y): &(i32, i32)) {
    println!("Current location: ({x}, {y})");
}
struct P { x: i32, y: i32 }
fn sum(P { x, y }: P) -> i32 { x + y }
fn main() {
    let point = (3, 5);
    print_coordinates(&point);
    println!("{}", sum(P { x: 1, y: 2 }));
    let pts = vec![(1, 2), (3, 4)];
    let total: i32 = pts.iter().map(|&(a, b)| a * b).sum();
    println!("{total}");
}
