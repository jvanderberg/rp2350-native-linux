//@ milestone: M6
// G35 (P's shape): `-> impl Iterator<Item = (&'a K, &'a V)> + 'a` from a generic
// method and fn, with a capturing closure in the hidden type (a caller's
// inference variables in the closure type's arguments).
struct M<K, V> { ks: Vec<K>, vs: Vec<V> }
impl<K: PartialOrd, V> M<K, V> {
    fn range<'a>(&'a self, lo: &'a K) -> impl Iterator<Item = (&'a K, &'a V)> + 'a {
        self.ks.iter().zip(self.vs.iter()).filter(move |(k, _)| *k >= lo)
    }
    fn iter(&self) -> impl Iterator<Item = (&K, &V)> + '_ { self.ks.iter().zip(self.vs.iter()) }
}
fn pairs<'a, K, V>(m: &'a M<K, V>) -> impl Iterator<Item = (&'a K, &'a V)> + 'a { m.ks.iter().zip(m.vs.iter()) }
fn main() {
    let m = M { ks: vec![1, 5, 9], vs: vec!["a", "b", "c"] };
    let lo = 4;
    for (k, v) in m.range(&lo) { println!("{} {}", k, v); }
    let n = m.iter().count(); println!("{}", n);
    let first: Vec<&str> = pairs(&m).map(|(_, v)| *v).collect(); println!("{:?}", first);
}
