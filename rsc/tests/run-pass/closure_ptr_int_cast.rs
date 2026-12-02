//@ milestone: M6
// `as` between integers and thin raw pointers: a null made from 0, a
// pointer's address compared and round-tripped, a list ended by null.
struct Node {
    v: i32,
    next: *const Node,
}

fn sum(mut n: *const Node) -> i32 {
    let mut s = 0;
    while n != 0usize as *const Node {
        unsafe {
            s += (*n).v;
            n = (*n).next;
        }
    }
    s
}

fn main() {
    let a = Node { v: 1, next: 0 as *const Node };
    let b = Node { v: 2, next: &a };
    let c = Node { v: 4, next: &b as *const Node };
    println!("{}", sum(&c));
    let x = [10u32, 20, 30];
    let p = &x[0] as *const u32;
    let q = &x[2] as *const u32;
    let d = q as usize - p as usize;
    println!("{} {}", d, (p as usize) % 4);
    let r = (p as usize + 4) as *const u32;
    println!("{}", unsafe { *r });
    let mut y = [1u8, 2, 3];
    let m = &mut y as *mut [u8; 3] as *mut u8;
    let m2 = (m as usize + 1) as *mut u8;
    unsafe { *m2 = 9 };
    println!("{:?} {}", y, 0 as *const i32 == 0usize as *const i32);
    let lo = p as u8;
    println!("{}", lo as usize == (p as usize) & 0xff);
}
