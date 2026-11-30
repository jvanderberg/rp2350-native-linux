//@ milestone: M6
//@ std-lite: oracle-only
// G138, part 1: partition and unzip (trait methods), G9's Extend<&T> for
// Vec<T> (partition from `&T` items, extend(&[..])), str's replacen
// (alloc's capacity 32) and rsplit_once. rposition waits on S's G189.
// Items, closure call order, capacities, and empty inputs.
fn main() {
    let v = vec![3, 7, 2, 7, 1];
    let e: Vec<i32> = Vec::new();
    let mut calls = Vec::new();
    let (even, odd): (Vec<i32>, Vec<i32>) = v.iter().partition(|&&x| {
        calls.push(x);
        x % 2 == 0
    });
    println!("{:?} {:?} {:?} {} {}", even, odd, calls, even.capacity() >= even.len(), odd.len());
    let (n, c): (Vec<i32>, Vec<char>) = vec![(1, 'a'), (2, 'b'), (3, 'c')].into_iter().unzip();
    println!("{:?} {:?} {} {}", n, c, n.capacity(), c.capacity());
    let (a, b): (Vec<u8>, Vec<u8>) = e.iter().map(|&x| (x as u8, 0u8)).unzip();
    println!("{:?} {:?}", a, b);
    let mut w = vec![1u8];
    w.extend(&[2u8, 3]);
    w.extend([4u8, 5, 6].iter());
    w.extend(vec![7u8, 8, 9].iter().filter(|&&x| x != 8));
    println!("{:?} {}", w, w.capacity());
    let s = "a-b-c-d";
    let r2 = s.replacen('-', "+", 2);
    let r0 = s.replacen("-", "==", 0);
    let r9 = s.replacen("-", "", 9);
    println!("{} {} {} {} {} {}", r2, r2.capacity(), r0, r0.capacity(), r9, "".replacen("", "x", 3));
    println!("{}", "aaa".replacen("aa", "b", 5));
    println!("{:?} {:?} {:?}", s.rsplit_once('-'), s.rsplit_once("b-"), s.rsplit_once('z'));
    println!("{:?} {:?}", "k=v=w".rsplit_once(|c| c == '='), "x".rsplit_once(""));
}
