//@ rank: 2
//@ item: a generic enum of the user's own
//@ src: Book 10.1
#[derive(Debug)]
enum Tree<T> { Leaf(T), Node(Vec<Tree<T>>) }
impl<T: Copy + std::ops::Add<Output = T> + Default> Tree<T> {
    fn sum(&self) -> T {
        match self {
            Tree::Leaf(v) => *v,
            Tree::Node(kids) => kids.iter().fold(T::default(), |a, k| a + k.sum()),
        }
    }
}
#[derive(Debug)]
enum Either<L, R> { Left(L), Right(R) }
fn main() {
    let t = Tree::Node(vec![Tree::Leaf(1), Tree::Node(vec![Tree::Leaf(2), Tree::Leaf(3)])]);
    println!("{}", t.sum());
    let e: Vec<Either<i32, String>> = vec![Either::Left(1), Either::Right("r".into())];
    println!("{:?}", e);
}
