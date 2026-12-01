//@ milestone: M6
// WORKAROUND COPY of tests/ports/event_sim.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): P48 = Duration (a millisecond
// stand-in below, its Debug simplified), P49 = u128;
// its Debug uses write!, not f.pad (P55; P51, div_ceil, fixed by 0e5b5990; P50, scan, by f6ae0086). Remove it when tests/ports/event_sim.rs passes as written.
// event_sim: a discrete-event simulation of a bank with N tellers.
// Customers arrive at random (a seeded xorshift RNG that is an Iterator),
// wait in a VecDeque, and are served by the lowest-numbered idle teller (a
// BTreeSet). Events sit in a BinaryHeap<Reverse<..>> so the earliest pops
// first; ties break by sequence number. The report uses Duration for times,
// a BTreeMap histogram of waits, u128 sums, and scan/fold for running
// statistics.
//@ run-args: 42 3 400
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use std::env;
use std::fmt;
use std::ops::{Add, AddAssign, Sub};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Duration {
    ms: u64,
}

impl Duration {
    const ZERO: Duration = Duration { ms: 0 };
    fn from_millis(ms: u64) -> Duration {
        Duration { ms }
    }
    fn from_secs(s: u64) -> Duration {
        Duration { ms: s * 1000 }
    }
    fn from_nanos(ns: u64) -> Duration {
        Duration { ms: ns / 1_000_000 }
    }
    fn as_nanos(&self) -> u64 {
        self.ms * 1_000_000
    }
    fn as_millis(&self) -> u64 {
        self.ms
    }
    fn as_secs(&self) -> u64 {
        self.ms / 1000
    }
    fn as_secs_f64(&self) -> f64 {
        self.ms as f64 / 1000.0
    }
}

impl Add for Duration {
    type Output = Duration;
    fn add(self, o: Duration) -> Duration {
        Duration { ms: self.ms + o.ms }
    }
}

impl AddAssign for Duration {
    fn add_assign(&mut self, o: Duration) {
        self.ms += o.ms;
    }
}

impl Sub for Duration {
    type Output = Duration;
    fn sub(self, o: Duration) -> Duration {
        Duration { ms: self.ms - o.ms }
    }
}

impl fmt::Debug for Duration {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{:03}s", self.ms / 1000, self.ms % 1000)
    }
}

/// xorshift64*: small, fast, and deterministic for a given seed.
struct Rng(u64);

impl Iterator for Rng {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        Some(x.wrapping_mul(0x2545_F491_4F6C_DD1D))
    }
}

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// Uniform in lo..hi (milliseconds).
    fn between(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next().unwrap() % (hi - lo)
    }

    /// Roughly exponential with the given mean: -mean * ln(u), with ln
    /// approximated from the bit length, so no float libm is needed.
    fn exp_ms(&mut self, mean: u64) -> u64 {
        let u = (self.next().unwrap() >> 11) | 1; // 53 bits, nonzero
        let lz = u.leading_zeros() as u64 - 11; // 0..=52
        let frac = ((u << (lz + 11)) >> 53) & 1023; // the 10 bits after the top one
        // -ln(u / 2^53) ~ (lz + 1 - frac/1024) * ln 2
        let neg_ln_x1024 = ((lz + 1) * 1024 - frac) * 710 / 1024;
        mean * neg_ln_x1024 / 1024
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Event {
    Arrive { customer: u32 },
    Finish { teller: u8, customer: u32 },
    Close,
}

#[derive(Debug, Default, Clone)]
struct Teller {
    served: u32,
    busy: Duration,
}

struct Customer {
    arrived: Duration,
    service: Duration,
    started: Option<Duration>,
}

struct Bank {
    now: Duration,
    seq: u32,
    events: BinaryHeap<Reverse<(Duration, u32, Event)>>,
    queue: VecDeque<u32>,
    idle: BTreeSet<u8>,
    tellers: Vec<Teller>,
    customers: Vec<Customer>,
    max_queue: usize,
    open: bool,
    turned_away: u32,
    log: Vec<String>,
}

impl Bank {
    fn new(tellers: u8) -> Bank {
        Bank {
            now: Duration::ZERO,
            seq: 0,
            events: BinaryHeap::new(),
            queue: VecDeque::new(),
            idle: (0..tellers).collect(),
            tellers: vec![Teller::default(); tellers as usize],
            customers: Vec::new(),
            max_queue: 0,
            open: true,
            turned_away: 0,
            log: Vec::new(),
        }
    }

    fn schedule(&mut self, at: Duration, e: Event) {
        self.seq += 1;
        self.events.push(Reverse((at, self.seq, e)));
    }

    fn start_service(&mut self, teller: u8, customer: u32) {
        let c = &mut self.customers[customer as usize];
        c.started = Some(self.now);
        let done = self.now + c.service;
        self.schedule(done, Event::Finish { teller, customer });
    }

    fn step(&mut self) -> bool {
        let Some(Reverse((at, _, event))) = self.events.pop() else {
            return false;
        };
        self.now = at;
        match event {
            Event::Arrive { customer } if !self.open => {
                self.turned_away += 1;
                if self.turned_away <= 3 {
                    self.log.push(format!("{:>9?} customer {} turned away", at, customer));
                }
            }
            Event::Arrive { customer } => match self.idle.pop_first() {
                Some(t) => self.start_service(t, customer),
                None => {
                    self.queue.push_back(customer);
                    self.max_queue = self.max_queue.max(self.queue.len());
                }
            },
            Event::Finish { teller, customer } => {
                let c = &self.customers[customer as usize];
                let t = &mut self.tellers[teller as usize];
                t.served += 1;
                t.busy += c.service;
                match self.queue.pop_front() {
                    Some(next) => self.start_service(teller, next),
                    None => {
                        self.idle.insert(teller);
                    }
                }
            }
            Event::Close => {
                self.open = false;
                self.log.push(format!("{:>9?} doors close, {} waiting", at, self.queue.len()));
            }
        }
        true
    }
}

struct Histogram(BTreeMap<u64, u32>);

impl fmt::Display for Histogram {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let max = self.0.values().copied().max().unwrap_or(1);
        for (&bucket, &n) in &self.0 {
            let bar = "#".repeat((n as usize * 40).div_ceil(max as usize));
            writeln!(f, "{:>5}-{:<5} {:>4} {}", bucket * 30, bucket * 30 + 29, n, bar)?;
        }
        Ok(())
    }
}

fn main() {
    let args: Vec<u64> = env::args().skip(1).map(|a| a.parse().expect("numeric argument")).collect();
    let (seed, tellers, count) = match args[..] {
        [s, t, n] => (s, t as u8, n as u32),
        [s] => (s, 2, 100),
        _ => (1, 2, 100),
    };
    let mut rng = Rng::new(seed);
    let mut bank = Bank::new(tellers);

    // Arrival times: a running sum of exponential gaps, built with scan.
    let gaps: Vec<u64> = (0..count).map(|_| rng.exp_ms(9_000)).collect();
    let arrivals: Vec<Duration> = gaps
        .iter()
        .scan(Duration::ZERO, |t, &gap| {
            *t += Duration::from_millis(gap);
            Some(*t)
        })
        .collect();
    for (i, &at) in arrivals.iter().enumerate() {
        let service = Duration::from_millis(rng.between(8_000, 40_000));
        bank.customers.push(Customer { arrived: at, service, started: None });
        bank.schedule(at, Event::Arrive { customer: i as u32 });
    }
    let close = Duration::from_secs(60 * 50);
    bank.schedule(close, Event::Close);

    let mut steps = 0;
    while bank.step() {
        steps += 1;
    }

    let waits: Vec<Duration> = bank.customers.iter().filter_map(|c| c.started.map(|s| s - c.arrived)).collect();
    let served = waits.len();
    let total_ns: u64 = waits.iter().map(|w| w.as_nanos()).sum();
    let mean = if served > 0 { Duration::from_nanos(total_ns / served as u64) } else { Duration::ZERO };
    let longest = waits.iter().max().copied().unwrap_or_default();
    let mut hist = BTreeMap::new();
    for w in &waits {
        *hist.entry(w.as_secs() / 30).or_insert(0u32) += 1;
    }

    println!("seed {} tellers {} customers {} ({} events)", seed, tellers, count, steps);
    println!("first arrivals: {:?}", &arrivals[..arrivals.len().min(4)]);
    for line in &bank.log {
        println!("{}", line);
    }
    println!("served {} of {} ({} turned away), finished at {:?}", served, count, bank.turned_away, bank.now);
    println!("mean wait {:.1?}, longest {:?}, max queue {}", mean, longest, bank.max_queue);
    println!("total wait {} ns = {:.3} h", total_ns, total_ns as f64 / 3.6e12);
    for (i, t) in bank.tellers.iter().enumerate() {
        let util = t.busy.as_secs_f64() / bank.now.as_secs_f64() * 100.0;
        println!("teller {}: {:>3} served, busy {:>8.1?} ({:.1}%)", i, t.served, t.busy, util);
    }
    print!("{}", Histogram(hist));
    let (n, sum_sq) = waits.iter().map(|w| w.as_millis()).fold((0u64, 0u64), |(n, s), ms| (n + 1, s + ms * ms));
    println!("rms wait {} ms over {}", if n > 0 { ((sum_sq / n) as f64).sqrt() as u64 } else { 0 }, n);
    let first_rng: Vec<u64> = Rng::new(seed).take(3).map(|x| x % 1000).collect();
    println!("rng check {:?}, {}", first_rng, u64::MAX.count_ones());
}
