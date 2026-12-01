//@ milestone: M6
// G176: a union of Copy fields: a one-field literal, reads in `unsafe`,
// writes anywhere, every field at offset 0 (the punning), its size the
// largest field's; Clone and Copy derived, inside a struct, by value
// through a fn, and methods
#[repr(C)]
union IntOrFloat { i: u32, f: f32 }
#[derive(Clone, Copy)]
union Wide { b: [u8; 8], w: u64, h: (u16, u16) }
struct Tagged { tag: u8, v: Wide }
impl Wide {
    fn low(&self) -> u8 { unsafe { self.b[0] } }
    fn set(&mut self, x: u64) { self.w = x; }
}
fn bump(mut w: Wide) -> Wide {
    unsafe { w.h.0 += 1; }
    w
}
fn main() {
    let u = IntOrFloat { f: 1.0 };
    let bits = unsafe { u.i };
    println!("{:#x}", bits);
    let mut v = IntOrFloat { i: 0 };
    v.i = 0x40490fdb;
    println!("{}", unsafe { v.f });
    let mut w = Wide { w: 0x0102_0304_0506_0708 };
    let c = w;
    w.set(0x1122);
    println!("{:?} {} {}", unsafe { c.b }, w.low(), unsafe { w.h.1 });
    let t = Tagged { tag: 7, v: bump(w) };
    println!("{} {:#x} {}", t.tag, unsafe { t.v.w }, std::mem::size_of::<Wide>());
    println!("{} {}", std::mem::size_of::<IntOrFloat>(), std::mem::align_of::<Wide>());
}
