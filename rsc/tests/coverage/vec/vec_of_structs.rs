//@ rank: 2
//@ item: a Vec of structs, sorted by a field
//@ src: std
#[derive(Debug, Clone)]
struct Student { name: String, grade: u32 }
fn main() {
    let mut s = vec![
        Student { name: "Bo".into(), grade: 82 },
        Student { name: "Al".into(), grade: 95 },
        Student { name: "Cy".into(), grade: 82 },
    ];
    s.sort_by(|a, b| b.grade.cmp(&a.grade).then_with(|| a.name.cmp(&b.name)));
    for st in &s {
        println!("{} {}", st.name, st.grade);
    }
    let best = s.iter().max_by_key(|x| x.grade).unwrap();
    println!("{:?}", best);
}
