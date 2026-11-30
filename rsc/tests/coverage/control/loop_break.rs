//@ rank: 1
//@ item: loop with break, continue
//@ src: Book 3.5
fn main() {
    let mut count = 0;
    loop {
        count += 1;
        if count % 2 == 0 {
            continue;
        }
        if count > 7 {
            break;
        }
        println!("{count}");
    }
}
