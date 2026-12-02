//@ milestone: M2
// Conway's game of life on a 12x12 torus.
const N: usize = 12;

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

    fn show(&self) {
        println!("generation {} ({} alive)", self.generation, self.alive());
        for r in 0..N {
            for c in 0..N {
                print!("{}", if self.cells[r][c] { '#' } else { '.' });
            }
            println!();
        }
    }
}

fn main() {
    let mut w = World { cells: [[false; N]; N], generation: 0 };
    // a glider and a blinker
    w.cells[0][1] = true;
    w.cells[1][2] = true;
    w.cells[2][0] = true;
    w.cells[2][1] = true;
    w.cells[2][2] = true;
    w.cells[7][7] = true;
    w.cells[7][8] = true;
    w.cells[7][9] = true;
    w.show();
    for _ in 0..4 {
        w.step();
    }
    w.show();
    for _ in 0..44 {
        w.step();
    }
    w.show();
}
