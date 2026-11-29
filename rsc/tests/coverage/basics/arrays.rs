//@ rank: 1
//@ item: [T; N], [0; N], index, .len(), for over an array
//@ src: Book 3.2
fn main() {
    let a = [1, 2, 3, 4, 5];
    let months = ["Jan", "Feb", "Mar"];
    let zeros = [0u8; 4];
    println!("{} {} {}", a[0], a.len(), months[2]);
    println!("{:?} {:?}", zeros, a);
    let mut sum = 0;
    for x in a {
        sum += x;
    }
    for m in &months {
        print!("{m} ");
    }
    println!("{sum}");
    let mut b = [[0; 3]; 2];
    b[1][2] = 7;
    println!("{:?}", b);
}
