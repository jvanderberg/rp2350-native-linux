//@ rank: 3
//@ item: the Book's ThreadPool: Box<dyn FnOnce() + Send> jobs over Arc<Mutex<Receiver>>, Drop joins the workers
//@ src: Book 21.2-21.3
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
type Job = Box<dyn FnOnce() + Send + 'static>;
struct Worker { id: usize, thread: Option<thread::JoinHandle<()>> }
impl Worker {
    fn new(id: usize, receiver: Arc<Mutex<mpsc::Receiver<Job>>>) -> Worker {
        let thread = thread::spawn(move || loop {
            let message = receiver.lock().unwrap().recv();
            match message {
                Ok(job) => job(),
                Err(_) => break,
            }
        });
        Worker { id, thread: Some(thread) }
    }
}
pub struct ThreadPool { workers: Vec<Worker>, sender: Option<mpsc::Sender<Job>> }
impl ThreadPool {
    pub fn new(size: usize) -> ThreadPool {
        assert!(size > 0);
        let (sender, receiver) = mpsc::channel();
        let receiver = Arc::new(Mutex::new(receiver));
        let mut workers = Vec::with_capacity(size);
        for id in 0..size {
            workers.push(Worker::new(id, Arc::clone(&receiver)));
        }
        ThreadPool { workers, sender: Some(sender) }
    }
    pub fn execute<F>(&self, f: F) where F: FnOnce() + Send + 'static {
        let job = Box::new(f);
        self.sender.as_ref().unwrap().send(job).unwrap();
    }
}
impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() {
                thread.join().unwrap();
            }
        }
        println!("joined {} workers", self.workers.len());
    }
}
fn main() {
    let results = Arc::new(Mutex::new(Vec::new()));
    {
        let pool = ThreadPool::new(3);
        for i in 0..8 {
            let r = Arc::clone(&results);
            pool.execute(move || r.lock().unwrap().push(i * 2));
        }
    }
    let mut v = results.lock().unwrap().clone();
    v.sort();
    println!("{:?} ids ok", v);
}
