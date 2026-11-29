//@ rank: 1
//@ item: break value out of loop
//@ src: Book 3.5
fn main() {
    let mut counter = 0;
    let result = loop {
        counter += 1;
        if counter == 10 {
            break counter * 2;
        }
    };
    println!("{result}");
}
