//@ rank: 2
//@ item: copied, cloned
//@ src: std
fn main() {
    let v = vec![1, 2, 3];
    let w: Vec<i32> = v.iter().copied().collect();
    let s = vec![String::from("a")];
    let t: Vec<String> = s.iter().cloned().collect();
    let m = v.iter().copied().max();
    let first = s.first().cloned();
    println!("{:?} {:?} {:?} {:?}", w, t, m, first);
}
