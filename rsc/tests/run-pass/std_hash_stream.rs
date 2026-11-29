//@ milestone: M6
//@ std-lite: oracle-only
// Hash's impls through a user's Hasher that records each write: the same
// stream as rustc's for the integers, bool, char, str, String, tuples,
// slices, Vec, Option and Box; and a user's Hash impl. (usize and isize
// writes are recorded as values: the same on every target.)

use std::hash::{Hash, Hasher};

/// Each write's bytes; a usize or isize as its value (so the stream is
/// the same on 32 and 64 bits).
struct Rec {
    writes: Vec<String>,
}

impl Hasher for Rec {
    fn finish(&self) -> u64 {
        self.writes.len() as u64
    }
    fn write(&mut self, bytes: &[u8]) {
        self.writes.push(format!("{:?}", bytes));
    }
    fn write_usize(&mut self, i: usize) {
        self.writes.push(format!("usize {}", i));
    }
    fn write_isize(&mut self, i: isize) {
        self.writes.push(format!("isize {}", i));
    }
}

fn show<T: Hash + ?Sized>(what: &str, x: &T) {
    let mut r = Rec { writes: Vec::new() };
    x.hash(&mut r);
    println!("{}: {:?} ({})", what, r.writes, r.finish());
}

struct Point {
    x: i32,
    y: i32,
}

impl Hash for Point {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.hash(state);
        self.y.hash(state);
    }
}

fn main() {
    show("u8", &7u8);
    show("i16", &-2i16);
    show("u32", &0xdeadbeefu32);
    show("i64", &-1i64);
    show("usize", &258usize);
    show("isize", &-3isize);
    show("bool", &true);
    show("char", &'é');
    show("str", "hi");
    show("String", &String::from("hey"));
    show("&&str", &&"x");
    show("tuple", &(1u8, 'a', "b"));
    show("unit", &());
    show("slice u32", &[1u32, 2][..]);
    show("slice str", &["a", "bc"][..]);
    show("slice bool", &[true, false][..]);
    show("Vec", &vec![3u16, 4]);
    show("empty", &Vec::<u8>::new());
    show("Some", &Some(5u8));
    show("None", &None::<u8>);
    show("Box", &Box::new(9u32));
    show("Point", &Point { x: 1, y: -1 });
    show("Points", &vec![Point { x: 2, y: 3 }]);
}
