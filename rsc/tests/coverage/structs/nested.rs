//@ rank: 1
//@ item: structs holding Vec, String and other structs
//@ src: Book 5
struct Address {
    city: String,
    zip: u32,
}
struct Person {
    name: String,
    tags: Vec<String>,
    address: Address,
    scores: [u8; 3],
}
fn main() {
    let mut p = Person {
        name: "Ann".to_string(),
        tags: vec!["a".to_string()],
        address: Address { city: "Oslo".to_string(), zip: 150 },
        scores: [1, 2, 3],
    };
    p.tags.push("b".to_string());
    p.address.zip += 1;
    println!("{} {:?} {} {} {}", p.name, p.tags, p.address.city, p.address.zip, p.scores[2]);
}
