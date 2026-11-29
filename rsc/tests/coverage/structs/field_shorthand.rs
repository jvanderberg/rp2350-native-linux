//@ rank: 1
//@ item: field init shorthand
//@ src: Book 5.1
struct User {
    username: String,
    email: String,
    active: bool,
}
fn build_user(email: String, username: String) -> User {
    User { username, email, active: true }
}
fn main() {
    let u = build_user(String::from("a@b.c"), String::from("ab"));
    println!("{} {} {}", u.username, u.email, u.active);
}
