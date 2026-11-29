// From tests/run-pass/big_life.rs: life on a 32x32 torus, 150 generations.
const N: usize = 32;

struct World {
    cells: [[bool; N]; N],
    generation: u32,
}

impl World {
    fn neighbours(&self, r: usize, c: usize) -> u32 {
        let mut n = 0;
        for dr in 0..3 {
            for dc in 0..3 {
                if dr == 1 && dc == 1 {
                    continue;
                }
                let rr = (r + N + dr - 1) % N;
                let cc = (c + N + dc - 1) % N;
                if self.cells[rr][cc] {
                    n += 1;
                }
            }
        }
        n
    }

    fn step(&mut self) {
        let mut next = [[false; N]; N];
        for r in 0..N {
            for c in 0..N {
                let n = self.neighbours(r, c);
                next[r][c] = match (self.cells[r][c], n) {
                    (true, 2) | (true, 3) => true,
                    (false, 3) => true,
                    _ => false,
                };
            }
        }
        self.cells = next;
        self.generation += 1;
    }

    fn alive(&self) -> u32 {
        let mut a = 0;
        for r in 0..N {
            for c in 0..N {
                if self.cells[r][c] {
                    a += 1;
                }
            }
        }
        a
    }
}
fn main() {
    let mut w = World { cells: [[false; N]; N], generation: 0 };
    let mut seed: u32 = 12345;
    for r in 0..N {
        for c in 0..N {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            w.cells[r][c] = seed % 3 == 0;
        }
    }
    let mut trace: u32 = 0;
    for _ in 0..150 {
        w.step();
        trace = (trace * 7 + w.alive()) % 1000003;
    }
    println!("life: generation {} alive {} trace {}", w.generation, w.alive(), trace);
}
