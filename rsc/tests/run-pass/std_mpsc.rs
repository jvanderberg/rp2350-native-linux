//@ milestone: M6
//@ std-lite: oracle-only
// std::sync::mpsc (Book 16.2): a channel's send and recv, iteration until
// the senders are gone, cloned senders, try_recv, recv_timeout,
// sync_channel (bounded and rendezvous), and the errors' Debug and
// Display.
use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError, TrySendError};
use std::thread;
use std::time::Duration;

fn main() {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let val = String::from("hi");
        tx.send(val).unwrap();
    });
    let received = rx.recv().unwrap();
    println!("Got: {received}");

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let vals = vec![String::from("hi"), String::from("from"), String::from("the"), String::from("thread")];
        for val in vals {
            tx.send(val).unwrap();
            thread::sleep(Duration::from_millis(1));
        }
    });
    for received in rx {
        println!("Got: {received}");
    }

    let (tx, rx) = mpsc::channel();
    let mut hs = Vec::new();
    for id in 0..3 {
        let tx = tx.clone();
        hs.push(thread::spawn(move || {
            for j in 0..4 {
                tx.send(id * 10 + j).unwrap();
            }
        }));
    }
    drop(tx);
    let mut all: Vec<i32> = rx.iter().collect();
    all.sort();
    println!("{:?}", all);
    for h in hs {
        h.join().unwrap();
    }
    println!("{:?}", rx.recv());
    println!("{:?}", rx.try_recv());

    let (tx, rx) = mpsc::channel::<u8>();
    println!("{:?}", rx.try_recv());
    println!("{:?}", rx.recv_timeout(Duration::from_millis(2)));
    tx.send(7).unwrap();
    println!("{:?} {:?}", rx.recv_timeout(Duration::from_millis(2)), tx);
    let e = tx.send(1).map(|_| 0);
    println!("{:?}", e);
    drop(rx);
    let e = tx.send(9).unwrap_err();
    println!("{:?} {} {}", e, e, e.0);

    let (stx, srx) = mpsc::sync_channel(2);
    stx.send(1).unwrap();
    stx.send(2).unwrap();
    match stx.try_send(3) {
        Err(TrySendError::Full(v)) => println!("full {}", v),
        _ => println!("?"),
    }
    let t = thread::spawn(move || {
        stx.send(3).unwrap();
        stx.send(4).unwrap();
        "sent"
    });
    let got: Vec<i32> = srx.iter().take(4).collect();
    println!("{:?} {}", got, t.join().unwrap());
    println!("{:?}", srx.recv());

    let (rtx, rrx) = mpsc::sync_channel::<String>(0);
    let t = thread::spawn(move || {
        for w in ["a", "b", "c"] {
            rtx.send(String::from(w)).unwrap();
        }
    });
    let mut s = String::new();
    while let Ok(w) = rrx.recv() {
        s.push_str(&w);
    }
    t.join().unwrap();
    println!("{}", s);

    println!("{} | {} | {}", mpsc::RecvError, TryRecvError::Empty, TryRecvError::Disconnected);
    println!("{} | {}", RecvTimeoutError::Timeout, RecvTimeoutError::Disconnected);
    let f: TrySendError<u8> = TrySendError::Full(1);
    let d: TrySendError<u8> = TrySendError::Disconnected(1);
    println!("{:?} {} | {:?} {}", f, f, d, d);
    println!("{:?}", TryRecvError::from(mpsc::RecvError));
}
