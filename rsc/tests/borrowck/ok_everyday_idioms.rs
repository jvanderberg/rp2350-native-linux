//@ milestone: M6
//@ expect: accept
// Everyday idioms: entry().or_default(), get_mut then insert, a method
// reading self inside a `&mut self` method's argument, last_mut, a word
// borrowed then the String grown, nested Vec indexing, Option
// get_or_insert_with/as_mut/take, a recursive enum by & and &mut,
// retain/max_by_key, a while-let stack, and a parser handing out
// `&'a str` slices of its source while advancing.
use std::collections::HashMap;
struct Q { items: Vec<i32>, cap: usize } impl Q { fn len(&self) -> usize { self.items.len() } fn push(&mut self, x: i32) { if self.len() < self.cap { self.items.push(x); } } fn top(&mut self) -> Option<&mut i32> { self.items.last_mut() } }
fn first_word(s: &str) -> &str { s.split_whitespace().next().unwrap_or("") }
#[derive(Debug)] enum Tree { Leaf(i32), Node(Box<Tree>, Box<Tree>) } fn sum(t: &Tree) -> i32 { match t { Tree::Leaf(x) => *x, Tree::Node(l, r) => sum(l) + sum(r) } } fn bump(t: &mut Tree) { match t { Tree::Leaf(x) => *x += 1, Tree::Node(l, r) => { bump(l); bump(r); } } }
struct Parser<'a> { src: &'a str, pos: usize } impl<'a> Parser<'a> { fn peek(&self) -> Option<char> { self.src[self.pos..].chars().next() } fn ident(&mut self) -> &'a str { let start = self.pos; while let Some(c) = self.peek() { if !c.is_alphanumeric() { break; } self.pos += c.len_utf8(); } &self.src[start..self.pos] } }
fn case_1() { let mut m: HashMap<String, Vec<u32>> = HashMap::new(); for (k, v) in [("a", 1), ("b", 2), ("a", 3)] { m.entry(k.to_string()).or_default().push(v); } if let Some(v) = m.get_mut("a") { v.sort(); } else { m.insert("a".into(), vec![]); } println!("{:?}", m.get("a")); }
fn case_3() { let mut q = Q { items: vec![], cap: 3 }; q.push(1); q.push(q.len() as i32); if let Some(t) = q.top() { *t += 10; } q.items.push(q.items[0]); println!("{:?}", q.items); }
fn case_4() { let mut s = String::from("hello world"); let w = first_word(&s).to_string(); s.push_str("!"); let n = first_word(&s).len(); println!("{} {} {}", w, n, s); }
fn case_5() { let mut grid = vec![vec![0; 3]; 3]; for i in 0..3 { for j in 0..3 { grid[i][j] = i * 3 + j; } } let n = grid.len(); let last = grid[n - 1][2]; grid[0][0] = last; let row = &mut grid[1]; row[1] = 99; let total: usize = grid.iter().map(|r| r.iter().sum::<usize>()).sum(); println!("{}", total); }
fn case_6() { let mut opt: Option<Vec<i32>> = None; opt.get_or_insert_with(Vec::new).push(1); if let Some(v) = opt.as_mut() { v.push(2); } let n = opt.as_ref().map_or(0, |v| v.len()); opt.take(); println!("{} {:?}", n, opt); }
fn case_7() { let mut t = Tree::Node(Box::new(Tree::Leaf(1)), Box::new(Tree::Node(Box::new(Tree::Leaf(2)), Box::new(Tree::Leaf(3))))); bump(&mut t); println!("{}", sum(&t)); }
fn case_8() { let mut words = vec![String::from("b"), String::from("a")]; words.sort(); let joined = words.join(","); words.retain(|w| w != "a"); let longest = words.iter().max_by_key(|w| w.len()).cloned(); words.push(joined); println!("{:?} {:?}", longest, words); }
fn case_9() { let mut stack = vec![1]; while let Some(top) = stack.pop() { if top < 4 { stack.push(top + 1); stack.push(top + 2); } } let mut v = vec![3, 1, 2]; let m = *v.iter().max().unwrap(); v.iter_mut().for_each(|x| *x = m - *x); println!("{:?}", v); }
fn case_10() { let s = String::from("abc def"); let mut p = Parser { src: &s, pos: 0 }; let a = p.ident(); p.pos += 1; let b = p.ident(); println!("{} {}", a, b); }
fn main() {
    case_1();
    case_3();
    case_4();
    case_5();
    case_6();
    case_7();
    case_8();
    case_9();
    case_10();
}
