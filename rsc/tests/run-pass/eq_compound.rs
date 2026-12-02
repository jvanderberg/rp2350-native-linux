//@ milestone: M2
// `==` and `!=` on tuples, arrays, slices and derive(PartialEq) types
// (enums with data, nested structs, Option and Result); the operands are
// borrowed, so they stay usable.

#[derive(PartialEq, Debug, Clone, Copy)]
enum Shape {
    Dot,
    Circle(i32),
    Rect { w: i32, h: i32 },
}

#[derive(PartialEq, Debug)]
struct Named {
    name: &'static str,
    shape: Shape,
    tags: [u8; 3],
}

#[derive(PartialEq)]
struct Wrap(Named, (bool, char));

fn same(a: &[i32], b: &[i32]) -> bool {
    a == b
}

fn main() {
    let a = (1, 'x', true);
    let b = (1, 'x', false);
    println!("{} {}", a == b, a != b);
    let s = [Shape::Dot, Shape::Circle(3), Shape::Rect { w: 2, h: 5 }];
    let t = [Shape::Dot, Shape::Circle(3), Shape::Rect { w: 2, h: 5 }];
    println!("{} {}", s == t, s[1] == Shape::Circle(4));
    println!("{} {}", Shape::Rect { w: 2, h: 5 } == Shape::Rect { w: 2, h: 6 }, Shape::Dot != Shape::Circle(0));
    let n1 = Named { name: "a", shape: Shape::Dot, tags: [1, 2, 3] };
    let n2 = Named { name: "a", shape: Shape::Dot, tags: [1, 2, 3] };
    println!("{} {:?}", n1 == n2, n1);
    let n3 = Named { name: "b", ..n2 };
    println!("{} {}", n1 == n3, n1.shape == n3.shape);
    let w1 = Wrap(n1, (true, 'q'));
    let w2 = Wrap(Named { name: "a", shape: Shape::Dot, tags: [1, 2, 3] }, (true, 'q'));
    println!("{}", w1 == w2);
    let o: Option<i32> = Some(5);
    println!("{} {} {}", o == Some(5), o == None, None::<i32> == None);
    let v = [1, 2, 3, 4, 1, 2];
    println!("{} {} {} {}", same(&v[..2], &v[4..]), same(&v[..2], &v[1..3]), same(&v[..0], &[]), &v[1..3] == &[2, 3]);
    let r: Result<u8, &str> = Err("e");
    println!("{} {}", r == Err("e"), r == Ok(1));
    assert_eq!(r, Err("e"));
    assert_ne!(Shape::Circle(1), Shape::Circle(2));
    let words = ["x", "yy"];
    println!("{} {}", words == ["x", "yy"], words != ["x", "y"]);
    let nested = [[1u8, 2], [3, 4]];
    println!("{}", nested == [[1, 2], [3, 4]]);
    println!("{}", ((1, 2), [3]) == ((1, 2), [3]));
}
