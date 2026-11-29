//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/enum-discr.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

enum Animal {
    Cat = 0,
    Dog = 1,
    Horse = 2,
    Snake = 3,
}

enum Hero {
    Batman = -1,
    Superman = -2,
    Ironman = -3,
    Spiderman = -4
}

pub fn main() {
    let pet: Animal = Animal::Snake;
    let hero: Hero = Hero::Superman;
    assert_eq!(pet as usize, 3);
    assert_eq!(hero as isize, -2);
}
