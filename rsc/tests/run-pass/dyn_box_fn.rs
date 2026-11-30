//@ milestone: M6
// 3.4.12: `Box<dyn Fn(i32) -> i32>` from capturing closures, called and
// kept in a Vec; `&mut dyn FnMut` and `&dyn Fn` arguments.
fn apply(f: &dyn Fn(i32) -> i32, x: i32) -> i32 { f(x) }
fn repeat(f: &mut dyn FnMut(u32), n: u32) { for i in 0..n { f(i); } }
fn make(k: i32) -> Box<dyn Fn(i32) -> i32> { Box::new(move |x| x * k + 1) }
fn main() {
    let off = 10;
    let add: Box<dyn Fn(i32) -> i32> = Box::new(move |x| x + off);
    let fs: Vec<Box<dyn Fn(i32) -> i32>> = vec![add, make(3), Box::new(|x| -x)];
    for f in fs.iter() {
        println!("{} {}", f(2), apply(&**f, 5));
    }
    let mut seen = Vec::new();
    repeat(&mut |i| seen.push(i * i), 4);
    let mut sum = 0;
    let mut acc = |i: u32| sum += i;
    repeat(&mut acc, 5);
    println!("{:?} {}", seen, sum);
    let name = String::from("x");
    let g: &dyn Fn(i32) -> String = &|n| format!("{}{}", name, n);
    println!("{}", g(7));
}
