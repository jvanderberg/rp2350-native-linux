//@ milestone: M6
// G81's builders: Formatter's debug_struct, debug_tuple, debug_list,
// debug_set and debug_map, `{:?}` and `{:#?}` (nested, indented through
// the inner values' own Debug), finish_non_exhaustive, the empty and
// one-field forms, the spec reaching the fields (`{:#x?}`, width).
use std::fmt;

struct Point {
    x: i32,
    y: i32,
}

impl fmt::Debug for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Point").field("x", &self.x).field("y", &self.y).finish()
    }
}

struct Line(Point, Point, &'static str);

impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Line").field(&self.0).field(&self.1).field(&self.2).finish()
    }
}

struct Bag {
    items: Vec<u32>,
    tags: Vec<&'static str>,
    pairs: Vec<(&'static str, Point)>,
}

impl fmt::Debug for Bag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Bag")?;
        f.debug_list().entries(self.items.iter()).entry(&99).finish()?;
        f.debug_set().entries(self.tags.iter()).finish()?;
        f.debug_map().entries(self.pairs.iter().map(|(k, v)| (k, v))).key(&"last").value(&0).finish()
    }
}

struct Hidden {
    a: u8,
}

impl fmt::Debug for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hidden").field("a", &self.a).finish_non_exhaustive()
    }
}

struct Empties;

impl fmt::Debug for Empties {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S").finish()?;
        f.debug_struct("N").finish_non_exhaustive()?;
        f.debug_tuple("T").finish()?;
        f.debug_tuple("").field(&1).finish()?;
        f.debug_tuple("").field(&1).field(&2).finish()?;
        f.debug_tuple("U").finish_non_exhaustive()?;
        f.debug_tuple("V").field(&'v').finish_non_exhaustive()?;
        f.debug_list().finish()?;
        f.debug_list().finish_non_exhaustive()?;
        f.debug_list().entry(&1).finish_non_exhaustive()?;
        f.debug_set().finish_non_exhaustive()?;
        f.debug_map().finish()?;
        f.debug_map().entry(&1, &"one").finish_non_exhaustive()
    }
}

fn main() {
    let p = Point { x: 1, y: -2 };
    println!("{:?}", p);
    println!("{:#?}", p);
    let l = Line(Point { x: 0, y: 0 }, Point { x: 3, y: 4 }, "a\nb");
    println!("{:?}", l);
    println!("{:#?}", l);
    let b = Bag { items: vec![1, 2], tags: vec!["t"], pairs: vec![("p", Point { x: 5, y: 6 })] };
    println!("{:?}", b);
    println!("{:#?}", b);
    println!("{:?} {:#?}", Hidden { a: 7 }, Hidden { a: 8 });
    println!("{:?}", Empties);
    println!("{:#?}", Empties);
    // the spec reaches the fields
    println!("{:x?} {:#x?}", Point { x: 255, y: 16 }, Point { x: 255, y: 16 });
    println!("{:5?}", Point { x: 1, y: 2 });
    // inside the compiler's own {:#?}
    println!("{:#?}", vec![Some(Point { x: 9, y: 9 })]);
    println!("{:#?}", (Hidden { a: 1 }, [Line(Point { x: 1, y: 1 }, Point { x: 2, y: 2 }, "")]));
}
