//@ rank: 4
//@ item: *const T and *mut T deref in unsafe
//@ src: Book 19.1
fn main() {
    let mut num = 5;
    let r1 = &num as *const i32;
    let r2 = &mut num as *mut i32;
    unsafe {
        *r2 += 1;
        println!("r1 is: {}", *r1);
    }
    let v = vec![10, 20, 30];
    let p = v.as_ptr();
    unsafe { println!("{} {}", *p.add(1), *p.offset(2)); }
    println!("{}", r1.is_null());
}
