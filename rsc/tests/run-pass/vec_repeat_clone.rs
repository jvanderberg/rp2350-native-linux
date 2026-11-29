//@ milestone: M5
// vec![x; n] of a Clone type that isn't Copy: n - 1 clones, then x moved
// in (dropped when n is 0), as std's from_elem.
struct Noisy {
    id: u32,
}

impl Clone for Noisy {
    fn clone(&self) -> Noisy {
        println!("clone {}", self.id);
        Noisy { id: self.id + 10 }
    }
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.id);
    }
}

#[derive(Clone, Debug)]
struct P {
    a: u8,
    b: (u8, u8),
}

fn rows<T: Clone>(x: T, n: usize) -> Vec<T> {
    vec![x; n]
}

fn main() {
    let v = vec![Noisy { id: 1 }; 3];
    println!("len {}", v.len());
    let e = vec![Noisy { id: 2 }; 0];
    println!("empty {}", e.len());
    let one = vec![Noisy { id: 3 }; 1];
    println!("one {}", one[0].id);
    let ps = vec![P { a: 1, b: (2, 3) }; 2];
    println!("{:?}", ps[1]);
    let g = rows(Noisy { id: 4 }, 2);
    println!("generic {} {}", g[0].id, g[1].id);
    println!("end");
}
