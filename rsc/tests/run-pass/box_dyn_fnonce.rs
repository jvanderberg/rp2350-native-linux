//@ milestone: M6
// G243: calling a Box<dyn FnOnce(..) -> R>: through the vtable's FnOnce
// slot, which takes the box (the closure moved out or borrowed by its
// kind, the box freed); captures dropped exactly once
struct Noisy(&'static str);
impl Noisy {
    fn len(&self) -> usize { self.0.len() }
}
impl Drop for Noisy {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
type Job = Box<dyn FnOnce() + Send + 'static>;
struct Pool { jobs: Vec<Job>, done: Option<Box<dyn FnOnce(usize) -> String>> }
fn run(f: Box<dyn FnOnce(String) -> usize>) -> usize { f(String::from("abc")) }
fn main() {
    let b: Box<dyn FnOnce() -> i32> = Box::new(|| 7);
    println!("{}", b());
    // an FnOnce closure: its capture moved out by the body
    let s = String::from("xy");
    println!("{}", run(Box::new(move |t| { let mine = s; t.len() + mine.len() })));
    // an Fn closure called once: its capture dropped after the call
    let n = Noisy("fn-capture");
    let f: Box<dyn FnOnce() -> usize> = Box::new(move || n.len());
    println!("before");
    println!("{}", f());
    println!("after");
    // an FnMut closure as FnOnce
    let mut count = 0;
    let m: Box<dyn FnOnce() -> i32> = Box::new(move || { count += 5; count });
    println!("{}", m());
    // a consumed capture: the body drops it, not the shim
    let q = Noisy("consumed");
    let g: Box<dyn FnOnce()> = Box::new(move || { let x = q; println!("got {}", x.0); });
    g();
    println!("after consumed");
    // never called: dropped with the box
    let unused: Box<dyn FnOnce()> = { let u = Noisy("unused"); Box::new(move || drop(u)) };
    drop(unused);
    // a job queue (the Book's thread pool shape)
    let mut pool = Pool { jobs: Vec::new(), done: None };
    for i in 0..3 {
        let tag = format!("job{}", i);
        pool.jobs.push(Box::new(move || println!("run {}", tag)));
    }
    pool.done = Some(Box::new(|k| format!("{} jobs done", k)));
    let k = pool.jobs.len();
    while let Some(job) = pool.jobs.pop() {
        job();
    }
    if let Some(d) = pool.done.take() {
        println!("{}", d(k));
    }
}
