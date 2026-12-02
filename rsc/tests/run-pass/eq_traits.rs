//@ milestone: M5
// PartialEq and Eq: std::cmp's traits. `==` on scalars is built in; on
// other types it calls PartialEq::eq: a user impl, or compiler-known for
// tuples, arrays, slices and derived ADTs. `!=` calls `ne`.
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
enum Color {
    Red,
    Rgb(u8, u8, u8),
}

// equal when the ids match, whatever the note says
struct Tagged {
    id: u32,
    note: &'static str,
}

impl PartialEq for Tagged {
    fn eq(&self, other: &Tagged) -> bool {
        println!("Tagged::eq {} {}", self.id, other.id);
        self.id == other.id
    }
}

struct Loud(i32);

impl PartialEq for Loud {
    fn eq(&self, other: &Loud) -> bool {
        self.0 == other.0
    }
    fn ne(&self, other: &Loud) -> bool {
        println!("Loud::ne");
        self.0 != other.0
    }
}

// a field with a user impl inside a derived one
#[derive(PartialEq)]
struct Outer {
    t: Tagged,
    c: Color,
}

struct Meters(u32);
struct Feet(u32);

impl PartialEq<Feet> for Meters {
    fn eq(&self, other: &Feet) -> bool {
        self.0 * 3 == other.0
    }
}

fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

fn differ<T: PartialEq>(a: T, b: T) -> bool {
    a != b
}

fn all_eq<T: Eq>(xs: &[T]) -> bool {
    let mut i = 1;
    while i < xs.len() {
        if xs[i] != xs[0] {
            return false;
        }
        i += 1;
    }
    true
}

fn main() {
    println!("{} {}", Color::Red == Color::Red, Color::Rgb(1, 2, 3) == Color::Rgb(1, 2, 4));
    let a = Tagged { id: 1, note: "x" };
    let b = Tagged { id: 1, note: "y" };
    println!("{} {} {}", a == b, a != b, a.note);
    println!("{}", Loud(1) != Loud(2));
    let o1 = Outer { t: Tagged { id: 2, note: "p" }, c: Color::Red };
    let o2 = Outer { t: Tagged { id: 2, note: "q" }, c: Color::Red };
    println!("{}", o1 == o2);
    println!("{} {}", Meters(2) == Feet(6), Meters(2) == Feet(5));
    println!("{} {}", same(&Color::Red, &Color::Rgb(0, 0, 0)), same(&(1u8, 'a'), &(1u8, 'a')));
    println!("{} {}", differ(Loud(3), Loud(3)), differ([1, 2], [1, 3]));
    println!("{} {}", all_eq(&[Color::Red, Color::Red]), all_eq(&[1u8, 1, 2]));
    let arr = [Tagged { id: 5, note: "" }, Tagged { id: 6, note: "" }];
    let arr2 = [Tagged { id: 5, note: "" }, Tagged { id: 7, note: "" }];
    println!("{}", arr == arr2);
    let t1 = (Color::Red, "abc", 1.5f64);
    println!("{}", t1 == (Color::Red, "abc", 1.5));
    let s1: &[Color] = &[Color::Red];
    println!("{} {}", s1 == &[Color::Red], Some(Color::Red) == None);
    println!("{}", PartialEq::eq(&3u8, &3u8));
}
