//@ milestone: M5
// Vec<T>: the M5 API, capacities included (they follow RawVec's growth).

fn show(v: &Vec<i32>) {
    print!("len {} cap {} [", v.len(), v.capacity());
    for i in 0..v.len() {
        if i > 0 {
            print!(", ");
        }
        print!("{}", v[i]);
    }
    println!("]");
}

fn main() {
    let mut v: Vec<i32> = Vec::new();
    println!("{} {} {}", v.len(), v.is_empty(), v.capacity());
    for i in 0..10 {
        v.push(i * i);
        print!("{} ", v.capacity());
    }
    println!();
    show(&v);
    println!("{:?} {:?}", v.pop(), v.len());
    v[0] = 100;
    v[1] += 5;
    show(&v);
    println!("{:?} {:?}", v.get(2), v.get(9));
    if let Some(x) = v.get_mut(3) {
        *x = -3;
    }
    println!("{:?}", v.get_mut(20));
    println!("{:?} {:?}", v.first(), v.last());
    v.insert(0, 7);
    v.insert(v.len(), 8);
    v.insert(4, 9);
    show(&v);
    println!("{} {}", v.remove(0), v.remove(v.len() - 1));
    show(&v);
    println!("{}", v.swap_remove(1));
    show(&v);
    let tail = v.split_off(5);
    show(&v);
    show(&tail);
    v.truncate(10);
    v.truncate(2);
    show(&v);
    v.extend_from_slice(&[1, 2, 3]);
    show(&v);
    let s = v.as_slice();
    println!("{} {}", s.len(), s[4]);
    let m = v.as_mut_slice();
    m[0] = 42;
    show(&v);
    v.clear();
    show(&v);
    println!("{:?} {:?} {:?}", v.pop(), v.first(), v.last());

    let mut w: Vec<i32> = Vec::with_capacity(3);
    println!("{} {}", w.len(), w.capacity());
    w.push(1);
    w.push(2);
    w.push(3);
    w.push(4);
    println!("{} {}", w.len(), w.capacity());
    w.reserve(10);
    println!("{}", w.capacity());
    w.reserve_exact(30);
    println!("{}", w.capacity());

    // element sizes 1, 8, 2000: different minimum capacities
    let mut b: Vec<u8> = Vec::new();
    b.push(1);
    let mut l: Vec<u64> = Vec::new();
    l.push(1);
    let mut big: Vec<[u8; 2000]> = Vec::new();
    big.push([7; 2000]);
    println!("{} {} {} {}", b.capacity(), l.capacity(), big.capacity(), big[0][1999]);
    let mut z: Vec<()> = Vec::new();
    z.push(());
    z.push(());
    println!("{} {} {:?}", z.len(), z.capacity() == usize::MAX, z.pop());

    let mut nested: Vec<Vec<i32>> = Vec::new();
    for i in 0..4 {
        let mut row = Vec::new();
        for j in 0..i {
            row.push(j);
        }
        nested.push(row);
    }
    for i in 0..nested.len() {
        show(&nested[i]);
    }
    nested[2].push(99);
    show(&nested[2]);
}
