// Debug for derived types, compact and pretty, with specs that reach the fields.
#![allow(dead_code)]
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug)] struct Point { x: i32, y: i32 }
#[derive(Debug)] struct Wrap(i64, &'static str);
#[derive(Debug)] struct Unit;
#[derive(Debug)] struct Empty {}
#[derive(Debug)] enum Shape { Empty, Circle(f64), Rect { w: u32, h: u32 }, Pair(Point, Option<char>) }
#[derive(Debug)] struct Nested {
    name: &'static str, pts: Vec<Point>, s: Shape, t: (i32, bool), one: (u8,),
    unit: (), u: Unit, m: BTreeMap<&'static str, i32>, set: BTreeSet<u8>, none: Option<i32>,
    v: Vec<i32>, e: Empty,
}
fn main() {
    let p = Point { x: 1, y: -2 };
    println!("{:?}", p);
    println!("{:5?}|{:<4?}|{:x?}|{:#x?}", p, p, Point { x: 255, y: 16 }, Wrap(-1, "q\n"));
    println!("{:?} {:?} {:?} {:?}", Wrap(7, "a\"b"), Unit, Empty {}, ());
    println!("{:?} {:?} {:?} {:?}", Shape::Empty, Shape::Circle(1.0), Shape::Rect { w: 3, h: 4 }, Shape::Pair(Point { x: 0, y: 0 }, Some('z')));
    println!("{:?} {:?} {:?} {:6?}|", (1,), (1, "two", 3.5), ((), ((),)), ());
    let n = Nested {
        name: "n", pts: vec![Point { x: 1, y: 2 }, Point { x: 3, y: 4 }], s: Shape::Rect { w: 5, h: 6 },
        t: (-7, true), one: (8,), unit: (), u: Unit,
        m: [("a", 1), ("b", 2)].into_iter().collect(), set: [3, 1, 2].into_iter().collect(), none: None,
        v: vec![], e: Empty {},
    };
    println!("{:?}", n);
    println!("{:#?}", n);
    println!("{:#?}", (1,));
    println!("{:#?} {:#?} {:#?}", Unit, Shape::Circle(-0.5), Wrap(1, "multi\nline"));
    println!("{:#X?}", Some(Point { x: 10, y: 11 }));
    println!("{:#?}", vec![vec![1, 2], vec![]]);
    println!("{:#?}", BTreeMap::<i32, i32>::new());
}
