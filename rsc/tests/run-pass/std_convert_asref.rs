//@ milestone: M6
//@ std-lite: oracle-only
// G70: AsRef and AsMut (P33: a user bound `S: AsRef<str>`): str, String,
// &&str, Vec, slices, Box, by bound and by the expected type; AsMut on a
// String and a Vec; a user type's own AsRef; std::convert by path.
use std::convert::{AsMut, AsRef};

fn shout<S: AsRef<str>>(s: S) -> usize {
    s.as_ref().len()
}

fn total<V: AsRef<[u32]>>(v: V) -> u32 {
    v.as_ref().iter().sum()
}

fn bump<V: AsMut<[u32]>>(mut v: V) -> V {
    for x in v.as_mut() {
        *x += 1;
    }
    v
}

struct Name {
    full: String,
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        &self.full
    }
}

fn greet<N: std::convert::AsRef<str>>(n: &N) -> String {
    format!("hi {}", n.as_ref())
}

fn main() {
    let owned = String::from("héllo");
    println!("{} {} {} {}", shout("abc"), shout(&owned), shout(owned.clone()), shout(&&"xy"));
    let bytes: &[u8] = owned.as_ref();
    let text: &str = owned.as_ref();
    println!("{:?} {}", bytes, text);
    let v = vec![1u32, 2, 3];
    println!("{} {} {}", total(&v), total(&v[1..]), total(v.clone()));
    println!("{:?}", bump(vec![7u32, 8]));
    let mut s = String::from("abc");
    // (G119: `AsMut::<str>::as_mut(&mut s)`'s trait argument isn't
    // used, E0599 on `&mut _`; the expected type picks the impl here)
    let m: &mut str = s.as_mut();
    println!("{} {}", m.len(), m.is_char_boundary(1));
    let b: Box<u8> = Box::new(5);
    let r: &u8 = b.as_ref();
    println!("{}", r);
    let n = Name { full: String::from("Ada L") };
    println!("{} {}", greet(&n), shout(n.as_ref()));
}
