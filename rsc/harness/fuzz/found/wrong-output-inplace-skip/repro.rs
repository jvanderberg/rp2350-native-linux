fn main() {
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("a {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("b {}", x); x }).skip(2).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("c {}", x); x }).skip(5).map(|x| x + 1).collect();
    println!("{:?}", r);
    let r: Vec<u64> = (1u64..4).map(|x| { println!("d {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.iter().map(|&x| { println!("e {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let n = v.into_iter().map(|x| { println!("f {}", x); x }).skip(5).count();
    println!("{}", n);
}
