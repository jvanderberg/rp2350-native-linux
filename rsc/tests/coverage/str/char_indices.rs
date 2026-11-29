//@ rank: 2
//@ item: char_indices
//@ src: std
fn main() {
    for (i, c) in "aé😀b".char_indices() {
        print!("{i}:{c} ");
    }
    println!();
    let s = "hello";
    let pos: Vec<usize> = s.char_indices().filter(|(_, c)| *c == 'l').map(|(i, _)| i).collect();
    println!("{:?}", pos);
}
