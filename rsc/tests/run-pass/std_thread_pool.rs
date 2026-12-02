//@ milestone: M6
//@ std-lite: oracle-only
// The Book's ch. 21 thread pool: workers share an Arc<Mutex<Receiver>>
// of boxed FnOnce jobs; dropping the pool closes the channel and joins
// them. Results come back over a second channel, sorted (the workers'
// order varies).
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

type Job = Box<dyn FnOnce() + Send + 'static>;

struct Worker {
    id: usize,
    thread: thread::JoinHandle<usize>,
}

impl Worker {
    fn new(id: usize, receiver: Arc<Mutex<mpsc::Receiver<Job>>>) -> Worker {
        let thread = thread::spawn(move || {
            let mut done = 0;
            loop {
                let message = receiver.lock().unwrap().recv();
                match message {
                    Ok(job) => {
                        job();
                        done += 1;
                    }
                    Err(_) => break,
                }
            }
            done
        });
        Worker { id, thread }
    }
}

struct ThreadPool {
    workers: Vec<Worker>,
    sender: Option<mpsc::Sender<Job>>,
}

impl ThreadPool {
    fn new(size: usize) -> ThreadPool {
        assert!(size > 0);
        let (sender, receiver) = mpsc::channel();
        let receiver = Arc::new(Mutex::new(receiver));
        let mut workers = Vec::with_capacity(size);
        for id in 0..size {
            workers.push(Worker::new(id, Arc::clone(&receiver)));
        }
        ThreadPool { workers, sender: Some(sender) }
    }

    fn execute<F>(&self, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let job = Box::new(f);
        self.sender.as_ref().unwrap().send(job).unwrap();
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());
        let mut total = 0;
        for worker in self.workers.drain(..) {
            let n = worker.thread.join().unwrap();
            assert!(worker.id < 4);
            total += n;
        }
        println!("Shutting down: {} jobs run", total);
    }
}

fn main() {
    let (tx, rx) = mpsc::channel();
    {
        let pool = ThreadPool::new(4);
        for i in 0..10u64 {
            let tx = tx.clone();
            pool.execute(move || {
                let mut f = (0u64, 1u64);
                for _ in 0..i * 3 {
                    f = (f.1, f.0 + f.1);
                }
                tx.send((i, f.0)).unwrap();
            });
        }
    }
    drop(tx);
    let mut r: Vec<(u64, u64)> = rx.iter().collect();
    r.sort();
    for (i, f) in r {
        println!("fib({}) = {}", i * 3, f);
    }
}
