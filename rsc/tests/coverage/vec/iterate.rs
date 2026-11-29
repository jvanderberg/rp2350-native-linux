//@ rank: 1
//@ item: for x in &v, &mut v, v
//@ src: Book 8.1
fn main() {
    let mut v = vec![100, 32, 57];
    for i in &v {
        print!("{i} ");
    }
    for i in &mut v {
        *i += 50;
    }
    for i in v.iter() { print!("{i} "); }
    let mut total = 0;
    for i in v {
        total += i;
    }
    println!("{total}");
}
