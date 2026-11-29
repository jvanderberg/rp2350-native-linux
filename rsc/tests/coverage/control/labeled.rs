//@ rank: 3
//@ item: labeled break 'outer and continue 'outer
//@ src: Book 3.5
fn main() {
    let mut count = 0;
    'counting_up: loop {
        let mut remaining = 10;
        loop {
            if remaining == 9 {
                break;
            }
            if count == 2 {
                break 'counting_up;
            }
            remaining -= 1;
        }
        count += 1;
    }
    println!("count = {count}");
    'outer: for i in 0..4 {
        for j in 0..4 {
            if j > i { continue 'outer; }
            print!("{i}{j} ");
        }
    }
    println!();
}
