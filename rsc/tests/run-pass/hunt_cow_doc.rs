//@ milestone: M6
// B-hunt: Cow<str> returned borrowed or owned, a struct of Cow<'a, str> fields mutated through &mut self (to_mut, push), clone and into_owned, around later uses of the borrowed input
use std::borrow::Cow;
fn normalize(s: &str) -> Cow<'_, str> {
    if s.contains(' ') { Cow::Owned(s.replace(' ', "_")) } else { Cow::Borrowed(s) }
}
fn first_word<'a>(c: &'a Cow<'a, str>) -> &'a str { c.split('_').next().unwrap_or("") }
struct Doc<'a> { title: Cow<'a, str>, tags: Vec<Cow<'a, str>> }
impl<'a> Doc<'a> {
    fn tag(&mut self, t: &'a str) { self.tags.push(Cow::Borrowed(t)); }
    fn shout(&mut self) { let t = self.title.to_mut(); t.make_ascii_uppercase(); }
    fn longest(&self) -> &str { self.tags.iter().map(|t| t.as_ref()).max_by_key(|t| t.len()).unwrap_or("") }
}
fn main() {
    let input = String::from("hello big world");
    let a = normalize(&input);
    let b = normalize("plain");
    let fw = first_word(&a);
    let is_owned = matches!(a, Cow::Owned(_));
    println!("{} {} {} {}", a, b, fw, is_owned);
    let mut c = b.clone();
    c.to_mut().push('!');
    let owned: String = c.into_owned();
    let words = vec![String::from("x"), String::from("yy")];
    let mut d = Doc { title: Cow::Borrowed(&input), tags: Vec::new() };
    for w in &words { d.tag(w); }
    d.tag("zzz");
    d.shout();
    let l = d.longest().to_string();
    d.tags.push(Cow::Owned(format!("{}-{}", l, owned)));
    let total: usize = d.tags.iter().map(|t| t.len()).sum();
    println!("{} {:?} {} {}", d.title, d.tags, l, total);
    println!("{}", input);
}
