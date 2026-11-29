//@ rank: 2
//@ item: {:x}, {:X}, {:o}, {:b}, {:#x}, {:08b}
//@ src: RBE 1.2
fn main() {
    let n = 255;
    println!("{:x} {:X} {:o} {:b}", n, n, n, n);
    println!("{:#x} {:#X} {:#o} {:#b}", n, n, n, n);
    println!("{:08b} {:04x} {:#010b}", 5, 255, 5);
    println!("{:x} {:b}", -1i8, -2i8);
    println!("{:x}", u64::MAX);
}
