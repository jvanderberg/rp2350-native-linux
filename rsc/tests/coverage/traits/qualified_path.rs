//@ rank: 4
//@ item: <Dog as Animal>::name(), Trait::method(&x)
//@ src: Book 19.2
trait Pilot { fn fly(&self) -> String; }
trait Wizard { fn fly(&self) -> String; }
struct Human;
impl Pilot for Human { fn fly(&self) -> String { "captain".into() } }
impl Wizard for Human { fn fly(&self) -> String { "up!".into() } }
impl Human { fn fly(&self) -> String { "waving arms".into() } }
trait Animal { fn baby_name() -> String; }
struct Dog;
impl Dog { fn baby_name() -> String { String::from("Spot") } }
impl Animal for Dog { fn baby_name() -> String { String::from("puppy") } }
fn main() {
    let p = Human;
    println!("{} {} {}", Pilot::fly(&p), Wizard::fly(&p), p.fly());
    println!("{} {}", Dog::baby_name(), <Dog as Animal>::baby_name());
    println!("{}", <i32 as std::str::FromStr>::from_str("7").unwrap());
}
