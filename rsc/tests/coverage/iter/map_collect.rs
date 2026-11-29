//@ rank: 1
//@ item: iter().map(..).collect::<Vec<_>>()
//@ src: Book 13.2
fn main() {
    let v1: Vec<i32> = vec![1, 2, 3];
    let v2: Vec<_> = v1.iter().map(|x| x + 1).collect();
    let v3 = v1.iter().map(|x| x * x).collect::<Vec<i32>>();
    let strs: Vec<String> = v1.iter().map(|x| format!("<{x}>")).collect();
    println!("{:?} {:?} {:?}", v2, v3, strs);
}
