//@ rank: 1
//@ item: split(','), split(", "), collect to Vec<&str>
//@ src: std
fn main() {
    let line = "a,b,,c";
    let parts: Vec<&str> = line.split(',').collect();
    println!("{:?}", parts);
    let parts2: Vec<&str> = "x, y, z".split(", ").collect();
    println!("{:?}", parts2);
    let nums: Vec<i32> = "1-2-3".split('-').map(|p| p.parse().unwrap()).collect();
    println!("{:?}", nums);
    let mut it = "k=v".split('=');
    println!("{:?} {:?} {:?}", it.next(), it.next(), it.next());
}
