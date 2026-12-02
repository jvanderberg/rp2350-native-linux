//@ rank: 1
//@ item: bool and char values, &&, ||, !
//@ src: Book 3.2
fn main() {
    let t = true;
    let f: bool = false;
    println!("{} {} {} {}", t && f, t || f, !t, t ^ f);
    let c = 'z';
    let z: char = 'ℤ';
    let heart = '😻';
    println!("{c} {z} {heart}");
    println!("{}", c > 'a');
}
