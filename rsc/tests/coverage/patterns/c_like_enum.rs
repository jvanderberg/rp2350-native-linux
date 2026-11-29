//@ rank: 3
//@ item: discriminants A = 1, as i32
//@ src: RBE 3.2
#[derive(Debug, Clone, Copy)]
enum Number { Zero, One, Two }
#[derive(Debug, Clone, Copy)]
enum Color { Red = 0xff0000, Green = 0x00ff00, Blue = 0x0000ff }
#[derive(Debug)]
#[repr(u8)]
enum Small { A = 1, B = 5 }
fn main() {
    println!("zero is {}", Number::Zero as i32);
    println!("two is {}", Number::Two as i32);
    println!("roses are #{:06x}", Color::Red as i32);
    println!("violets are #{:06x}", Color::Blue as i32);
    println!("{} {:?} {:?}", Small::B as u8, Small::A, Number::One);
    let _ = Color::Green;
}
