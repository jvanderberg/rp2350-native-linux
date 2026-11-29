//@ rank: 1
//@ item: block expressions as values
//@ src: Book 3.3
fn main() {
    let y = {
        let x = 3;
        x + 1
    };
    println!("{y}");
    let z = { 10 };
    let w = if y > 3 { { y * 2 } } else { 0 };
    println!("{z} {w}");
}
