//@ rank: 2
//@ item: .. in struct/tuple patterns, _x
//@ src: Book 18.3
struct Point3 { x: i32, y: i32, z: i32 }
fn main() {
    let origin = Point3 { x: 0, y: 5, z: 9 };
    let Point3 { x, .. } = origin;
    match origin { Point3 { z, .. } => println!("z {z}") }
    let numbers = (2, 4, 8, 16, 32);
    let (first, .., last) = numbers;
    let (_, second, _, _, _) = numbers;
    let _unused = 5;
    println!("{x} {first} {last} {second} {}", origin.y);
}
