//@ milestone: M6
//@ std-lite: oracle-only
// G210: TryFrom<Vec<T>> for [T; N]: try_into() and <[T; N]>::try_from, the
// Vec back (its items and capacity) on a wrong length, non-Copy items moved
// once and dropped once, N = 0.
use std::cell::Cell;
use std::convert::{TryFrom, TryInto};

struct D<'a>(u8, &'a Cell<u32>);
impl<'a> Drop for D<'a> {
    fn drop(&mut self) {
        self.1.set(self.1.get() + 1);
    }
}

fn main() {
    let w: [String; 2] = vec![String::from("a"), String::from("b")].try_into().unwrap();
    println!("{:?}", w);
    let a = <[u8; 3]>::try_from(vec![1u8, 2, 3]).unwrap();
    println!("{:?}", a);

    let mut v = Vec::with_capacity(8);
    v.extend([1u16, 2, 3]);
    let r: Result<[u16; 2], Vec<u16>> = v.try_into();
    match r {
        Ok(x) => println!("ok {:?}", x),
        Err(back) => println!("err {:?} cap {}", back, back.capacity()),
    }

    let drops = Cell::new(0);
    let ds: [D; 2] = vec![D(7, &drops), D(8, &drops)].try_into().ok().unwrap();
    println!("{} {} drops {}", ds[0].0, ds[1].0, drops.get());
    drop(ds);
    println!("drops {}", drops.get());

    let e: [u8; 0] = Vec::<u8>::new().try_into().unwrap();
    println!("{:?}", e);
}
