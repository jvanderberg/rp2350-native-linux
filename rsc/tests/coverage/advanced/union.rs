//@ rank: 4
//@ item: a union
//@ src: RBE
#[repr(C)]
union IntOrFloat { i: u32, f: f32 }
fn main() {
    let u = IntOrFloat { f: 1.0 };
    let bits = unsafe { u.i };
    println!("{:#x}", bits);
}
